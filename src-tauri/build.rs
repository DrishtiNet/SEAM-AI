#[path = "native_build.rs"]
mod native;

fn main() {
    native::build();
    voice();
    tauri_build::build();
}

fn voice() {
    println!("cargo:rerun-if-changed=native/voice/voice.h");
    match std::env::var("CARGO_CFG_TARGET_OS").as_deref() {
        Ok("windows") => {
            println!("cargo:rerun-if-changed=native/voice/windows.cpp");
            cc::Build::new()
                .cpp(true)
                .file("native/voice/windows.cpp")
                .flag("/std:c++20")
                .compile("seam_voice");
            for lib in ["sapi", "ole32", "uuid"] {
                println!("cargo:rustc-link-lib={lib}");
            }
        }
        Ok("macos") => {
            println!("cargo:rerun-if-changed=native/voice/macos.m");
            cc::Build::new()
                .file("native/voice/macos.m")
                .file("native/voice/permission.m")
                .flag("-fblocks")
                .flag("-fobjc-arc")
                .flag("-mmacosx-version-min=14.0")
                .compile("seam_voice");
            println!("cargo:rerun-if-changed=native/voice/permission.m");
            for framework in [
                "AppKit",
                "AVFoundation",
                "CoreAudio",
                "CoreFoundation",
                "Foundation",
            ] {
                println!("cargo:rustc-link-lib=framework={framework}");
            }
        }
        _ => {}
    }
}
