//! Worker-owned C ABI for a pinned, locally provisioned Vosk 0.3.45.
use super::{
    audio::{MAX_MODEL_SAMPLES, MODEL_RATE},
    model, Problem, Recognizer,
};
use crate::voice::contracts::{Cancellation, UntrustedTranscript, VoiceError};
use libloading::Library;
use serde::Deserialize;
use std::{
    ffi::{c_char, c_void, CStr, CString},
    path::Path,
    ptr::NonNull,
};
use zeroize::Zeroizing;

#[cfg(target_os = "windows")]
const NATIVE: (&str, &str, &str) = ("windows-x64", "libvosk.dll", include_str!("pins/win64.txt"));
#[cfg(target_os = "macos")]
const NATIVE: (&str, &str, &str) = (
    "macos-universal",
    "libvosk.dylib",
    include_str!("pins/macos.txt"),
);
#[cfg(all(test, target_os = "linux"))]
const NATIVE: (&str, &str, &str) = (
    "linux-test",
    "libvosk.so",
    include_str!("pins/linux-test.txt"),
);

type Free = unsafe extern "C" fn(*mut c_void);
type NewRec = unsafe extern "C" fn(*mut c_void, f32) -> *mut c_void;
type Accept = unsafe extern "C" fn(*mut c_void, *const i16, i32) -> i32;
type ResultJson = unsafe extern "C" fn(*mut c_void) -> *const c_char;

struct Local {
    model: NonNull<c_void>,
    free_model: Free,
    new_rec: NewRec,
    free_rec: Free,
    accept: Accept,
    result: ResultJson,
    final_result: ResultJson,
    _lib: Library,
}

impl Drop for Local {
    fn drop(&mut self) {
        // SAFETY: worker owns the model; no recognizer survives a recognition call.
        unsafe { (self.free_model)(self.model.as_ptr()) }
    }
}

struct Handle(NonNull<c_void>, Free);
impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: one owned recognizer; its model and library are still alive.
        unsafe { (self.1)(self.0.as_ptr()) }
    }
}

pub(super) fn open(root: &Path) -> Result<Box<dyn Recognizer>, Problem> {
    let model_dir = root.join(model::MODEL_DIRECTORY);
    model::model(&model_dir)?;
    let lib_dir = root.join(NATIVE.0);
    model::verify(&lib_dir, NATIVE.2)?;
    let location = lib_dir.join(NATIVE.1);
    // SAFETY: exact absolute paths, pinned bytes and an audited FFI interface.
    // The production resource tree must not be writable by untrusted users.
    #[cfg(windows)]
    let lib: Library =
        unsafe { libloading::os::windows::Library::load_with_flags(location, 0x100 | 0x800) }
            .map_err(|_| Problem::ModelUnavailable)?
            .into();
    #[cfg(not(windows))]
    let lib = unsafe {
        libloading::os::unix::Library::open(
            Some(location),
            libloading::os::unix::RTLD_NOW | libloading::os::unix::RTLD_LOCAL,
        )
    }
    .map_err(|_| Problem::ModelUnavailable)?
    .into();
    let lib: Library = lib;
    let path = CString::new(model_dir.to_str().ok_or(Problem::ModelUnavailable)?)
        .map_err(|_| Problem::ModelUnavailable)?;

    // SAFETY: these signatures were checked against the version-pinned
    // official vosk_api.h. Resolve all symbols before creating the model.
    unsafe {
        let free_model = *lib
            .get(b"vosk_model_free\0")
            .map_err(|_| Problem::ModelUnavailable)?;
        let new_rec = *lib
            .get(b"vosk_recognizer_new\0")
            .map_err(|_| Problem::ModelUnavailable)?;
        let free_rec = *lib
            .get(b"vosk_recognizer_free\0")
            .map_err(|_| Problem::ModelUnavailable)?;
        let accept = *lib
            .get(b"vosk_recognizer_accept_waveform_s\0")
            .map_err(|_| Problem::ModelUnavailable)?;
        let result = *lib
            .get(b"vosk_recognizer_result\0")
            .map_err(|_| Problem::ModelUnavailable)?;
        let final_result = *lib
            .get(b"vosk_recognizer_final_result\0")
            .map_err(|_| Problem::ModelUnavailable)?;
        let logging = lib
            .get::<unsafe extern "C" fn(i32)>(b"vosk_set_log_level\0")
            .map_err(|_| Problem::ModelUnavailable)?;
        let create = lib
            .get::<unsafe extern "C" fn(*const c_char) -> *mut c_void>(b"vosk_model_new\0")
            .map_err(|_| Problem::ModelUnavailable)?;
        logging(-1);
        let model = NonNull::new(create(path.as_ptr())).ok_or(Problem::ModelUnavailable)?;
        Ok(Box::new(Local {
            model,
            free_model,
            new_rec,
            free_rec,
            accept,
            result,
            final_result,
            _lib: lib,
        }))
    }
}

