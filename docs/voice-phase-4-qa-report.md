# Phase 04 engineering report

**Evidence date:** 2026-12-16. **Scope:** Linux cloud re-verification, source audit, documentation and native handoff. No release or native-device acceptance.

## A. Repository and Git audit

Starting local branch `feat/voice-phase-3-local-stt`, HEAD `2a401fba76240306929dee43249e9e63bb598ef3`, clean. Preflight executed `git status --short`, `git branch --show-current`, `git rev-parse HEAD`, `git log --oneline --decorate -10`, `git branch --list` and explicit `git rev-parse` of the phase refs and main. Created `docs/voice-phase-4-qa-readiness` from that exact private commit, not upstream main. Prior refs: Phase 01 `9245de7043e8bf8622d1f4451462282a91f7d736`, Phase 02 `ee32b043591d4b46b3b1e110bffe3adc876e337b`; main `f89d2aebfe0887568ad4d088a542dfabb3c80b90`. The commit containing this report identifies the Phase 04 HEAD (use `git log -1 --format=%H -- docs/voice-phase-4-qa-report.md`). The final delivery records the resulting SHA and clean working-tree check. No push, merge, remote branch, actual PR or Phase 05 execution.

## B. Independent Phase 01–03 audit

Inspected voice configuration/contracts, Rust controller/tests, native TTS and permission bridges, presentation adapter, all STT modules and pins, app commands and lifecycle, platform adapters and native build, Cargo manifests/lockfiles, frontend component/tests, CSS, core ticket/acknowledgement and OCR paths, docs, npm configuration, Tauri resources and CI. The requested `src-tauri/native/voice/stt/` directory **does not exist**: capture is CPAL in `src-tauri/src/voice/stt/capture.rs`; the macOS permission shim is `src-tauri/native/voice/permission.m`. Source references below refer to the exact Phase 03 base.

| Boundary | Source evidence | Finding |
| --- | --- | --- |
| Default OFF and feature independence | `src-tauri/src/voice/config.rs:3–21`; `controller.rs:121–196,223–235` in that directory; `stt/mod.rs:195–268` | All three bools default OFF. The master represents either explicit opt-in; each effective feature needs its own flag and master. Turning off STT cancels its input, without turning off opted-in TTS. Neither TTS nor STT hardware initializes at startup. |
| Actual input admission | `src-tauri/src/main.rs:163–208,473–492,549–571`; `src/PushToTalk.tsx:92–178,198–223`; `stt/mod.rs:271–343,392–436` | Opt-in prepares only the model. Recognizer readiness, matched press, live expected review and focused main webview gate admission. Release/cancel can tombstone a late press. No global PTT registration. |
| Gesture and resource lifecycle | `src/PushToTalk.tsx:113–155`; `src/App.tsx:330–370`; `src-tauri/src/main.rs:87–145,233–263,548–589`; `stt/capture.rs:131–205` | Release, cancellation/lost capture, Escape, blur, Dismiss, new capture, OFF and exit route to cancellation or stop. The worker drops the stream before inference; callbacks and the worker check deadline/hold. Platform driver, IPC and scheduler delays still need device evidence. |
| TTS timing and exclusivity | `crates/seam-core/src/lib.rs:264–301`, `src/App.tsx:350–370`, `src-tauri/src/voice/presentation.rs:5–32`, `controller.rs:202–221,258–346,358–496`, `stt/mod.rs:392–428` | Two animation frames precede acknowledgement; the first valid ack returns only a fixed category alongside original timing. Rust releases the session lock before bounded speech enqueue. PTT reserves input, stops/drains TTS, suppresses pending/current feedback and holds the lease through stream drop. A timeout/fault denies capture; no replay. |
| Isolation from review/approval | `src-tauri/src/main.rs:232–335,390–473,559–572`; `crates/seam-core/src/lib.rs:334–394`; `src/PushToTalk.tsx:221–237` | The capture hot path only updates voice/cancel state; there is no device/model/inference wait. Voice does not alter native dialog, action policy or Core/OCR. `confirm` calls `approve` with review ID/revision, then requires the native dialog result and a valid ticket before output. |

Compared main → Phase 03 for capture/OCR/CI/config and confirmation flow; compared Phase 02 → Phase 03 for config/contracts, TTS native adapters, presentation adapter, and core. Only the Phase 02 payload-free acknowledgement/deadline additions differ in seam-core across the voice stack. In particular, approved clipboard and fresh local TSV writes remain separate from voice and no automatic sending or command execution path was added.

