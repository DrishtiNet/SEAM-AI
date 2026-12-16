# Offline voice architecture

Voice is an optional companion to review, not an input to capture, OCR,
classification or approval. Keep it out of the primary shortcut and startup.
A desktop without an audio device, a speech model or a compatible voice backend
must continue to do everything the desktop does without voice today.

## Phase 01 historical snapshot (commit `9245de7`)

```text
src-tauri/
  src/voice/
    mod.rs                  voice namespace only
    config.rs               typed settings and effective enablement
    contracts.rs            offline interfaces, safe data, cancellation and errors
  tests/voice_architecture.rs  test-only entry point
docs/voice-architecture.md
```

The integration test includes the source modules directly. The desktop binary
does not declare the module, link a voice backend, register voice IPC, or
instantiate voice state. This keeps all existing production files, manifests,
lockfiles, permissions and startup behavior untouched. The modules depend only
on Rust's standard library and the existing Serde dependency; they do not import
Tauri, capture adapters, the OCR engine or session internals.

`VoiceConfig` defaults `enabled`, `tts_enabled` and `stt_enabled` to false.
Missing fields also default to false when deserialized; unknown keys and invalid
values are errors. The effective rules are `enabled && tts_enabled` and
`enabled && stt_enabled`. No settings store, files, migration or UI is added.
When wired later, check effective settings before queueing work and before any
lazy backend or device initialization; changing the master switch to OFF must
invalidate pending work and stop active voice work.

## Phase 01 original proposal (historical)

```text
Existing desktop, unchanged
  Shortcut -> capture -> OCR -> classify -> review event -> React review
    -> two animation-frame callbacks -> presented(id) -> record review timing
                                                         |
                                             later, not linked today
                                                         v
                                            fixed summary -> TTS worker

  Explicit push-to-talk (future) -> local STT worker -> untrusted text
                                   [RAM-only input]       |
                                                          v
                                         optional deterministic mapping
                                         (no final approval or execution)

  Visual/native confirmation remains the sole approval path.
```

### Speech output

Today `begin` in [main.rs](../src-tauri/src/main.rs) starts the timed
request on a valid primary shortcut edge or the existing manual route. It
captures, reads local OCR, classifies, stores the current result via
`Session::finish`, and emits `review` only for a result that was accepted.
In [App.tsx](../src/App.tsx), `review` sets React state for the current
non-dismissed request; merely receiving that event does not establish
presentation. The review effect focuses its heading, schedules two
`requestAnimationFrame` callbacks and invokes the existing `presented(id)`
command after the second. The command calls
[`Session::presented`](../crates/seam-core/src/lib.rs) with a Rust monotonic
timestamp. The session rejects non-live IDs, records timing on the first valid
acknowledgement, and can return existing timing for a repeat. This is a
presentation proxy, not proof of compositor scan-out.

A later controller must accept only a newly acknowledged, still-current review
and hand off at most once per ID after timing is recorded and the session lock
is released. A non-null timing alone is not a first-ack signal. Do not await
enqueue, load a backend in the measured path, or restart speech from a stale or
duplicate acknowledgement. Revalidate or invalidate work if a review is
dismissed or replaced before its queue entry can play. No new event is needed
to describe this boundary; no handler has changed in this phase.

`OfflineSpeechOutput` is a non-blocking control interface. It accepts a
`PresentedSpeech` request with a correlation ID (not an approval token) and
a fixed, short `SpeechSummary` enum. Only built-in messages of at most 180
characters are available; the interface cannot receive arbitrary text, raw OCR,
screen content, paths, draft content or credentials. A future bounded queue
must fail without waiting when full. A `SpeechId` identifies live queued or
playing work. Cancellation is idempotent and must promptly request a stop and
invalidate queued playback for that ID without blocking the caller.

Today Escape in the frontend clears the preview and calls `dismiss(id)`;
Rust clears the matching session. Other cleanup paths include replacement,
fault/timeout, close/destroy and quit/exit. Future integration must invalidate
the associated voice work at those boundaries, clear queued speech and stop
active playback even if the request changed meanwhile. Do not infer that
Escape already stops audio; no audio exists here.

### Push-to-talk and errors

`OfflinePushToTalk` is a device-independent worker interface, to be invoked
only after an explicit user push-to-talk gesture, never by the UI thread or on
startup. A future worker owns its bounded recording window, temporary PCM and
any local model. It must check cancellation before opening devices, cooperate
during capture/inference, release resources on cancellation or failure, and
discard late results. No always-listening path, raw audio IPC, audio fixture
files, WAV/dumps, telemetry, runtime downloads or cloud speech requests. Using
RAM only in the application does not guarantee erasure from OS-managed memory,
swap, crash dumps or snapshots.

