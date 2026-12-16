use std::{
    sync::atomic::{AtomicU8, Ordering},
    sync::Arc,
    time::{Duration, Instant},
};
use zeroize::Zeroizing;

use super::Problem;
use crate::voice::contracts::Cancellation;

pub const MODEL_RATE: u32 = 8_000;
pub const MAX_CAPTURE: Duration = Duration::from_secs(3);
pub const MAX_MODEL_SAMPLES: usize = 24_000;
#[cfg(any(test, target_os = "windows", target_os = "macos"))]
pub const MAX_INPUT_SAMPLES: usize = 48_000 * 3 * 2;

/// Release allows inference, cancellation discards capture and any result.
#[derive(Default)]
pub struct Hold(AtomicU8, Arc<Cancellation>);

impl Hold {
    pub fn release(&self) {
        let _ = self
            .0
            .compare_exchange(0, 1, Ordering::AcqRel, Ordering::Acquire);
    }

    pub fn cancel(&self) {
        self.1.cancel();
        self.0.store(2, Ordering::Release);
    }

    pub fn held(&self) -> bool {
        self.0.load(Ordering::Acquire) == 0 && !self.1.is_cancelled()
    }

    pub fn cancellation(&self) -> &Cancellation {
        &self.1
    }

    pub fn cancel_handle(&self) -> &Arc<Cancellation> {
        &self.1
    }

    pub fn cancelled(&self) -> bool {
        self.1.is_cancelled()
    }
}

/// Fixed-size, interleaved application buffer. Zeroizing clears the
/// initialized storage on drop; there is no file or serialization interface.
pub struct Pcm {
    rate: u32,
    channels: usize,
    data: Zeroizing<Vec<f32>>,
    used: usize,
}

impl Pcm {
    #[cfg(any(test, target_os = "windows", target_os = "macos"))]
    pub fn new(rate: u32, channels: u16) -> Result<Self, Problem> {
        if !(8_000..=48_000).contains(&rate) || !(1..=2).contains(&channels) {
            return Err(Problem::UnsupportedAudio);
        }
        let channels = channels as usize;
        let cap = rate as usize * MAX_CAPTURE.as_secs() as usize * channels;
        Ok(Self {
            rate,
            channels,
            data: Zeroizing::new(vec![0.0; cap]),
            used: 0,
        })
    }

    /// Runs in the input callback. Convert primitive samples without allocating
    /// or resampling; clip a final complete frame at the fixed capture limit.
    #[cfg(any(test, target_os = "windows", target_os = "macos"))]
    pub fn push<T: Copy>(
        &mut self,
        input: &[T],
        convert: impl Fn(T) -> f32,
    ) -> Result<bool, Problem> {
        if !input.len().is_multiple_of(self.channels) || input.len() > MAX_INPUT_SAMPLES {
            return Err(Problem::InvalidAudio);
        }
        let count = input.len().min(self.data.len() - self.used);
        for (slot, &sample) in self.data[self.used..self.used + count]
            .iter_mut()
            .zip(input)
        {
            let value = convert(sample);
            if !value.is_finite() {
                return Err(Problem::InvalidAudio);
            }
            *slot = value.clamp(-1.0, 1.0);
        }
        self.used += count;
        Ok(self.used == self.data.len())
    }

    fn mono(&self, frame: usize) -> f32 {
        let first = self.data[frame * self.channels];
        if self.channels == 2 {
            (first + self.data[frame * self.channels + 1]) * 0.5
        } else {
            first
        }
    }

