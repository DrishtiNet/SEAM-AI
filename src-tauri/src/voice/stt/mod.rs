//! Explicit local push-to-talk. The callback only fills bounded RAM; one
//! lazy application worker owns the recognizer, device lifetime and inference.
mod audio;
mod capture;
#[cfg(any(target_os = "windows", target_os = "macos", test))]
mod model;
#[cfg(any(target_os = "windows", target_os = "macos", test))]
mod vosk;

use super::{
    contracts::{Cancellation, OfflinePushToTalk, UntrustedTranscript, VoiceError},
    controller::Voice,
};
use audio::{Hold, Pcm, MAX_CAPTURE};
use serde::Serialize;
use std::{
    path::PathBuf,
    sync::{Arc, Condvar, Mutex, MutexGuard},
    thread,
    time::{Duration, Instant},
};
use zeroize::Zeroize;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Problem {
    Unavailable,
    ModelUnavailable,
    MicrophoneUnavailable,
    PermissionRequired,
    PermissionDenied,
    UnsupportedAudio,
    InvalidAudio,
    PlaybackBusy,
    RecognitionFailed,
    Cancelled,
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    #[default]
    Off,
    Preparing,
    Ready,
    Opening,
    Listening,
    Processing,
    TranscriptReady,
    Unavailable,
    ModelUnavailable,
    MicrophoneUnavailable,
    PermissionRequired,
    PermissionDenied,
    UnsupportedAudio,
    InvalidAudio,
    PlaybackBusy,
    RecognitionFailed,
    Cancelled,
}
impl From<Problem> for Status {
    fn from(value: Problem) -> Self {
        match value {
            Problem::Unavailable => Self::Unavailable,
            Problem::ModelUnavailable => Self::ModelUnavailable,
            Problem::MicrophoneUnavailable => Self::MicrophoneUnavailable,
            Problem::PermissionRequired => Self::PermissionRequired,
            Problem::PermissionDenied => Self::PermissionDenied,
            Problem::UnsupportedAudio => Self::UnsupportedAudio,
            Problem::InvalidAudio => Self::InvalidAudio,
            Problem::PlaybackBusy => Self::PlaybackBusy,
            Problem::RecognitionFailed => Self::RecognitionFailed,
            Problem::Cancelled => Self::Cancelled,
        }
    }
}

/// The only recognition IPC shape. Deliberately not Debug or Deserialize.
#[derive(Clone, Serialize)]
pub struct Snapshot {
    version: u64,
    enabled: bool,
    status: Status,
    last_press: u32,
    transcript: Option<String>,
    transcript_press: Option<u32>,
}

impl Drop for Snapshot {
    fn drop(&mut self) {
        if let Some(text) = &mut self.transcript {
            text.zeroize();
        }
    }
}

trait Recognizer {
    fn recognize(&mut self, audio: &[i16], cancel: &Cancellation) -> Result<String, VoiceError>;
}

struct Invocation<'a> {
    recognizer: &'a mut dyn Recognizer,
    audio: &'a [i16],
}
impl OfflinePushToTalk for Invocation<'_> {
    fn recognize_push_to_talk(
        &mut self,
        cancellation: &Cancellation,
    ) -> Result<UntrustedTranscript, VoiceError> {
        if cancellation.is_cancelled() {
            return Err(VoiceError::Cancelled);
        }
        let text = self.recognizer.recognize(self.audio, cancellation)?;
        if cancellation.is_cancelled() {
            return Err(VoiceError::Cancelled);
        }
        UntrustedTranscript::new(text)
    }
}

type Open = dyn Fn() -> Result<Box<dyn Recognizer>, Problem> + Send;
type Observe = dyn Fn(Snapshot) + Send;
type Capture = dyn Fn(&Arc<Hold>, Instant, &dyn Fn()) -> Result<Pcm, Problem> + Send;

#[derive(Clone)]
struct Press {
    id: u32,
    deadline: Instant,
    hold: Arc<Hold>,
}

#[derive(Default)]
struct State {
    enabled: bool,
    epoch: u64,
    version: u64,
    shutdown: bool,
    spawned: bool,
    done: bool,
    loaded: bool,
    status: Status,
    last_press: u32,
    current: Option<Press>,
    pending: Option<Press>,
    transcript: Option<String>,
    transcript_press: Option<u32>,
}

impl State {
    fn snapshot(&self) -> Snapshot {
        Snapshot {
            version: self.version,
            enabled: self.enabled,
            status: self.status,
            last_press: self.last_press,
            transcript: self.transcript.clone(),
            transcript_press: self.transcript_press,
        }
    }

    fn wipe_transcript(&mut self) {
        self.transcript_press = None;
        if let Some(mut transcript) = self.transcript.take() {
            transcript.zeroize();
        }
    }

    fn valid(&self, epoch: u64, press: &Press) -> bool {
        self.epoch == epoch
            && self.enabled
            && !self.shutdown
            && self.current.as_ref().is_some_and(|p| p.id == press.id)
            && !press.hold.cancelled()
    }
}
#[derive(Default)]
struct Shared {
    state: Mutex<State>,
    cv: Condvar,
}
impl Shared {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }
    fn change(&self, s: &mut State) {
        s.version = s.version.wrapping_add(1);
        self.cv.notify_all();
    }
}

