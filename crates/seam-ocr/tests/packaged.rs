//! Exercise real native loading from a staged, read-only resource directory.
use seam_ocr::Ocr;
use std::path::PathBuf;

#[test]
#[ignore = "Set SEAM_STAGED_RESOURCES to an extracted resource directory"]
fn packaged_ocr_load() {
    let base =
        PathBuf::from(std::env::var_os("SEAM_STAGED_RESOURCES").expect("No resource directory"));
    Ocr::load(&base.join("resources/ocr")).expect("Cannot open staged OCR");
}
