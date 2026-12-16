//! One lazily started worker. The mailbox never holds a lock across an OS call.
use super::{
    config::VoiceConfig,
    contracts::{
        Cancellation, OfflineSpeechOutput, PresentedSpeech, SpeechId, SpeechSummary, VoiceError,
    },
};
use serde::Serialize;
use std::{
    num::NonZeroU64,
    sync::{Arc, Condvar, Mutex, MutexGuard, Weak},
    thread,
    time::{Duration, Instant},
};

const TICK: Duration = Duration::from_millis(20);
const IDLE_TICK: Duration = Duration::from_millis(150);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    #[default]
    Off,
    Starting,
    Ready,
    Unavailable,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Snapshot {
    pub version: u64,
    pub status: Status,
}

pub trait Backend {
    /// Start asynchronously. Do not wait for speech completion.
    fn start(&mut self, summary: SpeechSummary) -> Result<(), VoiceError>;
    /// Stop and purge. A failed stop must not permit the next utterance.
    fn stop(&mut self) -> Result<(), VoiceError>;
    /// Poll for completion; may service the platform worker's run loop briefly.
    fn active(&mut self) -> Result<bool, VoiceError>;
}
type OpenBackend = dyn Fn() -> Result<Box<dyn Backend>, VoiceError> + Send + Sync;
type StatusObserver = Box<dyn Fn(Snapshot) + Send>;

#[derive(Clone, Copy)]
struct ReviewSlot {
    id: NonZeroU64,
    deadline: Instant,
    consumed: bool,
}

#[derive(Default)]
struct Mailbox {
    config: VoiceConfig,
    snapshot: Snapshot,
    epoch: u64,
    wake: u64,
    review: Option<ReviewSlot>,
    pending: Option<PresentedSpeech>,
    spawned: bool,
    shutdown: bool,
    done: bool,
    input_reserved: bool,
    input_cancel: Option<Weak<Cancellation>>,
    speaker_dirty: bool,
    speaker_fault: bool,
}
impl Mailbox {
    fn status(&mut self, status: Status) {
        if self.snapshot.status != status {
            self.snapshot = Snapshot {
                status,
                version: self.snapshot.version.wrapping_add(1),
            };
        }
    }
    fn invalidate(&mut self, enabled: bool) {
        self.config.tts_enabled = enabled;
        self.config.enabled = enabled || self.config.stt_enabled;
        self.epoch = self.epoch.wrapping_add(1);
        self.pending = None;
        if let Some(review) = &mut self.review {
            review.consumed = true; // Never replay a result from before opt-in.
        }
    }
    fn current(&self, id: NonZeroU64) -> bool {
        self.review
            .is_some_and(|r| r.id == id && Instant::now() < r.deadline)
    }
    fn live(&self, epoch: u64, id: NonZeroU64) -> bool {
        !self.shutdown
            && self.epoch == epoch
            && self.config.tts_active()
            && self.snapshot.status == Status::Ready
            && !self.input_reserved
            && self.current(id)
    }
}

#[derive(Default)]
struct Shared {
    state: Mutex<Mailbox>,
    signal: Condvar,
}
impl Shared {
    fn lock(&self) -> MutexGuard<'_, Mailbox> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }
    fn notify(&self, m: &mut Mailbox) {
        m.wake = m.wake.wrapping_add(1);
        self.signal.notify_all();
    }
}

pub struct Voice {
    shared: Arc<Shared>,
    open: Arc<OpenBackend>,
}
impl Voice {
    pub fn new(
        open: impl Fn() -> Result<Box<dyn Backend>, VoiceError> + Send + Sync + 'static,
    ) -> Self {
        Self {
            shared: Arc::new(Shared::default()),
            open: Arc::new(open),
        }
    }
    pub fn snapshot(&self) -> Snapshot {
        self.shared.lock().snapshot
    }
    pub fn set_enabled(&self, enabled: bool, observer: StatusObserver) -> Snapshot {
        let spawn = {
            let mut m = self.shared.lock();
            if m.shutdown || enabled == m.config.tts_active() {
                return m.snapshot;
            }
            m.invalidate(enabled);
            m.status(if enabled {
                Status::Starting
            } else {
                Status::Off
            });
            self.shared.notify(&mut m);
            let spawn = enabled && !m.spawned;
            m.spawned |= spawn;
            spawn
        };
        if spawn {
            let shared = Arc::clone(&self.shared);
            let open = Arc::clone(&self.open);
            if thread::Builder::new()
                .name("seam-tts".into())
                .spawn(move || worker(&shared, &*open, &*observer))
                .is_err()
            {
                let mut m = self.shared.lock();
                m.spawned = false;
                m.pending = None;
                if m.config.tts_active() && !m.shutdown {
                    m.status(Status::Unavailable);
                }
                self.shared.notify(&mut m);
            }
        }
        self.snapshot()
    }
    /// Call while serializing existing session begin/dismiss transitions.
    /// No device work. The worker never takes the session mutex.
    pub fn new_review(&self, id: NonZeroU64, deadline: Instant) {
        let mut m = self.shared.lock();
        m.review = Some(ReviewSlot {
            id,
            deadline,
            consumed: false,
        });
        m.pending = None;
        self.shared.notify(&mut m);
    }
    pub fn set_stt(&self, enabled: bool) -> bool {
        let mut m = self.shared.lock();
        if m.shutdown {
            return false;
        }
        m.config.stt_enabled = enabled;
        if !enabled {
            if let Some(cancel) = m.input_cancel.as_ref().and_then(Weak::upgrade) {
                cancel.cancel();
            }
        }
        m.config.enabled = enabled || m.config.tts_enabled;
        self.shared.notify(&mut m);
        m.config.stt_active()
    }