pub struct Stt {
    shared: Arc<Shared>,
    voice: Arc<Voice>,
}
impl Stt {
    pub fn new(voice: Arc<Voice>) -> Self {
        Self {
            shared: Arc::new(Shared::default()),
            voice,
        }
    }

    pub fn snapshot(&self) -> Snapshot {
        self.shared.lock().snapshot()
    }

    pub fn set_enabled(
        &self,
        enabled: bool,
        resources: Option<PathBuf>,
        observe: impl Fn(Snapshot) + Send + 'static,
    ) -> Snapshot {
        self.configure(
            enabled,
            Box::new(move || open_local(resources.as_deref())),
            Box::new(capture::record),
            Box::new(observe),
        )
    }

    fn configure(
        &self,
        enabled: bool,
        factory: Box<Open>,
        input: Box<Capture>,
        observe: Box<Observe>,
    ) -> Snapshot {
        let spawn = {
            let mut s = self.shared.lock();
            if s.shutdown || s.enabled == enabled {
                return s.snapshot();
            }
            s.enabled = self.voice.set_stt(enabled);
            s.epoch = s.epoch.wrapping_add(1);
            s.loaded = false;
            if let Some(p) = &s.current {
                p.hold.cancel();
            }
            if s.pending.take().is_some() {
                s.current = None;
            }
            s.wipe_transcript();
            s.status = if s.enabled {
                Status::Preparing
            } else {
                Status::Off
            };
            self.shared.change(&mut s);
            let spawn = s.enabled && !s.spawned;
            s.spawned |= spawn;
            spawn
        };
        if spawn {
            let shared = Arc::clone(&self.shared);
            let voice = Arc::clone(&self.voice);
            if thread::Builder::new()
                .name("seam-local-stt".into())
                .spawn(move || run(&shared, &voice, &*factory, &*input, &*observe))
                .is_err()
            {
                let mut s = self.shared.lock();
                s.spawned = false;
                if s.enabled && !s.shutdown {
                    s.status = Status::Unavailable;
                }
                self.shared.change(&mut s);
            }
        }
        self.snapshot()
    }

    pub fn press(&self, id: u32) -> Snapshot {
        let mut s = self.shared.lock();
        if id <= s.last_press {
            return s.snapshot();
        }
        s.last_press = id;
        if s.enabled && self.voice.stt_active() && s.loaded && !s.shutdown && s.current.is_none() {
            let press = Press {
                id,
                deadline: Instant::now() + MAX_CAPTURE,
                hold: Arc::new(Hold::default()),
            };
            s.current = Some(press.clone());
            s.pending = Some(press);
            s.wipe_transcript();
            s.status = Status::Opening;
        }
        self.shared.change(&mut s);
        s.snapshot()
    }

    pub fn release(&self, id: u32) -> Snapshot {
        let mut s = self.shared.lock();
        // Tombstone a release that arrives before its corresponding press IPC.
        s.last_press = s.last_press.max(id);
        if let Some(press) = s.current.as_ref().filter(|p| p.id == id) {
            press.hold.release();
        }
        self.shared.change(&mut s);
        s.snapshot()
    }

    /// Noise-free, idempotent cancellation, called by visual lifecycle hooks.
    /// An optional ID also tombstones an in-flight press for a lost UI gesture.
    pub fn cancel(&self, id: Option<u32>) {
        let mut s = self.shared.lock();
        let floor_changed = if let Some(id) = id {
            let changed = id > s.last_press;
            s.last_press = s.last_press.max(id);
            changed
        } else {
            false
        };
        if let Some(p) = &s.current {
            if id.is_some_and(|id| id != p.id) {
                if floor_changed {
                    self.shared.change(&mut s);
                }
                return;
            }
            p.hold.cancel();
        }
        if s.pending.take().is_some() {
            // The worker never owned it, so there will be no completion cleanup.
            s.current = None;
        }
        let had_transcript = s.transcript.is_some();
        s.wipe_transcript();
        if s.enabled
            && (s.current.is_some()
                || had_transcript
                || matches!(
                    s.status,
                    Status::Opening | Status::Listening | Status::Processing
                ))
        {
            s.status = Status::Cancelled;
            self.shared.change(&mut s);
        } else if floor_changed {
            self.shared.change(&mut s);
        }
    }

    pub fn shutdown(&self) {
        let mut s = self.shared.lock();
        if s.shutdown {
            return;
        }
        s.shutdown = true;
        s.enabled = false;
        self.voice.set_stt(false);
        if let Some(p) = &s.current {
            p.hold.cancel();
        }
        s.pending = None;
        s.wipe_transcript();
        s.status = Status::Off;
        self.shared.change(&mut s);
    }
    pub fn worker_running(&self) -> bool {
        let s = self.shared.lock();
        s.spawned && !s.done
    }
    pub fn wait_for_exit(&self, timeout: Duration) -> bool {
        let (s, _) = self
            .shared
            .cv
            .wait_timeout_while(self.shared.lock(), timeout, |s| s.spawned && !s.done)
            .unwrap_or_else(|e| e.into_inner());
        !s.spawned || s.done
    }
}
impl Drop for Stt {
    fn drop(&mut self) {
        self.shutdown();
    }
}