#[derive(Deserialize)]
struct VoskResult {
    text: ZeroizingText,
}

#[derive(Deserialize)]
#[serde(transparent)]
struct ZeroizingText(String);
impl Drop for ZeroizingText {
    fn drop(&mut self) {
        use zeroize::Zeroize;
        self.0.zeroize();
    }
}

fn append(out: &mut String, raw: &[u8]) -> Result<(), VoiceError> {
    if raw.len() > 4096 {
        return Err(VoiceError::InvalidRequest);
    }
    let part: VoskResult = serde_json::from_slice(raw).map_err(|_| VoiceError::BackendFailure)?;
    let text = part.text.0.trim();
    if !text.is_empty() {
        if out.len() + usize::from(!out.is_empty()) + text.len() > UntrustedTranscript::MAX_BYTES {
            return Err(VoiceError::InvalidRequest);
        }
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(text);
    }
    Ok(())
}

impl Recognizer for Local {
    fn recognize(&mut self, audio: &[i16], cancel: &Cancellation) -> Result<String, VoiceError> {
        if audio.is_empty() || audio.len() > MAX_MODEL_SAMPLES {
            return Err(VoiceError::InvalidRequest);
        }
        if cancel.is_cancelled() {
            return Err(VoiceError::Cancelled);
        }
        // SAFETY: model is live and worker-owned; use the pinned model's 8 kHz.
        let handle = Handle(
            NonNull::new(unsafe { (self.new_rec)(self.model.as_ptr(), MODEL_RATE as f32) })
                .ok_or(VoiceError::BackendFailure)?,
            self.free_rec,
        );
        let mut result = Zeroizing::new(String::new());
        for chunk in audio.chunks(640) {
            if cancel.is_cancelled() {
                return Err(VoiceError::Cancelled);
            }
            // SAFETY: recognizer is live, each slice is valid for the bounded call.
            match unsafe { (self.accept)(handle.0.as_ptr(), chunk.as_ptr(), chunk.len() as i32) } {
                0 => {}
                1 => collect(&mut result, &handle, self.result)?,
                _ => return Err(VoiceError::BackendFailure),
            }
        }
        if cancel.is_cancelled() {
            return Err(VoiceError::Cancelled);
        }
        collect(&mut result, &handle, self.final_result)?;
        if cancel.is_cancelled() {
            return Err(VoiceError::Cancelled);
        }
        Ok(std::mem::take(&mut *result))
    }
}

fn collect(out: &mut String, handle: &Handle, f: ResultJson) -> Result<(), VoiceError> {
    // SAFETY: Vosk returns a borrowed NUL-terminated string valid until the
    // next recognizer call; use it only within this call and never log it.
    let p = unsafe { f(handle.0.as_ptr()) };
    if p.is_null() {
        return Err(VoiceError::BackendFailure);
    }
    append(out, unsafe { CStr::from_ptr(p) }.to_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decoder_has_bounded_untrusted_text_and_safe_errors() {
        let mut out = String::new();
        append(&mut out, br#"{"text":"approve"}"#).unwrap();
        append(&mut out, br#"{"text":"save send"}"#).unwrap();
        assert_eq!(out, "approve save send");
        assert_eq!(
            append(&mut out, b"invalid"),
            Err(VoiceError::BackendFailure)
        );
        assert_eq!(
            append(&mut out, &[b' '; 4097]),
            Err(VoiceError::InvalidRequest)
        );
    }

    #[test]
    #[ignore = "Requires verified Vosk/model staging via SEAM_STT_SMOKE_ROOT; no microphone"]
    fn model_loads_and_runs_on_synthetic_silence() {
        let root = std::env::var_os("SEAM_STT_SMOKE_ROOT")
            .map(std::path::PathBuf::from)
            .unwrap();
        let mut engine = open(&root).expect("pinned engine and model");
        let result = engine
            .recognize(&[0; MODEL_RATE as usize], &Cancellation::default())
            .unwrap();
        assert!(result.trim().is_empty());
    }
}