    pub fn stt_active(&self) -> bool {
        self.shared.lock().config.stt_active()
    }

    /// Suppress this review's feedback and reserve the audio boundary before
    /// device creation. Keep the lease until the input stream is dropped.
    pub(super) fn reserve_input(
        &self,
        cancel: &Arc<Cancellation>,
    ) -> Result<InputLease, VoiceError> {
        let mut m = self.shared.lock();
        if m.shutdown || !m.config.stt_active() {
            return Err(VoiceError::Disabled);
        }
        if m.input_reserved || m.speaker_fault {
            return Err(VoiceError::BackendUnavailable);
        }
        m.input_reserved = true;
        m.input_cancel = Some(Arc::downgrade(cancel));
        m.pending = None;
        if let Some(review) = &mut m.review {
            review.consumed = true;
        }
        self.shared.notify(&mut m);
        Ok(InputLease(Arc::clone(&self.shared)))
    }

    pub fn shutdown(&self) {
        let mut m = self.shared.lock();
        if !m.shutdown {
            m.shutdown = true;
            m.review = None;
            m.config.stt_enabled = false;
            if let Some(cancel) = m.input_cancel.as_ref().and_then(Weak::upgrade) {
                cancel.cancel();
            }
            m.invalidate(false);
            m.status(Status::Off);
            self.shared.notify(&mut m);
        }
    }
    pub fn worker_running(&self) -> bool {
        let m = self.shared.lock();
        m.spawned && !m.done
    }
    /// Only a background exit coordinator may wait; review/UI never waits.
    pub fn wait_for_exit(&self, timeout: Duration) -> bool {
        let m = self
            .shared
            .signal
            .wait_timeout_while(self.shared.lock(), timeout, |m| m.spawned && !m.done)
            .unwrap_or_else(|e| e.into_inner())
            .0;
        !m.spawned || m.done
    }
}
impl Drop for Voice {
    fn drop(&mut self) {
        self.shutdown();
    }
}
impl OfflineSpeechOutput for Voice {
    fn enqueue(&self, presented: PresentedSpeech) -> Result<SpeechId, VoiceError> {
        let mut m = self.shared.lock();
        if !m.config.tts_active() || m.shutdown {
            return Err(VoiceError::Disabled);
        }
        let review = m
            .review
            .as_mut()
            .filter(|r| r.id == presented.review_id && !r.consumed && Instant::now() < r.deadline)
            .ok_or(VoiceError::Cancelled)?;
        review.consumed = true;
        if m.input_reserved {
            return Err(VoiceError::Cancelled);
        }
        if m.snapshot.status != Status::Ready {
            return Err(VoiceError::BackendUnavailable);
        }
        m.pending = Some(presented); // Capacity one. No allocation or wait for capacity.
        self.shared.notify(&mut m);
        Ok(SpeechId(presented.review_id))
    }
    fn cancel(&self, id: SpeechId) {
        let mut m = self.shared.lock();
        if m.review.is_some_and(|r| r.id == id.0) {
            m.review = None;
            m.pending = None;
            self.shared.notify(&mut m);
        }
    }
}

pub(super) struct InputLease(Arc<Shared>);

impl InputLease {
    pub(super) fn wait_quiet(
        &self,
        deadline: Instant,
        held: impl Fn() -> bool,
    ) -> Result<(), VoiceError> {
        let mut m = self.0.lock();
        loop {
            if m.shutdown || !m.config.stt_active() || !held() || Instant::now() >= deadline {
                return Err(VoiceError::Cancelled);
            }
            if m.speaker_fault {
                return Err(VoiceError::BackendFailure);
            }
            if !m.speaker_dirty {
                return Ok(());
            }
            m = self
                .0
                .signal
                .wait_timeout(m, Duration::from_millis(10))
                .unwrap_or_else(|e| e.into_inner())
                .0;
        }
    }
}

impl Drop for InputLease {
    fn drop(&mut self) {
        let mut m = self.0.lock();
        m.input_reserved = false;
        m.input_cancel = None;
        self.0.notify(&mut m);
    }
}