fn report(shared: &Shared, epoch: u64, press: &Press, status: Status, observe: &Observe) {
    let snapshot = {
        let mut s = shared.lock();
        if !s.valid(epoch, press) {
            return;
        }
        s.status = status;
        shared.change(&mut s);
        s.snapshot()
    };
    observe(snapshot);
}

fn perform(
    shared: &Shared,
    voice: &Voice,
    epoch: u64,
    press: &Press,
    input: &Capture,
    recognizer: &mut dyn Recognizer,
    observe: &Observe,
) -> Result<UntrustedTranscript, Problem> {
    if !audio::can_capture(&press.hold, press.deadline) || !shared.lock().valid(epoch, press) {
        return Err(Problem::Cancelled);
    }
    let lease = voice
        .reserve_input(press.hold.cancel_handle())
        .map_err(|_| Problem::PlaybackBusy)?;
    lease
        .wait_quiet(press.deadline, || press.hold.held())
        .map_err(|e| {
            if e == VoiceError::Cancelled {
                Problem::Cancelled
            } else {
                Problem::PlaybackBusy
            }
        })?;
    if !audio::can_capture(&press.hold, press.deadline) {
        return Err(Problem::Cancelled);
    }
    let pcm = input(&press.hold, press.deadline, &|| {
        report(shared, epoch, press, Status::Listening, observe);
    })?;
    drop(lease); // Input adapter has closed the stream on every return.
    if press.hold.cancelled() {
        return Err(Problem::Cancelled);
    }
    report(shared, epoch, press, Status::Processing, observe);
    let samples = pcm.normalize(&press.hold)?;
    drop(pcm);
    Invocation {
        recognizer,
        audio: &samples,
    }
    .recognize_push_to_talk(press.hold.cancellation())
    .map_err(|e| {
        if e == VoiceError::Cancelled {
            Problem::Cancelled
        } else {
            Problem::RecognitionFailed
        }
    })
}

fn run(shared: &Shared, voice: &Voice, factory: &Open, input: &Capture, observe: &Observe) {
    let mut model = None;
    let mut attempted = None;
    let mut seen = 0;
    loop {
        let s = shared
            .cv
            .wait_while(shared.lock(), |s| s.version == seen && !s.shutdown)
            .unwrap_or_else(|e| e.into_inner());
        if s.shutdown {
            break;
        }
        let epoch = s.epoch;
        let enabled = s.enabled;
        let next = s.snapshot();
        seen = s.version;
        drop(s);
        observe(next);

        if attempted != Some(epoch) {
            attempted = Some(epoch);
            model = None;
            if enabled {
                let loaded = factory();
                let mut s = shared.lock();
                if s.epoch == epoch && s.enabled && !s.shutdown {
                    match loaded {
                        Ok(recognizer) => {
                            model = Some(recognizer);
                            s.loaded = true;
                            s.status = Status::Ready;
                        }
                        Err(problem) => s.status = problem.into(),
                    }
                    shared.change(&mut s);
                }
            }
            continue;
        }

        let press = {
            let mut s = shared.lock();
            if s.epoch == epoch && s.enabled && !s.shutdown {
                s.pending.take()
            } else {
                None
            }
        };
        let (Some(press), Some(model)) = (press, model.as_mut()) else {
            continue;
        };
        let value = perform(shared, voice, epoch, &press, input, &mut **model, observe);
        let mut s = shared.lock();
        let publish = s.valid(epoch, &press);
        if s.current.as_ref().is_some_and(|p| p.id == press.id) {
            s.current = None;
        }
        if publish {
            s.wipe_transcript();
            match value {
                Ok(transcript) => {
                    s.transcript = Some(transcript.as_str().to_owned());
                    s.transcript_press = Some(press.id);
                    s.status = Status::TranscriptReady;
                }
                Err(problem) => s.status = problem.into(),
            }
        }
        shared.change(&mut s);
    }
    drop(model);
    let mut s = shared.lock();
    s.current = None;
    s.done = true;
    shared.change(&mut s);
}

#[cfg(any(
    all(target_os = "windows", target_arch = "x86_64"),
    target_os = "macos"
))]
fn open_local(resources: Option<&std::path::Path>) -> Result<Box<dyn Recognizer>, Problem> {
    let root = resources
        .ok_or(Problem::ModelUnavailable)?
        .join("resources/stt");
    vosk::open(&root)
}

#[cfg(not(any(
    all(target_os = "windows", target_arch = "x86_64"),
    target_os = "macos"
)))]
fn open_local(_: Option<&std::path::Path>) -> Result<Box<dyn Recognizer>, Problem> {
    Err(Problem::Unavailable)
}

#[cfg(test)]
mod tests;
