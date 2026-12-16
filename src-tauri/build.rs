#[path = "native_build.rs"]
mod native;

fn main() {
    native::build();
    tauri_build::build();
}
