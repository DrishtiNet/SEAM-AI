//! Build only the selected platform's small native window bridge.
pub fn build() {
    println!("cargo:rerun-if-changed=native_build.rs");
    println!("cargo:rerun-if-changed=native/window.h");
    match std::env::var("CARGO_CFG_TARGET_OS").as_deref() {
        Ok("windows") => {
            assert_eq!(
                std::env::var("CARGO_CFG_TARGET_ENV").as_deref(),
                Ok("msvc"),
                "Seam's Windows capture requires MSVC and the Windows SDK"
            );
            println!("cargo:rerun-if-changed=native/window.cpp");
            cc::Build::new()
                .cpp(true)
                .file("native/window.cpp")
                // Use standard coroutines in the SDK C++/WinRT headers.
                .flag("/std:c++20")
                .flag("/EHsc")
                .flag("/utf-8")
                .compile("seam_window");
            for library in ["windowsapp", "d3d11", "user32", "runtimeobject"] {
                println!("cargo:rustc-link-lib={library}");
            }
        }
        Ok("macos") => {
            println!("cargo:rerun-if-changed=native/window.m");
            cc::Build::new()
                .file("native/window.m")
                .flag("-fobjc-arc")
                .flag("-fblocks")
                .flag("-mmacosx-version-min=14.0")
                .compile("seam_window");
            for framework in [
                "AppKit",
                "Foundation",
                "CoreGraphics",
                "CoreMedia",
                "CoreVideo",
                "ScreenCaptureKit",
            ] {
                println!("cargo:rustc-link-lib=framework={framework}");
            }
        }
        _ => {}
    }
}
