# Window capture · Windows and macOS

Choose the source by focusing one normal window of a different app, then
press the configured shortcut. Keep it in front until capture completes.
The scope is that **whole window**, not a screen region; move sensitive
content out of it first. There is no fallback to the desktop, another app,
or another window in the same app. An unavailable result means to restore,
resize or refocus the source, then try again. Don't retry protected content.
If focus moves to Seam before the shortcut callback, no frame is returned.

The callback snapshots the source before the panel can appear. A worker
rechecks identity and eligibility and passes one in-memory frame to Rust.
A resize, a change of focus, a closed source or expired request can discard
a capture. The native wait budget is 2.5 seconds, not a latency measurement.
The bridge rejects frames over 16,777,216 pixels or 16,384 pixels per edge,
invalid strides, all-black and fully transparent frames. OS redaction of part
of a frame may still look like blank content. This is not DRM detection.
No recording or stream is kept for the next trigger.

## Windows · MSVC

Minimum capture API: [Windows 10 1903 (build 18362)](https://learn.microsoft.com/en-us/windows/win32/api/windows.graphics.capture.interop/nf-windows-graphics-capture-interop-igraphicscaptureiteminterop-createforwindow).
Use a supported Windows release, the Desktop development with C++ workload,
a recent Windows SDK with C++/WinRT, and a D3D11-capable graphics driver.
The Win32 shortcut selects the foreground HWND, not a screen picker.
Windows Graphics Capture and its recording indicator remain in control.
The bridge checks availability, rejects known display restrictions and
uses the WGC item's pixel size, not logical coordinates or a monitor index.
For unsupported capture, check OS, graphics driver and session support.
If Windows policy denies access, ask an administrator; no fallback is tried.

## macOS · Apple silicon and Intel

Minimum 14.0 with a macOS 14+ SDK. Build on a Mac for
`aarch64-apple-darwin` or `x86_64-apple-darwin` using
`MACOSX_DEPLOYMENT_TARGET=14.0`. The first request can show the system
Screen Recording prompt. It intentionally returns no frame. Grant access
to Seam in System Settings → Privacy & Security → Screen Recording
(or Screen & System Audio Recording), relaunch if prompted, refocus
the intended app and press the shortcut again. Do the same after revoking
access. No microphone, Accessibility or Input Monitoring access is needed
by the capture bridge. [ScreenCaptureKit](https://developer.apple.com/documentation/screencapturekit/scscreenshotmanager)
is scoped to one desktop-independent window, using the filter's point-to-pixel
scale rather than assuming that all monitors are Retina.

macOS uses letter-based shortcut presets, starting with **Ctrl + Shift + J**.
These presets avoid Space, which [Siri can use](https://support.apple.com/en-asia/102650), without changing system settings.
If registration fails, Seam tries the next preset. A registered key can still
be intercepted by macOS or another app: choose another preset or click
**Capture in 3s**, then focus the desired window before the timer ends.

If capture fails, report the displayed `mac-…` stage and whether you used the
shortcut or timer. Diagnostics identify only the failed stage; they never
include a window identifier, app title, path, image or OCR output. The app does
not change source if a stage fails. Native behavior of the new presets must
still be verified on hardware.

## Checks to run

The platform-neutral mapping tests use synthetic bytes:
`cargo test --manifest-path src-tauri/Cargo.toml apple_windows`.
These do not exercise an OS capture or a shortcut.

Use an isolated session with only synthetic content visible. Record the
build, OS version, architecture, scaling and outcomes in the test log;
do not save screenshots, window titles or OCR text.

| Target | Manual verification needed |
| --- | --- |
| Windows MSVC | Terminal and PDF viewer at 100% and 150%; switch monitors, hold/release the shortcut, remap a conflict, cancel, minimize or close the source, verify no replacement window, quit and reuse the shortcut. |
| macOS arm64 | Deny, grant, relaunch, retry and revoke permission; move a test window between Retina and standard displays, repeat during capture, hold and release the shortcut, switch focus, remap a conflict, quit and reuse the shortcut. |
| macOS x86_64 | Repeat the same Mac sequence on Intel hardware; a cross-compile is not a device test. |

For all targets, confirm only one review opens per press, no Seam overlay
appears in the source, and no stale result appears on cancellation or denial.
Keep native status pending until these checks are observed.
