//! Platform-native speech bridges. Unsupported platforms fail closed.
use super::{contracts::VoiceError, controller::Backend};

#[cfg(any(target_os = "windows", target_os = "macos"))]
mod system {
    use super::*;
    use crate::voice::contracts::SpeechSummary;
    use std::{
        ffi::{c_char, c_void, CString},
        ptr::NonNull,
    };

    unsafe extern "C" {
        fn seam_voice_open() -> *mut c_void;
        fn seam_voice_speak(handle: *mut c_void, text: *const c_char) -> i32;
        fn seam_voice_stop(handle: *mut c_void) -> i32;
        fn seam_voice_active(handle: *mut c_void) -> i32;
        fn seam_voice_close(handle: *mut c_void);
    }

    // Neither Send nor Sync: creation, use and destruction all happen on the
    // worker. The C bridge owns a single handle until this Drop.
    struct Device(NonNull<c_void>);
    impl Backend for Device {
        fn start(&mut self, summary: SpeechSummary) -> Result<(), VoiceError> {
            let text = CString::new(summary.as_str()).map_err(|_| VoiceError::InvalidRequest)?;
            // SAFETY: live worker-owned handle; the bridge copies the text before return.
            native_result(unsafe { seam_voice_speak(self.0.as_ptr(), text.as_ptr()) })
        }
        fn stop(&mut self) -> Result<(), VoiceError> {
            // SAFETY: live worker-owned handle.
            native_result(unsafe { seam_voice_stop(self.0.as_ptr()) })
        }
        fn active(&mut self) -> Result<bool, VoiceError> {
            // SAFETY: live worker-owned handle.
            match unsafe { seam_voice_active(self.0.as_ptr()) } {
                0 => Ok(false),
                1 => Ok(true),
                _ => Err(VoiceError::BackendFailure),
            }
        }
    }
    impl Drop for Device {
        fn drop(&mut self) {
            // SAFETY: this is the sole owner and always drops on its worker.
            unsafe { seam_voice_close(self.0.as_ptr()) }
        }
    }

    fn native_result(code: i32) -> Result<(), VoiceError> {
        if code == 0 {
            Ok(())
        } else {
            Err(VoiceError::BackendFailure)
        }
    }

    pub fn open() -> Result<Box<dyn Backend>, VoiceError> {
        // SAFETY: called only from the worker; null indicates unavailable.
        let handle =
            NonNull::new(unsafe { seam_voice_open() }).ok_or(VoiceError::BackendUnavailable)?;
        Ok(Box::new(Device(handle)))
    }
}

#[cfg(any(target_os = "windows", target_os = "macos"))]
pub use system::open;

#[cfg(not(any(target_os = "windows", target_os = "macos")))]
pub fn open() -> Result<Box<dyn Backend>, VoiceError> {
    Err(VoiceError::BackendUnavailable)
}
