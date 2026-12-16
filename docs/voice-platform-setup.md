# Native voice setup and acceptance protocol

**Phase 04 handoff, 2026-12-16.** Source baseline: `2a401fba76240306929dee43249e9e63bb598ef3`. The steps below are for an authorized native lab test, not an assertion that either native build has passed. Use a private checkout and a disposable profile/device. Record each platform and architecture separately.

## Both platforms: build and provision

1. From the repository root, record `git status --short`, `git rev-parse HEAD`, `rustc -Vv`, `node -v`, `npm -v`, and the OS version, architecture and SDK. Use [Rustup](https://v2.tauri.app/start/prerequisites/), the pinned Rust 1.95.0 with rustfmt/Clippy, Node 22.22.3, npm 10.9.8 and Python 3.10+. Install dependencies on the build machine, never on first application launch.
2. Run `npm ci --ignore-scripts --no-audit --no-fund`, then `python -B tools/prepare_ocr.py` (use `python3` where appropriate). Run the Rust and frontend commands in the [QA report](voice-phase-4-qa-report.md). The visual workflow also needs the trusted local Tesseract 5 runtime, separately from Vosk; see [OCR setup](ocr.md). Do not run the OCR tool's explicit download mode for offline validation.
3. Acquire the following exact assets from the named sources as a distinct, approved **provisioning** step. Keep originals, checksums and license records outside Git. Refuse replacements or changed hashes; if a source is unavailable, use only a trusted copy matching exactly, or stop.

| Source | Archive SHA-256 | Install subtree |
|---|---|---|
| [Vosk catalogue](https://alphacephei.com/vosk/models), `vosk-model-small-en-in-0.4.zip` | `20663dcac4d5cb783a579c54d98339344a688e4ec6e1b4a4b059fd1235454cc7` | Intact `vosk-model-small-en-in-0.4/` tree; 14 files, 56,700,192 unpacked bytes, 8 kHz MFCC |
| [Official Vosk Win64 v0.3.45 archive](https://github.com/alphacep/vosk-api/releases/download/v0.3.45/vosk-win64-0.3.45.zip) | `f1dcc9cca460630f81ea8f71794f69c80bed6556d2a4e6237b5785e1d2dff34b` | `windows-x64/` with only `libvosk.dll`, `libgcc_s_seh-1.dll`, `libstdc++-6.dll`, `libwinpthread-1.dll` |
| [Alpha Cephei Vosk 0.3.45 Maven JAR](https://repo.maven.apache.org/maven2/com/alphacephei/vosk/0.3.45/vosk-0.3.45.jar) | `9e38e96e4448a41d889bb254b2f8424945554945c6e77e1cd97a3d8633fac2ba` | Extract only `darwin/libvosk.dylib` to `macos-universal/libvosk.dylib`; no Java runtime |

Use PowerShell `Get-FileHash -Algorithm SHA256 -LiteralPath <archive>` or macOS `shasum -a 256 <archive>` **before extracting**. These are project-recorded hashes rather than an independent publisher signature. Keep the upstream model README with the model and preserve the Apache-2.0 Vosk/model/CPAL notices and applicable Vosk/Kaldi and GNU runtime notices in separate distribution documentation, not as additional files inside pin-checked directories. Release packaging needs its own binary redistribution review.

### Local staging and resource resolution

The app does **not** read the current directory or PATH for STT. `main.rs` obtains Tauri `resource_dir()`; `voice/stt/mod.rs` appends `resources/stt`. The **current packaged configuration includes OCR and fonts only**. A successful package build alone will still report the recognizer unavailable. Do not modify tracked configuration, turn off signature checks, or treat manual lab provisioning as an installer feature.

- **Windows lab install:** Resolve the directory containing the actual installed executable (or the executable under `src-tauri/target/<profile>/`, with an extra target-triple directory if supplied). Stage the intact model and `windows-x64` under `<exe-dir>/resources/stt/`. Stage the independently trusted Tesseract DLLs beside the executable, not in the Vosk directory.
- **macOS dev lab:** For a Cargo output executable in `src-tauri/target/<profile>/` (or the target-triple variant), the pinned Tauri resource resolver normally uses that executable directory. Stage the two STT subtrees there under `resources/stt/`. For microphone/TCC acceptance use the final lab `.app` identity, not a bare executable or Terminal permission as a substitute. The bundle location is `Seam.app/Contents/Resources/resources/stt/`. Stage in a disposable build/bundle before the final lab signing step, preserving the project OCR/fonts resources. Stop if changing the bundle invalidates its seal or if library validation rejects Vosk; resolve the lab signing/packaging workflow under separate Phase 05 approval. Do not copy assets into an already signed distribution bundle.
- Ensure the installation-owned root and intermediate directories are not writable by untrusted users. Run the manifest verification below on the **actual** target layout after copying, and again after any signing/packaging. Extra files (including `.DS_Store`), symlinks and Windows reparse points inside pin-checked trees are rejected. The app hashes, then opens files by path; hashes are not protection against concurrent replacement in an untrusted directory. No model/native binaries should appear in `git status`.

### Verify every staged file

From the checkout root, save the following helper **outside the repo** as `verify-seam-stt.py`. Run `python <helper> <absolute-resources/stt-directory> win64` on Windows or `python3 <helper> <absolute-resources/stt-directory> macos` on macOS. It reads the checked-in manifests and checks the target directories, without loading Vosk or doing any networking.

```python
import hashlib
import os
from pathlib import Path
import stat
import sys

root = Path(sys.argv[1])
platform = sys.argv[2]
native = {"win64": "windows-x64", "macos": "macos-universal"}[platform]
pins = Path("src-tauri/src/voice/stt/pins")
if not root.is_absolute():
    raise SystemExit("Use the absolute app resource path")

def plain(path):
    m = path.lstat()
    if stat.S_ISLNK(m.st_mode) or getattr(m, "st_file_attributes", 0) & 0x400:
        raise SystemExit(f"Linked or reparse object: {path.name}")
    return m

plain(root)
for pin, directory in [("model", "vosk-model-small-en-in-0.4"), (platform, native)]:
    base = root / directory
    if not stat.S_ISDIR(plain(base).st_mode):
        raise SystemExit(f"Not a directory: {directory}")
    expected = {}
    for line in (pins / (pin + ".txt")).read_text(encoding="utf-8").splitlines():
        digest, size, name = line.split(" ", 2)
        expected[name] = (digest, int(size))
    seen = set()
    for current, dirs, names in os.walk(base, followlinks=False, onerror=lambda error: sys.exit(str(error))):
        for name in dirs:
            path = Path(current) / name
            relative = path.relative_to(base).as_posix()
            if not stat.S_ISDIR(plain(path).st_mode) or not any(p.startswith(relative + "/") for p in expected):
                raise SystemExit(f"Unrecognized directory: {relative}")
        for name in names:
            path = Path(current) / name
            relative = path.relative_to(base).as_posix()
            m = plain(path)
            if relative not in expected or not stat.S_ISREG(m.st_mode):
                raise SystemExit(f"Unrecognized file: {relative}")
            digest, size = expected[relative]
            if m.st_size != size:
                raise SystemExit(f"Size mismatch: {relative}")
            hasher = hashlib.sha256()
            with path.open("rb") as stream:
                for chunk in iter(lambda: stream.read(65536), b""):
                    hasher.update(chunk)
            if hasher.hexdigest() != digest:
                raise SystemExit(f"SHA-256 mismatch: {relative}")
            seen.add(relative)
    if seen != set(expected):
        raise SystemExit(f"Missing: {sorted(set(expected) - seen)}")
    print(f"{directory}: verified {len(seen)} files")
```

## Windows x64

- Project source baseline: Windows 10 1903+ x64 (the capture floor in the README, **not** a vendor support guarantee); prefer a supported, patched Windows 11 x64 clean machine. No ARM64 STT target is claimed. Use Visual Studio or Build Tools with **Desktop development with C++**, x64 MSVC and a current Windows SDK with C++/WinRT and SAPI headers/libs. The repository does not pin an exact SDK build number: record the installed version, and do not treat a lower SDK as verified. This project uses `cc` for C++20; no CMake Vosk build, Python sidecar, ASIO or extra audio SDK is required. The screen bridge also links WindowsApp/D3D11. Confirm Evergreen WebView2 is present, since the NSIS config skips installation; stage the official offline installer separately if needed.
- Open an x64 Developer PowerShell. Run `rustup target add x86_64-pc-windows-msvc --toolchain 1.95.0`, `where.exe cl`, and record `cl` output and the SDK selection. From the repository root use `npm run tauri -- build --target x86_64-pc-windows-msvc --bundles nsis`. Check `src-tauri/target/x86_64-pc-windows-msvc/release/bundle/`. Inspect DLL machine type/imports with `dumpbin /headers` and `dumpbin /dependents` where available. Install privately, stage assets as above, verify hashes and then launch the installed **Seam** application.
- Windows 11: **Settings → Privacy & security → Microphone**. Check **Microphone access**, **Let apps access your microphone**, and **Let desktop apps access your microphone**. Windows 10 uses **Settings → Privacy → Microphone**, with device/app/desktop access controls. Do not look for an individual Store-style toggle or require a per-app first-use prompt for this desktop build. The first press opens WASAPI only if ready and held; desktop denial may appear as Permission denied or Microphone unavailable depending on the OS error. Record the actual OS indicators and status. Use a disposable test profile, and restore the original privacy settings after testing.
- TTS uses locally installed SAPI desktop David/Zira and a working default output, not OneCore/default cloud voices. If none qualifies, mark TTS playback/arbitration **Not run / unavailable**, not passed. Record any localized or unclassified WASAPI error as a distinct result.

## macOS 14+, Apple silicon and Intel

- Use a macOS 14 or newer test host; the bundle and both Objective-C bridges target 14.0. Install Xcode or applicable Xcode Command Line Tools with a macOS 14+ SDK. Record `xcode-select -p`, `xcrun --sdk macosx --show-sdk-version`, `xcrun clang --version` and, for full Xcode, `xcodebuild -version`. If absent, follow Apple's CLT instructions and verify the active developer directory. WebKit is provided by the OS; install the project-recommended Tesseract 5 locally (Homebrew under `/opt/homebrew` or `/usr/local` as appropriate). No CMake, Java or Python runtime is needed for voice.
- On Apple silicon use `aarch64-apple-darwin`; on Intel use `x86_64-apple-darwin`. Set `TARGET` to the actual architecture, run `rustup target add "$TARGET" --toolchain 1.95.0` and `MACOSX_DEPLOYMENT_TARGET=14.0 npm run tauri -- build --target "$TARGET" --bundles app`. Inspect `src-tauri/target/$TARGET/release/bundle/macos/Seam.app`. Run `lipo -archs <executable>`, `lipo -archs <libvosk.dylib>`, and `otool -L <libvosk.dylib>`; save the output. The provisioned dylib has Intel and arm64 slices; that does not make a single-target app binary universal.
- Verify the final bundle's `Contents/Info.plist` with `plutil -lint` and `/usr/libexec/PlistBuddy -c 'Print :NSMicrophoneUsageDescription' <bundle>/Contents/Info.plist`; verify identity is `org.drishtinet.seam`. Tauri's config merger can read sibling `src-tauri/Info.plist`, but inspect the **built** one. CoreAudio captures input; AVFoundation checks privacy status. For an undetermined TCC state, the first explicit valid hold can request consent and returns a status requiring a fresh hold. Granting alone must not open a stream. Denial/recovery: **System Settings → Privacy & Security → Microphone**, use the application's switch where shown and relaunch if needed. Use a fresh authorized test profile/identity for a first-use test rather than resetting permissions indiscriminately. Screen Recording is a separate permission.
- Launch from the selected bundle, e.g. `open "<path>/Seam.app"`. Keep the same signed identity for the whole permission run. Check the final signature and nested library policy, including hardened runtime/library validation and microphone entitlement requirements for the chosen distribution or sandbox profile. Do not presume that an AppKit or TCC call works simply because the usage string exists. If signing changes a pinned dylib's bytes, halt for review of artifacts, license, trust and pin policy; do not re-pin or weaken validation in the lab. Notarization and a supported official distribution are not Phase 04 claims.
- TTS requires a local default output and an allowlisted installed system-bundle voice Fred or Alex. There is no voice download fallback. Record actual availability, talking and interruption separately.

## Manual test protocol

For **every** row, record: ID; OS build, hardware and actual architecture; app commit/build/signing identity; Rust/Node/npm and SDK versions; full model archive and staged native hashes; input/output device and permission state; steps; expected and actual result; Pass/Fail/Not run; private evidence location; limitations. Use non-personal content only, no raw audio attachments, no credentials or unredacted screen content.

| ID | Actions and expected results | Windows x64 | macOS arm64 / x64 (record separately) |
| --- | --- | --- | --- |
| N01 | Install prerequisites and clean-build from locked sources. Inspect executable, library slices/imports and, on macOS, final Info.plist/signature. | Not run | Not run |
| N02 | Launch with correct assets and again without them; both toggles OFF, no input indicator/device open, normal visual review still works. | Not run | Not run |
| N03 | Opt into PTT; wait for Hold to speak. Confirm pinned model & runtime load; opt-in alone must not open mic. Repeat with a missing or altered disposable asset; model-unavailable, while visual review works. | Not run | Not run |
| N04 | First explicit hold on clean permissions; record Windows desktop policy behavior or macOS TCC prompt and fresh-hold rule. Deny on separate pass; no capture and clean recovery. | Not run | Not run |
| N05 | Repeat with no default mic, then disconnect an external mic during capture. App stays usable and only controlled states occur. | Not run | Not run |
| N06 | Use pointer, Space and Enter in separate runs; hold, speak, release. Indicator stops; local processing ends with text or a controlled no-result. Verify OS capture end separately from UI status. | Not run | Not run |
| N07 | Hold for at least 5 seconds, then speak after second 3. Record accepted-press-to-cap and device-close intervals independently; no post-cap PCM should enter inference. | Not run | Not run |
| N08 | During hold and during processing separately test Escape, Dismiss, blur, lost pointer capture, new capture, OFF, window close and Quit. Stream closes; no late text, replay, or persistent recording. | Not run | Not run |
| N09 | With TTS enabled, start PTT while a review summary is speaking, then cause another accepted review around PTT. Verify stop-before-input, suppression, no overlap or stale replay, and TTS on the next eligible result. | Not run | Not run |
| N10 | Speak authorized evaluation and inert approval-like words. Text stays in the transcript; no Copy, Save, Send, execution or native approval. Use only the visual workflow to check native approval is still required. | Not run | Not run |
| N11 | With assets pre-provisioned, instrument process and relevant OS voice services for file and network activity; repeat normal/denied/cancel flows with egress denied. Report attempted vs successful activity, and distinguish shared OS traffic. | Not run | Not run |
| N12 | Run the release corpus and manual terminal/table/draft flows with voice OFF and ON. Compare native presentation latency under comparable load, without claiming an SLO from cloud or from OCR-only measurements. | Not run | Not run |

All native checklist rows above are unchecked. Record Windows desktop setting behavior separately from the macOS prompt. Linux desktop voice is intentionally unavailable; the Linux synthetic Vosk smoke in the [report](voice-phase-4-qa-report.md) is not a native device result. Full speech evaluation and evidence template are in the [Phase 05 prompt](voice-phase-5-native-integration-prompt.md).

## Official references checked 2026-12-16

- Windows: [MSVC C++ setup](https://learn.microsoft.com/en-us/cpp/build/vscpp-step-0-installation?view=msvc-170), [Windows SDK](https://learn.microsoft.com/en-us/windows/apps/windows-sdk/), [Rust MSVC targets](https://doc.rust-lang.org/rustc/platform-support/windows-msvc.html), [Evergreen WebView2 distribution](https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/distribution), [Microsoft desktop microphone controls](https://support.microsoft.com/en-us/windows/privacy/turn-on-app-permissions-for-your-microphone-in-windows), [WASAPI](https://learn.microsoft.com/en-us/windows/win32/coreaudio/wasapi).
- macOS: [Apple command-line tools](https://developer.apple.com/documentation/xcode/installing-the-command-line-tools), [microphone usage description](https://developer.apple.com/documentation/bundleresources/information-property-list/nsmicrophoneusagedescription), [microphone privacy controls](https://support.apple.com/guide/mac-help/control-access-to-the-microphone-on-mac-mchla1b1e1fe/mac), [AVFoundation access](https://developer.apple.com/documentation/avfoundation/avcapturedevice/requestaccess(for:completionhandler:)), [hardened runtime](https://developer.apple.com/documentation/security/hardened-runtime), [Tauri signing](https://v2.tauri.app/distribute/sign/macos/).
- Project dependencies: [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/), [Tauri resource handling](https://v2.tauri.app/develop/resources/), [Vosk releases](https://github.com/alphacep/vosk-api/releases/tag/v0.3.45), [Vosk model catalogue](https://alphacephei.com/vosk/models). Distributable bytes were validated against the cached archives and pins in Phase 04, not re-downloaded.
