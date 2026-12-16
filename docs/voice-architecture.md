# Offline voice architecture — Phase 01

Voice is an optional companion to review, not an input to capture, OCR,
classification or approval. Keep it out of the primary shortcut and startup.
A desktop without an audio device, a speech model or a compatible voice backend
must continue to do everything the desktop does without voice today.

## Implemented in Phase 01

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

## Future boundary, not wired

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
| 02 | Local speech backend, post-ack queueing and dismissal integration | Not implemented |
| 03 | Explicit push-to-talk, local recognizer/model selection and RAM-only audio | Not implemented |
| 04 | Broader cloud tests, setup notes, handoff prompt and draft PR | Not started |
| 05 | Native integration and actual-device acceptance | Not started |

Not verified by architecture tests: audio playback, a working recognizer or
microphone, real cancellation timing or Escape interruption, OS permissions,
zero network traffic, absence of OS-managed audio remnants, primary pipeline
latency or any macOS/Windows audio behavior.