fn drain(shared: &Shared, backend: &mut dyn Backend) -> Result<(), VoiceError> {
    let result = (|| {
        backend.stop()?;
        let end = Instant::now() + Duration::from_millis(250);
        while backend.active()? {
            if Instant::now() >= end {
                return Err(VoiceError::BackendFailure);
            }
            thread::sleep(Duration::from_millis(5));
        }
        Ok(())
    })();
    let mut m = shared.lock();
    if result.is_ok() {
        m.speaker_dirty = false;
    } else {
        m.speaker_fault = true;
    }
    shared.notify(&mut m);
    result
}

fn unavailable(shared: &Shared, epoch: u64) {
    let mut m = shared.lock();
    if m.epoch == epoch && m.config.tts_active() && !m.shutdown {
        m.pending = None;
        m.status(Status::Unavailable);
        shared.notify(&mut m);
    }
}

fn worker(shared: &Shared, open: &OpenBackend, observe: &dyn Fn(Snapshot)) {
    let mut backend: Option<Box<dyn Backend>> = None;
    let mut attempted = None;
    let mut active: Option<NonZeroU64> = None;
    let mut seen = Snapshot::default();
    let mut wake = 0;
    let mut tick = TICK;
    loop {
        let m = shared.lock();
        let m = if active.is_some() {
            shared
                .signal
                .wait_timeout_while(m, tick, |m| m.wake == wake && !m.shutdown)
                .unwrap_or_else(|e| e.into_inner())
                .0
        } else {
            shared
                .signal
                .wait_while(m, |m| m.wake == wake && !m.shutdown)
                .unwrap_or_else(|e| e.into_inner())
        };
        wake = m.wake;
        if m.shutdown {
            break;
        }
        let epoch = m.epoch;
        let enabled = m.config.tts_active();
        let stale = active.is_some_and(|id| !m.live(epoch, id));
        let snapshot = m.snapshot;
        drop(m);
        if snapshot != seen {
            seen = snapshot;
            observe(snapshot);
        }
        if attempted != Some(epoch) {
            let stop_failed = backend
                .take()
                .is_some_and(|mut old| drain(shared, &mut *old).is_err());
            active = None;
            attempted = Some(epoch);
            if stop_failed {
                unavailable(shared, epoch);
                continue;
            }
            if enabled {
                let opened = open();
                let mut m = shared.lock();
                if m.epoch == epoch && !m.shutdown {
                    if let Ok(device) = opened {
                        backend = Some(device);
                        m.status(Status::Ready);
                    } else {
                        m.status(Status::Unavailable);
                        m.pending = None;
                    }
                    shared.notify(&mut m);
                }
            }
            continue;
        }
        let Some(device) = backend.as_mut() else {
            continue;
        };
        if stale {
            active = None;
            if drain(shared, &mut **device).is_err() {
                backend = None; // Drop the native handle before handling later work.
                unavailable(shared, epoch);
                continue;
            }
        }

        let pending = {
            let mut m = shared.lock();
            // Transfer at most one entry. It is checked again after platform stop.
            if m.epoch == epoch {
                m.pending.take().filter(|p| m.live(epoch, p.review_id))
            } else {
                None
            }
        };
        if let Some(p) = pending {
            if active.take().is_some() && drain(shared, &mut **device).is_err() {
                backend = None;
                unavailable(shared, epoch);
                continue;
            }
            // Start admission, after any previous utterance has been stopped.
            // The lock is not held while calling the platform.
            {
                let mut m = shared.lock();
                if !m.live(epoch, p.review_id) {
                    continue;
                }
                // Claim the speaker atomically with start admission. The
                // microphone cannot open until this claim is drained.
                m.speaker_dirty = true;
            }
            // If a native call was already admitted when invalidated, stop as
            // soon as the async native start returns, before taking later work.
            let result = device.start(p.summary);
            if result.is_err() || !shared.lock().live(epoch, p.review_id) {
                if drain(shared, &mut **device).is_err() || result.is_err() {
                    backend = None;
                    unavailable(shared, epoch);
                }
                active = None;
            } else {
                active = Some(p.review_id);
                tick = TICK;
            }
        } else if active.is_some() {
            match device.active() {
                Ok(true) => tick = TICK,
                // A native API may report idle before a queued start reaches
                // the device. Keep stop authority until explicit invalidation
                // or replacement, but poll less often when it reports idle.
                Ok(false) => tick = IDLE_TICK,
                Err(_) => {
                    let _ = drain(shared, &mut **device);
                    backend = None;
                    active = None;
                    unavailable(shared, epoch);
                }
            }
        }
    }
    if let Some(mut device) = backend {
        let _ = drain(shared, &mut *device);
        drop(device);
    }
    let mut m = shared.lock();
    m.done = true;
    shared.notify(&mut m);
}

#[cfg(test)]
#[path = "controller_tests.rs"]
mod tests;