Clarifications versus the historical summaries: one lazy **application** STT worker owns stream lifecycle, preprocessing and inference (CPAL owns its audio callback), not two independently scheduled application workers. The recorder has a three-second logical press deadline and sample cap, not an established upper bound on physical stream teardown. The default Tauri bundle omits STT assets. A stock install without separate asset staging is expected to report the recognizer unavailable. These are not cloud test failures and are not ready-for-release claims.

## C. Model and dependency audit

| Asset / dependency | Newly verified in Phase 04 |
| --- | --- |
| CPAL `=0.16.0` | Target-scoped Cargo dependency; Windows/macOS source paths, upstream Apache-2.0 source metadata. Linux production `cargo tree` has **no CPAL, ALSA or ALSA-sys**; no Sherpa/Vosk crate. Linux production entry returns Unavailable. |
| Vosk `0.3.45` | Direct pinned C ABI via `libloading =0.8.9` with absolute local paths. Windows uses DLL-directory + System32 flags, no CWD/PATH search in this call; source hashes all four staged DLLs. macOS uses the exact dylib with local/eager symbol resolution. Missing/mismatched files or failed load map to ModelUnavailable. |
| Model | `vosk-model-small-en-in-0.4`: cached official archive **37,573,330 bytes**, SHA-256 `20663dcac4d5cb783a579c54d98339344a688e4ec6e1b4a4b059fd1235454cc7`; **14** staged files totaling **56,700,192** bytes, all match compiled hashes and counts; `conf/mfcc.conf` confirms **8,000 Hz**. Publisher lists Apache-2.0 and Indian English, not an in-product accuracy result. |
| Windows native | `win64.txt`: **4/4** files match; all PE x86-64; DLL import table shows the three supplied GNU runtime DLLs plus Windows OS dependencies. Cached official archive SHA-256 `f1dcc9cca460630f81ea8f71794f69c80bed6556d2a4e6237b5785e1d2dff34b`. |
| macOS native | `macos.txt`: **1/1** matches; Mach-O contains x86-64 and arm64. Maven JAR SHA-256 `9e38e96e4448a41d889bb254b2f8424945554945c6e77e1cd97a3d8633fac2ba`. The packaged Java artifact supplies the dylib only; Java is not required. Binary metadata does not establish load success, signing or deployment acceptance. |
| Linux test native | `linux-test.txt`: **1/1** matches; ELF x86-64 from cached v0.3.45 archive SHA-256 `bbdc8ed85c43979f6443142889770ea95cbfbc56cffb5c5dcd73afa875c5fbb2`. Test-only, no app microphone feature. |

Ran `sha256sum` on all four archives and every staged manifest entry, compared file sets and byte lengths, ran `file` on native files, and used `objdump -p` on Windows DLLs. No unknown staged files in checked subtrees or native/model data in Git. Provenance and distribution notices are distinct: recorded hashes match the named releases, not signed publisher attestations. The archives do not establish complete redistributable notices for binaries and linked third-party dependencies. Preserve upstream model README and Vosk/Kaldi/CPAL/GNU notices and have redistribution reviewed before shipping. No replacement downloads performed.

`src-tauri/build.rs` and `native_build.rs` compile selected platform source via `cc` and link SDK APIs; inspected CPAL metadata/build, voice Rust/native source and the pinned Cargo graph. No Vosk build helper, runtime downloader, inference HTTP client or remote fallback observed in the voice paths. Initial Rust/npm dependency provisioning may use package registries, and the separate OCR tool has an explicit download option; these are not STT runtime behavior. Resource root is Tauri's OS-specific resource directory + `resources/stt`; packaged paths are described in the setup guide.

## D. Cloud QA results

**New environment:** Debian 13.7 x86-64; `rustc 1.95.0`, Cargo 1.95.0, Node 22.22.3, npm 10.9.8, Python 3.12.16. Rust desktop runs used locally provisioned Debian GTK/WebKitGTK/GStreamer libraries and the target runner; no native Windows/macOS SDK or audio hardware. Normal baseline commands below were run against the exact Phase 03 source before docs edits.

