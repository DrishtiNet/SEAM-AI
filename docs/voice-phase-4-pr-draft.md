# Local PR draft: offline voice QA and native handoff

**Suggested title:** `docs(voice): verify cloud QA and hand off native acceptance`

**Source:** `docs/voice-phase-4-qa-readiness`

**Recommended review base:** `feat/voice-phase-3-local-stt` at `2a401fba76240306929dee43249e9e63bb598ef3`

**Publication status:** Local only. No actual GitHub PR, push, reviewer request or merge. **TARGET BRANCH REQUIRES USER CONFIRMATION** before any future publication because the stacked bases are private.

## Base and review sequence

The local stack is linear: `main:f89d2ae → phase-1:9245de7 → phase-2:ee32b04 → phase-3:2a401fb → phase-4`. Phase 03 is the narrowest meaningful documentation/QA base. A direct diff against main would make prior runtime code look like part of this docs-only PR. No tracked PR template was present in the inspected checkout. If later approved, review Phase 01 against the approved integration base, then Phases 02 and 03 against their approved parents, then Phase 04 against Phase 03. Prefer an authorized integration branch for the eventual stack, not direct publication to main. The older voice proposal-doc PR is not this stack and should not be repurposed.

## Summary and scope

Reproduces the Linux cloud baseline, reviews privacy and approval boundaries, and supplies native clean-machine setup, an evidence matrix, and a future Phase 05 execution prompt. No production code, default preferences, lifecycles, CI or dependency pins changed.

Inherited source: Phase 01 introduced isolated default-OFF contracts; Phase 02 added a bounded TTS worker gated by first result acknowledgement and fixed messages; Phase 03 added explicit hold-to-talk, bounded RAM-only PCM, shared TTS/input exclusion, local Vosk and bounded text-only output. No voice approval/copy/save/execute route or generic audio IPC. The native ticket/confirmation required for output remains authoritative.

## Dependencies and evidence

- CPAL 0.16.0 Windows WASAPI/macOS CoreAudio only; Vosk 0.3.45 via locally provisioned, checksum-checked native C ABI. Official Indian English model `vosk-model-small-en-in-0.4` archive SHA-256: `20663dcac4d5cb783a579c54d98339344a688e4ec6e1b4a4b059fd1235454cc7`. Provenance, licensing caveats and staging steps are in the setup guide. No binaries in Git.
- Linux Phase 04: strict Clippy and format for all three Rust packages; Tauri **49** regular tests + **1** separately run Vosk test; core **22**; OCR **3** regular + **2** optional; frontend **13** with lint, typecheck and Vite build; Python **18** plus assets. Selected TTS/STT tests passed five repetitions. Linux desktop voice is still unavailable by design. See [QA evidence](voice-phase-4-qa-report.md#d-cloud-qa-results).
- Windows/macOS **native compile, capture, permission flows, real transcription and playback remain unverified for this stack**. No device latency or system-wide traffic claim. Current installers do not ship STT assets; macOS signing/library validation and binary redistribution remain release gates. Hashes do not substitute for publisher signatures.

## Reviewer checklist

- [ ] Compare against exact Phase 03 and verify only documentation changed.
- [ ] Keep earlier runtime phases distinct; do not mark release-ready until the native device matrix has evidence.
- [ ] Check pinned model/native hashes, resource mapping, notices and absence of runtime download code.
- [ ] Confirm the native approval path stays authoritative and IPC does not carry raw audio.
- [ ] Read evidence limits; do not infer speech accuracy or whole-app offline verification.
- [ ] Confirm target and publication explicitly before creating any actual PR.

## Files in this proposed PR

- `docs/voice-phase-4-qa-report.md`: source/model audit, cloud results and risk register.
- `docs/voice-platform-setup.md`: clean build, private provisioning/permission procedures and test matrix.
- `docs/voice-phase-5-native-integration-prompt.md`: copy-paste future test scope and acceptance.
- `docs/voice-phase-4-pr-draft.md`: this unpublished draft.
- `docs/progress.md`: append-only Phase 04 summary.
- `docs/voice-architecture.md`: clarifies installer and STT worker boundaries and links the audit.