`UntrustedTranscript` is bounded local text without Debug/Display/Serde
implementations. It can contain a word like “approve” as data; no voice intent,
dispatch capability, or call to `confirm` is defined. If deterministic intent
mapping is added later, it may only request explicitly allowed non-executing
operations. It must never approve a write, execute a command, save, send, bypass
the native confirmation or handle an irreversible action. The existing Rust
`confirm` route and native visual dialog keep authority over outputs.

`VoiceError` exposes only fixed messages for disabled, backend unavailable,
missing microphone, permission denied, missing local model, cancelled, invalid
request and internal backend failure. Do not attach device paths, audio,
transcripts, credentials, screen contents or backend error strings. Probe
microphone availability only on explicit STT use. Missing or denied devices
and unavailable local models must fail that request, not startup or the core
workflow. Do not fall back to network recognition.

## Ownership and deferred work

- **Rust voice controller (future):** gating, correlation, cancellation, safe
  templates and allowed request routing. It does not own capture, OCR, the
  review session or the final approval path.
- **Future voice-specific platform adapters:** local output/input, bounded
  device work and local resource handling. Separate from screen capture.
- **Frontend (future):** explicit opt-in and status only; no raw audio, raw
  transcript, execution authority, new startup requirement or timing changes.

| Phase | Scope | Status |
| --- | --- | --- |
| 01 | Namespace, typed default-off settings, contracts and architecture tests | Implemented |
| 02 | Local speech backend, post-ack queueing and dismissal integration | See Phase 02 implementation below |
| 03 | Explicit push-to-talk, local recognizer/model selection and RAM-only audio | Not implemented |
| 04 | Broader cloud tests, setup notes, handoff prompt and draft PR | Not started |
| 05 | Native integration and actual-device acceptance | Not started |

Not verified by architecture tests: audio playback, a working recognizer or
microphone, real cancellation timing or Escape interruption, OS permissions,
zero network traffic, absence of OS-managed audio remnants, primary pipeline
latency or any macOS/Windows audio behavior.

## Phase 02 implementation

### Engine decision and setup

There is no new Rust or npm dependency and no lockfile, capability or
network-policy change. The selected SDK APIs are Windows SAPI 5 desktop COM
and macOS AppKit's classic `NSSpeechSynthesizer`; their versions are supplied
by the host OS (Windows SDK / macOS SDK, macOS 14+ deployment target). The
native code is built separately from the existing screen-capture bridge.
Neither backend is initialized until the user explicitly opts in.

| Platform | Implemented behavior | Native evidence |
| --- | --- | --- |
| Windows x64 desktop | Worker-owned MTA COM and `ISpVoice`. Only existing machine-wide Microsoft SAPI desktop tokens for US English David or Zira are tried. Token creation is disabled, and an explicit voice and default audio output must be accepted before speech. Plain-text async `Speak`, async purge on stop. Requires a supported Microsoft desktop voice already installed and working local output. | SDK compilation, playback, device behavior and stop latency not verified. |
| macOS 14+ | Worker-owned AppKit speech synthesizer, explicit Fred or Alex system identifier. It must both appear in AppKit's available list and have its corresponding bundle under `/System/Library/Speech/Voices`. Requires a local default output device. Uses asynchronous string speech and the immediate stop boundary. | SDK compilation, availability of the guarded bundles on target macOS releases, playback and stop latency not verified. |
| Linux / other | Compile-safe `BackendUnavailable` result; no native audio bridge or Speech Dispatcher requirement. | Linux desktop package and unavailable behavior are exercised by cloud tests, without changing screen capture. |

The macOS allowlist intentionally fails closed if an OS version exposes a catalog
voice but no matching local bundle. The app does not use the default voice,
cloud-capable services, runtime downloads, subprocesses or OS voice installers.
It will not try to “fix” an unavailable host by downloading an asset. A compatible
voice may be available through the OS's own setup independently of Seam; do not
turn on Seam fallback if it does not match the allowlist. The built-in voice
check and fixed text constrain what Seam requests; this is **not** a network
audit of the OS speech service, an assertion about physical speaker output, or
a guarantee of the same availability on every OS version.

