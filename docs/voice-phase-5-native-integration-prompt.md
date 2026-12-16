# Phase 05: native voice acceptance (future execution prompt)

Copy the prompt below only after the owner separately authorizes native Phase 05. This document is not permission to run it, publish code, or install on anyone else's device.

---

## Task and safety boundary

Verify the existing Phase 01–03 voice implementation in [SEAM-AI](https://github.com/DrishtiNet/SEAM-AI) on authorized Windows x64 and macOS hardware. Phase 03 source must be exactly `2a401fba76240306929dee43249e9e63bb598ef3` before the isolated Phase 04 documentation commit. Read Git status, ancestry, the [Phase 04 QA report](voice-phase-4-qa-report.md), [platform guide](voice-platform-setup.md), and [architecture](voice-architecture.md). If a prerequisite is missing, identify the exact source revision, platform, signing identity, asset or device, and continue only independent checks that are authorized. Do not substitute main or reconstruct private code.

Use a dedicated lab branch for authorized test evidence. No push, merge, PR, or change to main without fresh owner authorization. Never weaken permissions, signing, pins, confirmation, or CI. Do not add voice features. If a source fix is necessary, record the failure and seek separate approval; do not hide a corrective patch in native evidence.

## Preflight and build

1. Record OS, hardware and architecture, input/output devices, Rust 1.95.0, Node 22.22.3/npm 10.9.8, SDK/compiler, WebView2 (Windows), app revision/build command, identity and signing. Windows x64 needs MSVC Desktop C++/Windows SDK. macOS needs CLT/Xcode SDK with deployment target 14.0. Test Apple silicon and Intel separately where actual machines are available. Rosetta and artifacts do not count as Intel hardware proof.
2. Verify Vosk 0.3.45 archive and library digests, licenses and the full model against project pins. Model: `vosk-model-small-en-in-0.4`, archive SHA-256 `20663dcac4d5cb783a579c54d98339344a688e4ec6e1b4a4b059fd1235454cc7`, 8 kHz MFCC. Stage under the resolved Tauri root plus `resources/stt`; the current bundle does not include those resources. Recheck hashes after signing, and stop rather than bypass library validation. Keep runtime egress out of all voice provisioning.
3. Build and run the locked commands listed in the platform guide and QA report. Verify the actual lockfiles did not change. Inspect output architecture/imports and, on macOS, bundled microphone description, app identity, signature and any applicable entitlements. Save build/test results independently from permission and device evidence.

## Native runs (both platforms)

Use the platform guide's N01–N12 matrix. Record Windows WASAPI and macOS CoreAudio/TCC outcomes separately. For each row report Pass, Fail or Not run, exact steps, expected/observed result, evidence and limitations.

- Both controls must start OFF. No mic on startup or STT opt-in. Confirm separate Vosk and model initialization; rerun with a missing/invalid model or library in a disposable tree. OCR/review must still work and the app must not fetch assets.
- Exercise the first explicit hold, grant, denial and recovery. Windows desktop permissions may not show a per-app prompt; macOS TCC grant must require a fresh hold and must not open input on its own. Confirm indicators, stream access and permission state separately.
- Exercise pointer, Space and Enter. Release normally, lose pointer capture/focus, unplug the device, hold beyond three seconds and speak after the cap. Distinguish last accepted sample from device-close latency. Test Escape, Dismiss, review replacement, STT OFF, close and Quit during capture and processing. No stale transcript should appear.
- Test TTS independently, then start PTT during active TTS. Verify first-valid-presentation acknowledgement only, one utterance for each eligible result, actual TTS stop before input, no overlap or stale replay, and the next eligible review speaking normally. Record actual audible stop separately from a stop request. Report when compatible voices are absent.
- Rehearse terminal, table and draft visual flows with voice off/on/unavailable. Words such as “approve” and “send” remain inert transcript text. Verify approved harmless local output through the normal visual/native ticket only. Do not run real shells, send test mail or authorize output by voice.

## Privacy and offline evidence

Use only authorized non-personal content, private redacted logs and no raw audio attachments. After provisioning, observe app/process-tree file and network activity and the relevant OS speech services in an isolated lab; repeat with egress blocked. Correlate by process and timestamp. Distinguish attempted from successful connections and unrelated OS traffic. Inspect temporary, app-data and history paths during normal/canceled/failed sessions. Check no raw audio IPC, no transcript logs and no automatic fallback or runtime download. Do not print raw audio or transcript payloads to instrumentation logs. App-owned clearing is not proof about native internal buffers, OS memory, crash dumps, swap, or device memory.

## Short Indian English speech evaluation

Use consenting speakers and these neutral reference phrases or a documented equivalent: “the meeting starts at three”, “please check the second row”, “the test is ready”, “open the local report”, “seven blue folders”, “approve and send” (must remain inert). Speak within a single hold. Run at least three repetitions per phrase/device where practical, with labeled quiet/room-noise runs and a separate silence case. Document token normalization and aggregate WER `(S+D+I)/N`, per-condition sample sizes, empty/incorrect results, cap/canceled results, and release-to-visible-text p50/p95 with sample counts. Record hypotheses only in private evaluation evidence, not app logs. Separately measure shortcut-to-presentation with voice off/on under comparable load. A small set is descriptive, not a production accuracy assessment; do not claim Bengali, Hindi, Hinglish or multilingual support.

## Handoff

Return exact commits, commands, artifact names and digests, test evidence, and unresolved risks. Per OS and architecture distinguish source exists, native compile, permissions requested/granted/denied, microphone opened, capture and stop, libraries/model loaded, actual speech transcribed, measured quality, observed offline/persistence behavior and primary app latency. No lower-level success implies a later pass. Mark absent evidence Not run. Do not declare release-ready while packaging, safety or device blockers remain. Do not publish or merge.