    /// Frame average on downsample to reduce aliasing, interpolation on
    /// upsample. Accumulates only bounded mono PCM on the recognition worker.
    pub fn normalize(&self, hold: &Hold) -> Result<Zeroizing<Vec<i16>>, Problem> {
        let frames = self.used / self.channels;
        // Brief accidental taps do not attempt recognition.
        if frames < self.rate as usize / 20 {
            return Err(Problem::InvalidAudio);
        }
        let rate = self.rate as usize;
        let out_rate = MODEL_RATE as usize;
        let count = (frames * out_rate / rate).min(MAX_MODEL_SAMPLES);
        let mut out = Zeroizing::new(vec![0; count]);
        for (i, slot) in out.iter_mut().enumerate() {
            if i.is_multiple_of(128) && hold.cancelled() {
                return Err(Problem::Cancelled);
            }
            let left = i * rate / out_rate;
            let value = if rate > out_rate {
                let right = ((i + 1) * rate / out_rate).min(frames);
                (left..right).map(|f| self.mono(f)).sum::<f32>() / (right - left) as f32
            } else {
                let mix = (i * rate % out_rate) as f32 / out_rate as f32;
                let a = self.mono(left);
                let b = self.mono((left + 1).min(frames - 1));
                a + (b - a) * mix
            };
            *slot = if value <= -1.0 {
                i16::MIN
            } else {
                (value * f32::from(i16::MAX)).round() as i16
            };
        }
        if hold.cancelled() {
            return Err(Problem::Cancelled);
        }
        Ok(out)
    }
}

pub fn can_capture(hold: &Hold, deadline: Instant) -> bool {
    hold.held() && Instant::now() < deadline
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hard_cap_and_complete_frames() {
        let mut pcm = Pcm::new(48_000, 2).unwrap();
        assert_eq!(pcm.data.len(), MAX_INPUT_SAMPLES);
        assert!(!pcm.push(&[0.5; 2], |s| s).unwrap());
        assert!(pcm.push(&vec![0.; MAX_INPUT_SAMPLES], |s| s).unwrap());
        assert_eq!(pcm.used, MAX_INPUT_SAMPLES);
        assert_eq!(
            pcm.normalize(&Hold::default()).unwrap().len(),
            MAX_MODEL_SAMPLES
        );
        assert!(matches!(pcm.push(&[0.], |s| s), Err(Problem::InvalidAudio)));
        assert!(matches!(
            pcm.push(&vec![0.; MAX_INPUT_SAMPLES + 2], |s| s),
            Err(Problem::InvalidAudio)
        ));
    }

    #[test]
    fn folds_channels_and_maps_samples_with_bounded_resampling() {
        let mut pcm = Pcm::new(48_000, 2).unwrap();
        pcm.push(&[0.5, -0.5].repeat(4800), |s| s).unwrap();
        let out = pcm.normalize(&Hold::default()).unwrap();
        assert_eq!(out.len(), 800);
        assert!(out.iter().all(|&s| s == 0));
        let mut pcm = Pcm::new(8_000, 1).unwrap();
        pcm.push(&[-32768_i16; 800], |s| f32::from(s) / 32768.0)
            .unwrap();
        let out = pcm.normalize(&Hold::default()).unwrap();
        assert_eq!(out.len(), 800);
        assert!(out.iter().all(|&s| s == i16::MIN));
    }

    #[test]
    fn unsupported_invalid_empty_and_cancelled_audio_are_controlled() {
        assert!(matches!(
            Pcm::new(96_000, 1),
            Err(Problem::UnsupportedAudio)
        ));
        assert!(matches!(
            Pcm::new(48_000, 3),
            Err(Problem::UnsupportedAudio)
        ));
        let mut pcm = Pcm::new(16_000, 1).unwrap();
        assert!(matches!(
            pcm.normalize(&Hold::default()),
            Err(Problem::InvalidAudio)
        ));
        assert!(matches!(
            pcm.push(&[f32::NAN], |s| s),
            Err(Problem::InvalidAudio)
        ));
        pcm.push(&[0.; 1600], |s| s).unwrap();
        let hold = Hold::default();
        assert!(!can_capture(
            &hold,
            Instant::now() - Duration::from_millis(1)
        ));
        assert!(can_capture(&hold, Instant::now() + MAX_CAPTURE));
        hold.release();
        assert!(!can_capture(&hold, Instant::now() + MAX_CAPTURE));
        hold.cancel();
        hold.release();
        assert!(matches!(pcm.normalize(&hold), Err(Problem::Cancelled)));
    }
}
