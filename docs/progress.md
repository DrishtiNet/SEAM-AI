# Seam · implementation ledger

**16 December 2026 · feat/seam-mvp · source review; no release.** The repository had issues #1–16 but no starting commit. The feature branch is separate from the approved empty main base. No issues have been closed. See the [setup and exact commands](../README.md), [desktop exercise](demo.md), [privacy and timing protocol](verification.md) and [offline OCR requirements](ocr.md).

## Updates after PR #17 merged

- [PR #17](https://github.com/DrishtiNet/SEAM-AI/pull/17) merged to `main` at `6a4dd74`. All three hosted review builds passed on [run 49753223478](https://github.com/DrishtiNet/SEAM-AI/actions/runs/49753223478). The hosted OCR corpus ran on Ubuntu; macOS and Windows skipped that step.
- A locally sealed, non-distributable Apple silicon copy launched on the owner's Mac. The synthetic PDF capture did not complete; there was a target-window error in one attempt and a system shortcut overlay in another. The timed capture and native Quit still need verification.
- In the classifier follow-up, 31 of 33 fixed synthetic scenarios passed on `6a4dd74`. The PowerShell prompt and OCR-separated marker changes raise that to 33 of 33, including 12 abstention controls. Six new regression tests and all 13 previous core tests passed. These are cloud synthetic inputs, not native capture or end-to-end evidence. Issues #8 and #10 remain open.

## Resume here

The first unverified step is a successful capture, shortcut and consent flow on an isolated test Mac with synthetic documents. The owner can exercise that flow explicitly; do not grant permissions or capture a desktop on the owner's behalf. The evidence below the update is the original review ledger.

1. Use the exact package, a disposable account and a synthetic desktop. Check offline prerequisites and native app launch, Quit, conflict remapping, first denial, grant, revocation, focus and repeated presses. Check an expired preview can no longer write. Repeat after restart.
2. Provision a Windows x64 host and Linux X11 and Wayland sessions. Run the committed workflow or README commands. Report all build, permission, DPI and shortcut failures by OS. Test Intel macOS separately. Never count a missing runner as a pass.
3. In each real terminal, PDF viewer and local mail client, run both inputs from [the presenter guide](demo.md). Verify the selected source only, preview, denial, approved outputs, spreadsheet import and copy behavior. Never demonstrate on private content.
4. Follow [verification](verification.md) on the exact packaged build for cold and warm timing, positive and negative controls, process-level network observation and retention checks. Preserve only the redacted results. Obtain a second-operator rehearsal before approval.

## Roadmap checkpoints

| Issue | Branch implementation and exercised path | Still requires verification |
| --- | --- | --- |
| #1 | Mapped the three workflows and dependencies to typed Rust, a Tauri shell, an editable review UI and verification tools. | End-to-end acceptance remains open. |
| #2 | Tauri 2, React, TypeScript, local font/icons, pinned toolchains, three Cargo lockfiles, npm lockfile and a read-only CI workflow. Native Apple silicon build passed. | Clean-profile launch/quit and all hosted CI jobs. |
| #3 | Request IDs, timeout, cooperative cancellation, stale-result rejection, local-only UI bridge, bounded frames and content-free error states. Policy tests pass. | Held hotkeys and live OS interruption, restart and retention observations. |
| #4 | Configurable shortcut and a focused-window Windows Graphics Capture path with no display fallback. Shared frame tests and neutral C/C++ ABI checks pass. | Compile/link the adapter on Windows. Check WGC permissions, occlusion, protected content, DPI and display moves. |
| #5 | macOS 14+ ScreenCaptureKit and foreground window metadata; compiled and linked on arm64. [Permission notes](window-capture.md). | Actual permission prompts, display moves, grant/revoke, real focus and Intel builds. |
| #6 | X11 active-window capture and [Wayland portal](wayland.md) shortcuts/ScreenCast/PipeWire. Isolated Linux adapter tests pass. | Full desktop compile/launch, real X11 and Wayland sessions, compositor-specific shortcuts, revocation. |
| #7 | Pinned English LSTM, local Tesseract CPU engine, bounds, scaling, confidence and geometry. See the real OCR run below. Missing and corrupt asset tests pass. | Actual third-party apps, fonts, complex page layouts and other OS runtimes. |
| #8 | Local deterministic feature/rule classifier; no training, app-name shortcut or fixture lookup. Competing or weak evidence returns unknown. | Broader unseen inputs. Scores are decision scores, not probabilities. |
| #9 | Text-only React UI, light/dark styles, focus and Escape, native confirmation and request/revision/target-bound tickets. Negative and positive tests for edits, denial, replay, changed destination and new-file-only writes. | Native keyboard, screen reader, OS clipboard/dialog and shortcut pass-through checks. |
| #10 | Matching Git diagnostics and bounded read-only command suggestions. Changed typo, quote, prompt, stale history, valid command and unsafe-input regressions. | Real terminal display, clipboard sentinel and process observation. |
| #11 | Geometry-derived editable grid, TSV literal safeguards and exclusive file creation. Both layouts match expected TSV in the OCR fixtures. | Real viewer scale, cropped pages, local spreadsheet paste/import and native picker cancellation. |
| #12 | Request and slot extraction with bounded, editable replies. Checks cover meeting versus update, signatures, quoted material, conflicting asks and no commitments. | Real offline mail reader and clipboard behavior. |
| #13 | Apple silicon app bundle built; local model and license hashes validated. Real loader passed from a read-only copy of the staged resources in a path with spaces. | Clean offline profile, other packages, OS prerequisites, complete dependency/redistribution review. |
| #14 | Monotonic request timing, post-render acknowledgement, separate output approval wait and write elapsed, [CSV validator](../scripts/evidence.py). | **Unmeasured** end to end on all three tasks. No pass against the strict 1,500 ms target. |
| #15 | Restricted app capabilities, no updater/analytics flow, isolated OCR network denial, synthetic marker scanner and [OS procedures](verification.md). | **Inconclusive** until independent process/traffic and post-restart storage checks. No claim of zero attempts, bytes or retained data. |
| #16 | [Demo guide](demo.md), two inputs per workflow plus reference TSVs and a repeatable operator checklist. | Independent run, checks against real outputs and sign-off. No verified demo release. |

## What ran

| Environment | Verified | Not verified |
| --- | --- | --- |
| macOS 27.2.1 arm64, Rust 1.95.0, Node 22.22.3, npm 10.9.8, Tesseract 5.5.4 | npm lint, typecheck, Vitest 5/5 and Vite release; rustfmt, locked offline Clippy with warnings denied and tests: core 13/13, OCR 3/3 standard plus both opt-in checks, desktop 8/8. Python evidence tests 8/8. Tauri app bundle includes model, license and local resources. | No live capture, clipboard or desktop launch. No distribution signing or notarization. |
| Debian 13 x86_64, Rust 1.95.0, GStreamer 1.26.2 | Isolated adapter build and Clippy; 9/9 tests, including synthetic GStreamer RGBA, crop rejection, cancellation, in-memory portal responses and X11 channel conversion. Neutral C11 and C++17 header checks passed. Separate Python 3.12 evidence tests and redaction controls passed. | Used system libraries with temporary local build descriptors. Xvfb and private D-Bus fixtures could not establish local sockets. No live sessions or full Tauri build on Linux. |
| Windows x64 and Intel macOS | Source and build instructions only. | No native compilers, runners or devices exercised. |

The review app requires the trusted local Tesseract 5 runtime as detailed in [OCR setup](ocr.md). The shipped English data and fixtures are already in source; regeneration is optional.

## Synthetic evidence, not live desktop performance

Ran the compiled release [corpus test](../crates/seam-ocr/tests/corpus.rs) with network access denied to the **test process**. Six synthetic layouts at 1× and 2×, repeated twice, gave 24 successful OCR → route → action checks. Checked ordered key tokens, bounding boxes, scores and exact TSV placement; blank and cancellation cases also passed. PNGs are synthetic renderings, not live screenshots of the PDFs or other apps. The same constraints applied to the packaged model loader test. No network monitor was run.

**Single recorded run:** engine load 102.94 ms. First recognition 53.54 ms (light terminal, 1×). Other invocations used the same CPU engine. These intervals measure only the recognition call, excluding fixture decoding, OS capture, routing, action and rendering. They are not application latency.

| Input | Calls | Warm recognition range, ms | Expected and observed |
| --- | ---: | ---: | --- |
| Terminal | 1 first + 7 warm | 53.73–82.46 | git status and git branch |
| Mail | 8 warm | 54.98–78.19 | Tuesday at 3 PM and project update by Friday |
| Table | 8 warm | 56.73–88.56 | Both reference TSVs, including blanks and negatives |

The separate [routing regression set](../crates/seam-core/tests/heldout.rs) uses synthetic positioned words, not OCR images. Debug build, one pass, microseconds around classification only; the first call includes lazy pattern setup. The page-footer case was used to fix a failure, so this is **not** a blind accuracy estimate.

| Input | Expected | Observed | µs |
| --- | --- | --- | ---: |
| Git diagnostic in browser | Terminal | Terminal | 33771 |
| Invoice with page footer | Table | Table | 2100 |
| Mail with quoted command | Reply | Reply | 18622 |
| Blank | Unknown | Unknown | 0 (below timer display resolution) |
| Prose | Unknown | Unknown | 164 |
| Email quoting a diagnostic | Unknown | Unknown | 86 |
| Competing requests | Unknown | Unknown | 4199 |
| History only | Unknown | Unknown | 147 |
| Low-confidence table | Unknown | Unknown | 11 |

## Hosted CI follow-up

The initial Windows x64 job ([`153262810675`](https://github.com/DrishtiNet/SEAM-AI/actions/runs/49751205324/job/153262810675)) reached the native bridge build and failed: the SDK’s C++/WinRT headers pulled in the experimental coroutine header with `/std:c++17`, which MSVC rejects with STL1011. The Windows bridge now selects `/std:c++20` for standard coroutine support. This changes the build mode only; the C ABI, permissions and capture behavior are unchanged. Rerun hosted Windows packaging before marking it build-verified. Runtime permission and capture checks still need real hardware.

The initial Ubuntu x86_64 job ([`153262810251`](https://github.com/DrishtiNet/SEAM-AI/actions/runs/49751205324/job/153262810251)) logged all 24 corpus timings, then exited with SIGSEGV. To avoid unloading the OCR library while its runtime workers may still be alive, Seam shares one process-lifetime native library handle. Each OCR engine still deletes its own Tesseract handle and clears its recognition buffers. A missing or incompatible native library requires restarting Seam after installation. The corpus now explicitly destroys and reopens an engine and checks OCR again. This passed on Apple silicon with the test process's network denied. Debian/Tesseract 5.5.0 preserved the library mapping even after dlclose, so it did not reproduce the Ubuntu/Tesseract 5.3.4 failure; hosted Ubuntu remains the decisive check.

On Apple silicon, feature revision `6a98df8` built and passed the synthetic suite and verified packaged resource loading from a read-only path containing spaces. The isolated executable stayed alive through an idle smoke check, but the sandbox did not confirm normal window registration or graceful Quit. No shortcut, real capture, clipboard or permission checks were attempted.

## Review notes and limits

- Fixed doubled OCR quote recognition without relaxing diagnostic matching, ignored later bare prompts while rejecting stale commands, and excluded an aligned page footer from numeric rows. Corrected approval-time rounding, repeated same-kind presentation acknowledgement and no-clobber handling. Reran the failed regressions. Rebuilt the final bundle after these fixes.
- Timing uses cumulative integer milliseconds rounded upward. A displayed 1,500 ms counts as a miss. Browser frame callbacks approximate presentation, not physical scanout. An optional output has a separate wait and completion interval.
- The session expires after 120 seconds. Cancellation is cooperative: an in-flight native operation or system dialog may remain until return or dismissal. A late confirmation cannot authorize a write. No claim of secure erasure from OS memory, swap or crash logs.
- A user-selected path may be mounted or synchronized even if it looks local. Clipboard history and other applications can also retain approved output. Use a disposable local folder and disable syncing for verification. Save creates a new file only; a failed storage device can leave a partial new file.
- macOS builds use an unstripped release profile with debug information for build dependencies to avoid a native linker failure during compilation. No runtime download is required for the English data. The native library is an offline prerequisite, not embedded. Local Rust builds may include compiler source paths. Before distributing test artifacts, remap build roots and the Rust sysroot with RUSTFLAGS, strip symbols on the final package (not during proc macro compilation) and inspect the ZIP.

## Offline voice review branch — Phase 02 only

The isolated Phase 02 work extends the Phase 01 foundation with default-off
TTS, a bounded worker and presentation-aware feedback. See the
[voice architecture and limitations](voice-architecture.md#phase-02-implementation).
It is not merged into main. Windows/macOS native speech playback and timing
remain unverified. No STT or voice approval was added.

## Offline voice review branch — Phase 03 only

The local Phase 03 branch preserves the Phase 02 revision and adds optional
hold-to-talk STT, bounded RAM audio, local pinned Vosk and a private text-only
preview. The Linux desktop keeps an unavailable fallback; a Linux test-only
library/model smoke processed synthetic silence. Windows/macOS speech capture
and permissions were not tested. No voice execution or approval, model assets
or GitHub publication. See [Phase 03 architecture](voice-architecture.md#phase-03-implementation).

## Offline voice review branch — Phase 04

On 2026-12-16, the exact Phase 03 base `2a401fb` was independently audited and
the Debian x86-64 cloud baseline reproduced: 49 regular Tauri, 22 core, 3
regular OCR, 13 frontend and 18 Python tests passed. A separate Linux Vosk
synthetic-silence test passed in a fresh network namespace, both optional OCR
tests passed, and selected TTS/STT cases passed five repetitions. SDK builds,
permissions, microphone behavior and real playback/transcription are **not
verified** on Windows or macOS for this stack. See the [Phase 04 QA report](voice-phase-4-qa-report.md),
[native setup protocol](voice-platform-setup.md), [Phase 05 prompt](voice-phase-5-native-integration-prompt.md)
and [unpublished PR draft](voice-phase-4-pr-draft.md). No production behavior
or dependencies changed; no push, merge, actual PR or Phase 05 execution.