| Exact command | Actual result |
| --- | --- |
| `cargo fmt --manifest-path src-tauri/Cargo.toml -- --check` | Pass |
| `cargo clippy --locked --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings` | Pass |
| `cargo test --locked --manifest-path src-tauri/Cargo.toml` | **49 pass** (41 desktop + 8 architecture), 0 failed, 1 optional Vosk ignored and run below |
| `cargo build --locked --offline --manifest-path src-tauri/Cargo.toml` | Pass; Linux desktop executable linked, no installer or GUI launch |
| `cargo tree --locked --offline --manifest-path src-tauri/Cargo.toml --target x86_64-unknown-linux-gnu -e normal` | Pass; no CPAL/ALSA |
| `cargo fmt --manifest-path crates/seam-core/Cargo.toml -- --check` | Pass |
| `cargo clippy --locked --manifest-path crates/seam-core/Cargo.toml --all-targets -- -D warnings` | Pass |
| `cargo test --locked --manifest-path crates/seam-core/Cargo.toml` | **22 pass**; 0 failed/ignored |
| `cargo fmt --manifest-path crates/seam-ocr/Cargo.toml -- --check` | Pass |
| `cargo clippy --locked --manifest-path crates/seam-ocr/Cargo.toml --all-targets -- -D warnings` | Pass |
| `cargo test --locked --manifest-path crates/seam-ocr/Cargo.toml` | **3 pass**, 0 failed, 2 optional ignored and run below |
| `unshare -Urn cargo test --locked --offline --release --manifest-path crates/seam-ocr/Cargo.toml --test corpus -- --ignored --nocapture` | **1 pass**; optional synthetic release corpus, not live capture |
| `SEAM_STAGED_RESOURCES="$PWD/src-tauri" unshare -Urn cargo test --locked --offline --manifest-path crates/seam-ocr/Cargo.toml --test packaged -- --ignored` | **1 pass**; loader checked source resource layout, not a Windows/macOS bundle |
| `npm ci --ignore-scripts --no-audit --no-fund` | Pass with pinned Node/npm |
| `npm run lint` | Pass |
| `npm run typecheck` | Pass |
| `npm test` | **13 pass**, 0 failed |
| `npm run build` | Pass, production Vite build (not an installer) |
| `python3 -B -m unittest discover -s tests` | **18 pass**, 0 failed |
| `python3 -B tools/prepare_ocr.py` | Pass; existing English traineddata and license SHA-256 match |
| `cargo test --locked --offline --manifest-path src-tauri/Cargo.toml voice::stt::tests` and same command with `voice::controller::tests` | Five passes each; **6 STT + 11 TTS** selected per iteration, **85 successful executions**, not 85 distinct tests. Barrier/channel-based coverage; no failure observed, not a proof that no race can occur. |

**Pinned real Vosk smoke, newly reproduced:** Set `SEAM_STT_SMOKE_ROOT` to the existing staging directory ending in `staged/resources/stt`. Ran `unshare -Urn` with a shell that compared its /proc/self/ns/net to the parent, then executed `cargo test --locked --offline --manifest-path src-tauri/Cargo.toml voice::stt::vosk::tests::model_loads_and_runs_on_synthetic_silence -- --ignored --exact`. Parent `net:[4026532379]` and test `net:[4026532309]` were distinct; no network device was attached to the fresh namespace by the invocation. **1 passed**, using the verified Linux native runtime and model, with synthetic silence. Earlier namespace probes using route/interface enumeration were limited by the sandbox; a distinct namespace was independently confirmed, not inferred from Cargo's `--offline`. No packet monitor or whole-app traffic audit ran. An initial npm harness command did not export its helper through npx; it was rerun successfully via the pinned executable paths without changing project scripts. There are no unresolved failures in the requested cloud suite.

**Historical evidence, not counted as new:** Phase 03 reported 49 Tauri regular, 13 frontend, 22 core, 3 regular OCR, 18 Python and a separate Linux synthetic-silence Vosk pass. Phase 04 independently observed those counts again and additionally ran both optional OCR tests and the repeatability filters. Native MSVC/Xcode compile, bundles, launch, playback, permissions, capture, spoken-word evaluation, offline monitoring and timing remain Not run (Linux-only host with no corresponding SDK or device). The older platform/build records in progress.md refer to other revisions.

## E. Privacy and safety audit

