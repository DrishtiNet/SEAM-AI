# Windows x64 offline installation check (#13)

**Not a standalone release.** The NSIS installer is configured to skip
WebView2 installation. It includes the local OCR model, not the Tesseract
engine or its dependent DLLs. Native Windows install, launch and OCR have
not been verified by this procedure's author.

If Seam opens but the reader is unavailable, the status at the bottom of the
main page distinguishes a missing or invalid English model from a runtime that
failed to initialize. For a runtime failure, check the independently verified
x64 Tesseract DLL and its dependencies beside Seam.exe, then restart. For a
model failure, repair the bundled assets instead of changing PATH.

## Prepare on a connected build machine

1. Use the pinned toolchain and [build instructions](../README.md) to produce
   the NSIS package for x86_64-pc-windows-msvc. Record the commit and installer
   SHA-256.
2. If the test image does not have WebView2, obtain the **x64 Evergreen
   Standalone Installer** from the [Microsoft WebView2 download
   page](https://developer.microsoft.com/microsoft-edge/webview2/). Do not
   choose the small online Bootstrapper. Check Authenticode with
   `Get-AuthenticodeSignature` on a machine with approved trust and revocation
   access. Confirm that `Status` is `Valid` and the publisher is Microsoft;
   record the verified installer SHA-256. Do not redistribute it without
   reviewing the applicable Microsoft terms.
3. Obtain a trusted, version-pinned **x64 Tesseract 5** build with the
   required C API described in [OCR setup](ocr.md). Obtain its dependent DLLs
   from the same reviewed build, plus exact licensing notices and runtime
   prerequisites. This repository does not endorse a particular Windows
   binary distributor or supply vetted Windows DLLs. On the build machine,
   use [DUMPBIN /DEPENDENTS](https://learn.microsoft.com/cpp/build/reference/dependents)
   on the actual artifacts, recursively reviewing non-OS dependencies. Inspect
   delay-load or dynamic dependencies against the build's documentation;
   the import list alone cannot prove all runtime requirements. If needed,
   prepare the official [VC++ Redistributable](https://learn.microsoft.com/cpp/windows/latest-supported-vc-redist)
   for the target through the same signed, offline staging process.
4. Keep a separate manifest of expected SHA-256 hex strings keyed by plain
   filename; include the exact Seam executable and every top-level DLL to
   deploy beside it, including exactly one compatible Tesseract DLL. Record
   the origin, version and redistribution notices separately. Establish
   expected hashes on the trusted build/source side, **not** by hashing
   existing DLLs on the target to make the check pass. Do not commit private
   artifacts or a fake example receipt.

## Check the staged files and prereqs

In a disposable Windows x64 VM, use a newly provisioned account and disable
external networking through the lab before installation. Verify the exact
transferred installer hashes. If needed, run the verified Microsoft Standalone
Installer; neither the review app nor its NSIS installer provisions WebView2.
On 64-bit Windows, [Microsoft documents these registry locations](https://learn.microsoft.com/microsoft-edge/webview2/concepts/distribution#detect-if-a-webview2-runtime-is-already-installed).
Use 64-bit PowerShell; a populated `pv` greater than `0.0.0.0` in at least one
location is a registration check, not proof that WebView2 can start:

~~~powershell
$client = '{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}'
Get-ItemProperty -ErrorAction SilentlyContinue -Name pv -LiteralPath @(
    "HKLM:\SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\$client"
    "HKCU:\Software\Microsoft\EdgeUpdate\Clients\$client"
) | Select-Object PSPath, pv
~~~

Install Seam into a path containing spaces, then stage **only the verified
runtime DLLs** beside Seam.exe. Its loader does not search the working directory
or PATH. Do not copy runtime DLLs into System32. The following checks can also
run on a trusted build machine over a copy; Python is review tooling, not a
Seam runtime dependency:

~~~powershell
py -3 -B tools/check_windows_stage.py "C:\Seam Review\Seam.exe" "C:\Evidence\seam-x64-hashes.json"
py -3 -B tools/check_bundle.py "C:\Seam Review"
~~~

Use the real install location and the resource root containing `resources/ocr`.
An inventory match is relative to the independently trusted expected hashes;
it does not verify signatures, license compliance, transitive dependencies,
WebView2 health, CPU features or loader success. Keep the installed app
directory read-only to the test account after staging.

To test the staging verifier itself on any platform with Python 3.10+, run:

~~~sh
python3 -B -m unittest discover -s tests -p 'test_windows_stage.py'
~~~

These tests use synthetic headers, never an installer or a vendor binary.

## Run the packaged model loader independently

On the Windows build machine first compile the existing opt-in test:

~~~powershell
cargo test --locked --release --manifest-path crates/seam-ocr/Cargo.toml --test packaged --no-run
~~~

This prints the test executable path in `target/release/deps`. Transfer exactly
that executable to the disposable VM after hashing it. Copy it beside the
Seam executable in the verified test stage **before** making the directory
read-only. This is not part of the installer or distribution. It loads the
same independently trusted Tesseract runtime as Seam and initializes the
bundled English model, without capturing the screen. Run from a different
working directory to confirm it does not rely on relative lookup from the
working directory:

~~~powershell
$env:SEAM_STAGED_RESOURCES = "C:\Seam Review"
& "C:\Seam Review\packaged-REPLACE_WITH_BUILD_HASH.exe" --ignored --exact packaged_ocr_load
~~~

In separate disposable copies, remove the Tesseract root DLL, then remove or
corrupt the model. Neither copy should pass. Keep this verification separate
from native host UI or benchmark evidence. Finally follow the
[three-app rehearsal](demo.md) in the exact installed bundle under a fresh
offline profile with no developer libraries or caches. Record prerequisites,
architecture, OS build, versions, artifact hashes and observed results.
Launching and quitting successfully is needed to demonstrate WebView2 startup.
Only the Windows run can verify clean offline installation; no static preflight
substitutes for it or proves that no network attempts occur.
