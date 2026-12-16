use super::{
    audio::{Hold, Pcm},
    Problem,
};
use std::{sync::Arc, time::Instant};

#[cfg(not(any(target_os = "windows", target_os = "macos")))]
pub(super) fn record(_: &Arc<Hold>, _: Instant, _: &dyn Fn()) -> Result<Pcm, Problem> {
    Err(Problem::Unavailable)
}

#[cfg(any(target_os = "windows", target_os = "macos"))]
pub(super) use system::record;

#[cfg(any(target_os = "windows", target_os = "macos"))]
mod system {
    use super::*;
    use crate::voice::stt::audio::can_capture;
    use cpal::{
        traits::{DeviceTrait, HostTrait, StreamTrait},
        SampleFormat, SizedSample, Stream, StreamConfig,
    };
    use std::{
        sync::{
            atomic::{AtomicU8, Ordering},
            Mutex,
        },
        thread,
        time::Duration,
    };

    const CAP: u8 = 1;
    const INVALID: u8 = 2;
    const DEVICE: u8 = 3;
    const DENIED: u8 = 4;

    #[derive(Clone)]
    struct Destination {
        pcm: Arc<Mutex<Option<Pcm>>>,
        signal: Arc<AtomicU8>,
        hold: Arc<Hold>,
        deadline: Instant,
    }

    #[cfg(target_os = "macos")]
    fn permission() -> Result<(), Problem> {
        unsafe extern "C" {
            fn seam_ptt_permission() -> i32;
        }
        // SAFETY: no pointers/handles; called only for an active local gesture.
        match unsafe { seam_ptt_permission() } {
            1 => Ok(()),
            0 => Err(Problem::PermissionRequired),
            _ => Err(Problem::PermissionDenied),
        }
    }

    #[cfg(target_os = "windows")]
    fn permission() -> Result<(), Problem> {
        // WASAPI reports authorization errors when opening the explicitly
        // requested input; no enumeration or probing merely on opt-in.
        Ok(())
    }

    fn denied(error: &str) -> bool {
        let normalized = error.to_ascii_lowercase();
        normalized.contains("0x80070005")
            || normalized.contains("e_accessdenied")
            || normalized.contains("access is denied")
    }

    fn stream<T: SizedSample>(
        device: &cpal::Device,
        config: &StreamConfig,
        sink: Destination,
        convert: fn(T) -> f32,
    ) -> Result<Stream, Problem> {
        let errors = sink.clone();
        device
            .build_input_stream(
                config,
                move |input: &[T], _| {
                    if sink.signal.load(Ordering::Acquire) != 0
                        || !can_capture(&sink.hold, sink.deadline)
                    {
                        return;
                    }
                    let update =
                        sink.pcm.try_lock().ok().and_then(|mut guard| {
                            guard.as_mut().map(|pcm| pcm.push(input, convert))
                        });
                    let status = match update {
                        Some(Ok(false)) => 0,
                        Some(Ok(true)) => CAP,
                        Some(Err(_)) | None => INVALID,
                    };
                    if status != 0 {
                        let _ = sink.signal.compare_exchange(
                            0,
                            status,
                            Ordering::AcqRel,
                            Ordering::Acquire,
                        );
                    }
                },
                move |err| {
                    // No error text or device description leaves this boundary.
                    if can_capture(&errors.hold, errors.deadline) {
                        let code = if denied(&err.to_string()) {
                            DENIED
                        } else {
                            DEVICE
                        };
                        errors.signal.store(code, Ordering::Release);
                    }
                },
                None,
            )
            .map_err(|e| {
                if matches!(e, cpal::BuildStreamError::StreamConfigNotSupported) {
                    Problem::UnsupportedAudio
                } else if denied(&e.to_string()) {
                    Problem::PermissionDenied
                } else {
                    Problem::MicrophoneUnavailable
                }
            })
    }

    pub(in crate::voice::stt) fn record(
        hold: &Arc<Hold>,
        deadline: Instant,
        listening: &dyn Fn(),
    ) -> Result<Pcm, Problem> {
        if !can_capture(hold, deadline) {
            return Err(Problem::Cancelled);
        }
        permission()?;
        let host = cpal::default_host();
        let device = host
            .default_input_device()
            .ok_or(Problem::MicrophoneUnavailable)?;
        let supported = device.default_input_config().map_err(|e| {
            if denied(&e.to_string()) {
                Problem::PermissionDenied
            } else {
                Problem::MicrophoneUnavailable
            }
        })?;
        let format = supported.sample_format();
        let config = supported.config();
        let pcm = Arc::new(Mutex::new(Some(Pcm::new(
            config.sample_rate.0,
            config.channels,
        )?)));
        let signal = Arc::new(AtomicU8::new(0));
        let sink = Destination {
            pcm: Arc::clone(&pcm),
            signal: Arc::clone(&signal),
            hold: Arc::clone(hold),
            deadline,
        };
        // Check after permission and device negotiation, again before playing.
        if !can_capture(hold, deadline) {
            return Err(Problem::Cancelled);
        }
        let input = match format {
            SampleFormat::F32 => stream(&device, &config, sink, |s: f32| s),
            SampleFormat::I16 => stream(&device, &config, sink, |s: i16| f32::from(s) / 32768.0),
            SampleFormat::U16 => stream(&device, &config, sink, |s: u16| {
                (f32::from(s) - 32768.0) / 32768.0
            }),
            _ => Err(Problem::UnsupportedAudio),
        }?;
        if !can_capture(hold, deadline) {
            return Err(Problem::Cancelled);
        }
        input.play().map_err(|e| {
            if denied(&e.to_string()) {
                Problem::PermissionDenied
            } else {
                Problem::MicrophoneUnavailable
            }
        })?;
        if can_capture(hold, deadline) {
            listening();
        }
        while can_capture(hold, deadline) && signal.load(Ordering::Acquire) == 0 {
            thread::sleep(Duration::from_millis(4));
        }
        drop(input); // No stream survives a success or any return path.
        if hold.cancelled() {
            return Err(Problem::Cancelled);
        }
        match signal.load(Ordering::Acquire) {
            INVALID => return Err(Problem::InvalidAudio),
            DEVICE => return Err(Problem::MicrophoneUnavailable),
            DENIED => return Err(Problem::PermissionDenied),
            _ => {}
        }
        pcm.lock()
            .map_err(|_| Problem::InvalidAudio)?
            .take()
            .ok_or(Problem::InvalidAudio)
    }
}