- **RAM path:** CPAL callback → checked interleaved f32 buffer → closed stream → normalized 8 kHz mono i16 → synchronous Vosk chunks on worker → bounded untrusted text. See `src-tauri/src/voice/stt/capture.rs:68–205`, `audio.rs:11–152`, `mod.rs:392–440,495–516`, `vosk.rs:139–211`. Capture allocation ≤288,000 samples (1,152,000 bytes), normalized PCM ≤24,000 samples (48,000 bytes), each application buffer scoped and zeroized on drop. An already executing native call may return after a cancellation; late data is discarded. Neither cap is an OS teardown, true secure-erasure or total model-memory guarantee.
- **Filesystem and telemetry:** Scoped searches for create/write/temp/file extensions, log/debug/telemetry, network/downloader, IPC and approval terms were followed by reading matching code. Production file access in `stt/model.rs:24–109` is read-only integrity checking. Its test fixture at lines 114–143 writes non-audio bytes in a temp directory and removes them. No application raw audio write, temp audio directory, export, history, raw audio log or remote inference path observed. Vosk logging is set to -1 before model creation (vosk.rs:112–120). Native libraries/OS internals are not fully audited by this source review.
- **IPC and tickets:** `stt/mod.rs:77–116,149–173` exposes status fields and only bounded untrusted text with its press ID; `contracts.rs` enforces up to 512 bytes. `src/PushToTalk.tsx:64–90,227–237` renders matching text as data; no HTML or transcript action dispatcher. None of `set_stt`, `stt_status`, `ptt_press`, `ptt_release`, `ptt_cancel` accepts transcript input or calls `confirm`/output. Tokens such as “approve” occur in test input, not authorizers. See registered command surface `src-tauri/src/main.rs:555–572` and native ticket flow at lines 399–472.
- **Scope limits:** Observed application-side absence of raw persistence/logging/network calls is not proof about native synthesis services, OS swap/crash dumps, driver memory, WebView/runtime internals, or full-device forensic erasure. Whole-app app/OS traffic and actual capture permissions need instrumentation on each target.

## F. Platform setup documentation

[voice-platform-setup.md](voice-platform-setup.md) documents MSVC C++20, Windows SDK and WebView2; macOS CLT/Xcode, Objective-C, CoreAudio and TCC; exact archive digests, manifest verification and resource paths; native clean builds, permission flow and a shared 12-row manual suite. It links the Microsoft, Apple, Rust, Tauri and Vosk references checked on 2026-12-16. Native evidence rows are all Not run. The staged-file verifier was exercised in the cloud for the Windows and macOS asset trees, not on the native platforms.

## G. Phase 05 handoff

[voice-phase-5-native-integration-prompt.md](voice-phase-5-native-integration-prompt.md) gives the authorized future engineer exact Git prerequisites, both native plans, device/permission/evidence rules, non-personal Indian English speech evaluation, WER/latency reporting and native privacy/offline verification. It requires new approval before GitHub writes or changing implementation. **Not executed.**

## H. Draft PR

[voice-phase-4-pr-draft.md](voice-phase-4-pr-draft.md) proposes `docs(voice): verify cloud QA and hand off native acceptance`. Base recommendation is the exact private Phase 03 branch, keeping this diff documentation-only; target still requires confirmation before publication. It includes a review checklist, evidence and native verification caveat. **No actual PR was created.**

## I. Remaining risks

| Severity | Evidence and risk | Gate |
| --- | --- | --- |
| High, release blocker | No native SDK/device runs on this stack. Unknown SAPI/AppKit playback, WASAPI/CoreAudio permissions, mic lifetime and native TCC/code-signing behavior. | Phase 05 native acceptance per CPU architecture. |
| High, distribution blocker | `tauri.conf.json` bundles OCR/fonts, not STT. Hand staging does not guarantee signed macOS library validation or check the entire third-party redistribution chain. A signing step can change pinned bytes. | Phase 05 lab integration; approved packaging/pin and notices review before distribution. |
| Medium, resource trust | Loader validates then opens by path (`stt/model.rs:36–109`, `stt/vosk.rs:62–89`); hashes do not protect mutable parent trees/concurrent replacement. | Phase 05 provisioning validation and installation ownership review; separate remediation if the directory cannot be trusted. |
| Medium, scheduling/measurement | App checks a 3-second deadline and sample cap, but native play/close, cancellation of synchronous Vosk calls, eventual process exit, and actual stop-audio timing depend on platform. Exit gives workers up to 300 ms, not a synchronous guarantee. | Phase 05 logs/device observation; do not claim a hard real-time bound. |
| Medium, behavior/evaluation | No real speech accuracy, OS-wide logging/persistence/traffic evidence or native core latency result. Synthetic silence and previous OCR benchmarks do not cover these. | Phase 05 consented test set, bounded network/file audit and physical-device latency. |

No critical production defect requiring a Phase 04 code change was established by the inspected source and cloud tests. This does not remove the listed release gates. The audit and docs are ready for review, **not** for a native voice release.

## J. Final verdict

**PHASE 04 COMPLETE — CLOUD QA AND NATIVE SETUP HANDOFF READY; NATIVE DEVICE VALIDATION DEFERRED**