**Alternatives evaluated:** [`tts` 0.26.3 source](https://docs.rs/crate/tts/0.26.3/source/)
is MIT and offers Windows WinRT, macOS AVFoundation and Linux Speech Dispatcher.
Its WinRT start path waits on stream synthesis with `.get()`, its callbacks/queue
are shared internally, and parts of its macOS speech path trace text. Its default
Linux feature uses Speech Dispatcher. Its `Send`/ `Sync` declarations do not
establish the cancellation guarantees needed here. [Tauri plugin 0.2.1](https://github.com/brenogonzaga/tauri-plugin-tts/tree/v0.2.1)
is a maintained MIT Tauri 2 plugin wrapping the desktop Rust crate; it initializes
through plugin setup, exposes generic text commands and its default capabilities
include `allow-speak` and voice previews. Seam needs neither that command surface
nor the plugin-managed queue. Direct worker ownership keeps the text boundary
and allows explicit selection of a local installed voice. Apple recommends
AVFoundation generally; Seam uses the deprecated classic interface deliberately
for its explicit local system-bundle policy. There is no neural runtime or
model distribution. See [Microsoft's SAPI async/interrupt model](https://learn.microsoft.com/en-us/previous-versions/windows/desktop/ee125077(v=vs.85))
and [Apple's named system voices](https://developer.apple.com/documentation/appkit/nsspeechsynthesizer/voiceattributekey).

### Lifecycle and integration

```text
Accepted result -> review event -> React review -> two animation frames
                                       |
                                       v
                                presented(id)
                                       |
                   Existing timer + first valid ack's category
                                       |
                         release the session mutex
                                       |
                       current + enabled + ready + one-shot?
                          no -> no speech; timing still returned
                                       |
                          yes -> capacity-one mailbox
                                       |
                       worker: recheck id, expiry and epoch
                                       |
                   async native start, one active utterance
                                       |
        Escape / Dismiss / fault / replacement / OFF / exit
             invalidate and clear pending -> worker stop
```

The existing timing computation is untouched. `Session::acknowledge` wraps
`Session::presented` and surfaces a payload-free category only for the first
valid call. The application takes that category under the session mutex,
releases the mutex and enqueues only a fixed Phase 01 `SpeechSummary`.
Repeat calls may return the old timings but cannot enqueue. The voice mailbox
also consumes the current review at most once, checks its original deadline,
and never retains a history of IDs. If the backend is still starting, the
current acknowledgement is not saved for replay.

One lazy Rust worker owns the native adapter. The producer only takes a short
memory-state lock and writes one optional pending slot; it never waits for
queue capacity, a device, synthesis or sound completion. The lock is released
before touching a native backend or publishing status. The current review ID
cancels old work on replacement, and a configuration epoch invalidates late
initialization and playback across OFF/ON changes. A native idle report lowers
poll frequency but does not relinquish stop control over the last admitted ID. No resume, repeat or
implicit queue of earlier results exists. Startup and review still work
without a compatible voice or device.

The existing `dismiss(id)` path, used by Escape and Dismiss/Cancel, invalidates
matching voice work before clearing the session. Replacement, fault/expiry,
OFF, Quit, close/destroy and run-loop exit also invalidate it. The worker
checks just before admitting async native start, revokes pending work that
lost admission, and stops active work before a later utterance. If invalidation
races a native start that was **already admitted**, the worker checks again
and purges as soon as that native start returns. The app does not lock the UI
against OS calls or claim an atomic cut-off at the speaker. If stop fails the
handle is disposed; the worker marks the backend unavailable rather than
starting another utterance on it. Backend failures produce a safe status, not
a review error. No repeating initialization retry occurs on review events.
An explicit exit may wait for worker cleanup for up to 300 ms on a separate
thread; the visual or measured review path never waits for it.

### UX, testing and scope

**Implemented:** The **Voice feedback** button is OFF after launch or restart.
Explicit opt-in changes the indicator to Starting, then On or Unavailable.
Clicking again turns it OFF and requests stop. It does not replay an older
displayed or already-started review. The frontend gets a versioned status and
can send only an enable/disable boolean; stale status messages cannot flip a
newer selection. The existing native approval action, OCR, classification,
capture adapters and file output are unchanged.

**Unit/integration tests:** The fake backend exercises fixed result categories,
default and explicit opt-in, the real Rust `Session` acknowledgement adapter,
duplicate/stale/dismissed acknowledgements, bounded pending replacement,
cancellation before and during worker activity, backend errors and shutdown.
The React test exercises the actual display-to-acknowledge and dismiss routes
with mocked IPC and verifies that the voice control does not send text. These
are not native audio tests. Cloud build and regression counts are recorded in
the separate Phase 02 report. Native builds, actual playback, hardware
absence, Escape interruption timing, verified network silence and latency were
not measured. No microphone/STT, final approval, action execution, runtime
download, audio persistence, new hotkey or later-phase work was added.
