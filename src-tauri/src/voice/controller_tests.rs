use super::*;
use crate::voice::presentation;
use seam_core::{Review, Session, Task, Times};
use std::sync::{
    atomic::{AtomicUsize, Ordering},
    mpsc::{self, Receiver, Sender},
};

const TEST_TIMEOUT: Duration = Duration::from_secs(3);

#[derive(Debug, PartialEq, Eq)]
enum Event {
    Open,
    Status(Status),
    Start(SpeechSummary),
    Stop,
    Drop,
}

fn recv(rx: &Receiver<Event>) -> Event {
    rx.recv_timeout(TEST_TIMEOUT).expect("worker event")
}

struct Fake {
    events: Sender<Event>,
    speaking: bool,
    fail: bool,
}
impl Backend for Fake {
    fn start(&mut self, summary: SpeechSummary) -> Result<(), VoiceError> {
        assert!(!self.speaking, "stop must precede replacement playback");
        self.events.send(Event::Start(summary)).unwrap();
        if self.fail {
            Err(VoiceError::BackendFailure)
        } else {
            self.speaking = true;
            Ok(())
        }
    }

    fn stop(&mut self) -> Result<(), VoiceError> {
        if self.speaking {
            self.speaking = false;
            let _ = self.events.send(Event::Stop);
        }
        Ok(())
    }

    fn active(&mut self) -> Result<bool, VoiceError> {
        Ok(self.speaking)
    }
}
impl Drop for Fake {
    fn drop(&mut self) {
        assert!(!self.speaking);
        let _ = self.events.send(Event::Drop);
    }
}
fn fixture(fail: bool) -> (Voice, Sender<Event>, Receiver<Event>) {
    let (tx, rx) = mpsc::channel();
    let to_worker = tx.clone();
    let voice = Voice::new(move || {
        to_worker.send(Event::Open).unwrap();
        Ok(Box::new(Fake {
            events: to_worker.clone(),
            speaking: false,
            fail,
        }))
    });
    (voice, tx, rx)
}

fn id(n: u64) -> NonZeroU64 {
    NonZeroU64::new(n).unwrap()
}
fn put(voice: &Voice, n: u64, summary: SpeechSummary) -> Result<SpeechId, VoiceError> {
    voice.enqueue(PresentedSpeech {
        review_id: id(n),
        summary,
    })
}
fn new(voice: &Voice, n: u64) {
    voice.new_review(id(n), Instant::now() + Duration::from_secs(10));
}
fn expect_ready(rx: &Receiver<Event>) {
    assert_eq!(recv(rx), Event::Status(Status::Starting));
    assert_eq!(recv(rx), Event::Open);
    assert_eq!(recv(rx), Event::Status(Status::Ready));
}
fn enable(voice: &Voice, tx: &Sender<Event>, rx: &Receiver<Event>) {
    let tx = tx.clone();
    voice.set_enabled(
        true,
        Box::new(move |s| tx.send(Event::Status(s.status)).unwrap()),
    );
    expect_ready(rx);
}
fn finish(voice: &Voice) {
    voice.shutdown();
    assert!(voice.wait_for_exit(TEST_TIMEOUT));
}

#[test]
fn opt_in_only_tts_and_no_existing_result_replay() {
    let (voice, tx, rx) = fixture(false);
    assert_eq!(voice.snapshot().status, Status::Off);
    assert!(!voice.worker_running());
    new(&voice, 1);
    assert_eq!(
        put(&voice, 1, SpeechSummary::ReplyDraft),
        Err(VoiceError::Disabled)
    );
    assert!(rx.try_recv().is_err());
    enable(&voice, &tx, &rx);
    let settings = voice.shared.lock().config;
    assert!(settings.tts_active() && !settings.stt_active());
    assert_eq!(
        put(&voice, 1, SpeechSummary::ReplyDraft),
        Err(VoiceError::Cancelled)
    );
    finish(&voice);
    assert_eq!(recv(&rx), Event::Drop);
    assert!(!voice.worker_running());
}

#[test]
fn actual_session_ack_gates_dispatch_and_preserves_timing() {
    let (voice, tx, rx) = fixture(false);
    enable(&voice, &tx, &rx);
    let session = Mutex::new(Session::default());
    let start = Instant::now();
    let job = session.lock().unwrap().begin(start);
    voice.new_review(id(job.id), job.deadline());
    assert!(presentation::acknowledge(&session, &voice, job.id, || start).is_none());
    assert!(session.lock().unwrap().finish(
        job.id,
        start,
        Review {
            task: Task::Terminal {
                command: "SENSITIVE TEST COMMAND".into(),
                explanation: "SENSITIVE TEST EXPLANATION".into(),
            },
            evidence: "SENSITIVE TEST EVIDENCE".into(),
            score: 100,
        },
        Times {
            capture: 2,
            ocr: 3,
            routing: 4,
            action: 1,
            ..Times::default()
        }
    ));
    // Acceptance (the source of the review event) is not presentation.
    assert!(rx.try_recv().is_err());
    assert!(presentation::acknowledge(&session, &voice, job.id + 1, || start).is_none());
    let first = presentation::acknowledge(&session, &voice, job.id, || {
        start + Duration::from_millis(21)
    })
    .unwrap();
    assert_eq!(first.total, 21);
    assert_eq!(first.render, 11);
    assert_eq!(recv(&rx), Event::Start(SpeechSummary::TerminalSuggestion));
    let repeat = presentation::acknowledge(&session, &voice, job.id, || {
        start + Duration::from_millis(91)
    })
    .unwrap();
    assert_eq!((repeat.total, repeat.render), (21, 11));
    voice.cancel(SpeechId(id(job.id)));
    session.lock().unwrap().clear();
    voice.cancel(SpeechId(id(job.id)));
    assert!(presentation::acknowledge(&session, &voice, job.id, Instant::now).is_none());
    assert_eq!(recv(&rx), Event::Stop);
    finish(&voice);
    assert_eq!(recv(&rx), Event::Drop);
}

#[test]
fn pending_dismiss_and_replacement_drop_stale_work_before_start() {
    let (voice, tx, rx) = fixture(false);
    let (resume, block) = mpsc::channel();
    let ready = tx.clone();
    voice.set_enabled(
        true,
        Box::new(move |s| {
            ready.send(Event::Status(s.status)).unwrap();
            if s.status == Status::Ready {
                block.recv_timeout(TEST_TIMEOUT).unwrap();
            }
        }),
    );
    expect_ready(&rx);
    // Worker is held at status publication, not at a sleep/timing assumption.
    new(&voice, 1);
    let first = put(&voice, 1, SpeechSummary::ReplyDraft).unwrap();
    voice.cancel(first);
    assert!(voice.shared.lock().pending.is_none());
    new(&voice, 2);
    put(&voice, 2, SpeechSummary::TablePreview).unwrap();
    new(&voice, 3);
    assert_eq!(
        put(&voice, 2, SpeechSummary::ReplyDraft),
        Err(VoiceError::Cancelled)
    );
    put(&voice, 3, SpeechSummary::NoClearMatch).unwrap();
    assert_eq!(
        put(&voice, 3, SpeechSummary::TablePreview),
        Err(VoiceError::Cancelled)
    );
    resume.send(()).unwrap();
    assert_eq!(recv(&rx), Event::Start(SpeechSummary::NoClearMatch));
    new(&voice, 4);
    put(&voice, 4, SpeechSummary::TablePreview).unwrap();
    assert_eq!(recv(&rx), Event::Stop);
    assert_eq!(recv(&rx), Event::Start(SpeechSummary::TablePreview));
    finish(&voice);
    assert_eq!(recv(&rx), Event::Stop);
    assert_eq!(recv(&rx), Event::Drop);
}

#[test]
fn disabled_and_expired_requests_never_enter_pending_state() {
    let (voice, tx, rx) = fixture(false);
    enable(&voice, &tx, &rx);
    voice.new_review(id(1), Instant::now() - Duration::from_millis(1));
    assert_eq!(
        put(&voice, 1, SpeechSummary::ReplyDraft),
        Err(VoiceError::Cancelled)
    );
    new(&voice, 2);
    put(&voice, 2, SpeechSummary::ReplyDraft).unwrap();
    assert_eq!(recv(&rx), Event::Start(SpeechSummary::ReplyDraft));
    let state = voice.set_enabled(
        false,
        Box::new(|_| unreachable!("observer is installed once")),
    );
    assert_eq!(state.status, Status::Off);
    assert_eq!(
        put(&voice, 2, SpeechSummary::ReplyDraft),
        Err(VoiceError::Disabled)
    );
    assert_eq!(recv(&rx), Event::Status(Status::Off));
    assert_eq!(recv(&rx), Event::Stop);
    assert_eq!(recv(&rx), Event::Drop);
    finish(&voice);
}

#[test]
fn init_failure_does_not_retry_on_acknowledgements() {
    let opens = Arc::new(AtomicUsize::new(0));
    let seen = Arc::clone(&opens);
    let voice = Voice::new(move || {
        seen.fetch_add(1, Ordering::Relaxed);
        Err(VoiceError::BackendUnavailable)
    });
    let (tx, rx) = mpsc::channel();
    voice.set_enabled(
        true,
        Box::new(move |s| tx.send(Event::Status(s.status)).unwrap()),
    );
    assert_eq!(recv(&rx), Event::Status(Status::Starting));
    assert_eq!(recv(&rx), Event::Status(Status::Unavailable));
    for i in 1..5 {
        new(&voice, i);
        assert_eq!(
            put(&voice, i, SpeechSummary::ReplyDraft),
            Err(VoiceError::BackendUnavailable)
        );
    }
    finish(&voice);
    assert_eq!(opens.load(Ordering::Relaxed), 1);
}

#[test]
fn backend_failure_disposes_handle_and_visual_ack_still_succeeds() {
    let (voice, tx, rx) = fixture(true);
    enable(&voice, &tx, &rx);
    new(&voice, 1);
    put(&voice, 1, SpeechSummary::ReplyDraft).unwrap();
    assert_eq!(recv(&rx), Event::Start(SpeechSummary::ReplyDraft));
    assert_eq!(recv(&rx), Event::Drop);
    assert_eq!(recv(&rx), Event::Status(Status::Unavailable));
    let session = Mutex::new(Session::default());
    let start = Instant::now();
    let job = session.lock().unwrap().begin(start);
    voice.new_review(id(job.id), job.deadline());
    assert!(session.lock().unwrap().finish(
        job.id,
        start,
        Review {
            task: Task::Reply {
                draft: "Undisclosed".into()
            },
            evidence: "Undisclosed".into(),
            score: 100,
        },
        Times::default()
    ));
    assert_eq!(
        presentation::acknowledge(&session, &voice, job.id, || start)
            .unwrap()
            .total,
        0
    );
    finish(&voice);
}

#[test]
fn off_during_blocked_initialization_discards_the_late_handle() {
    let (entered, inside) = mpsc::channel();
    let (resume, block) = mpsc::channel();
    let block = Mutex::new(block);
    let (tx, rx) = mpsc::channel();
    let device = tx.clone();
    let voice = Voice::new(move || {
        entered.send(()).unwrap();
        block.lock().unwrap().recv_timeout(TEST_TIMEOUT).unwrap();
        Ok(Box::new(Fake {
            events: device.clone(),
            speaking: false,
            fail: false,
        }))
    });
    voice.set_enabled(
        true,
        Box::new(move |s| tx.send(Event::Status(s.status)).unwrap()),
    );
    inside.recv_timeout(TEST_TIMEOUT).unwrap();
    new(&voice, 1);
    assert_eq!(
        put(&voice, 1, SpeechSummary::ReplyDraft),
        Err(VoiceError::BackendUnavailable)
    );
    assert_eq!(
        voice.set_enabled(false, Box::new(|_| {})).status,
        Status::Off
    );
    resume.send(()).unwrap();
    assert_eq!(recv(&rx), Event::Status(Status::Starting));
    assert_eq!(recv(&rx), Event::Drop);
    assert_eq!(voice.snapshot().status, Status::Off);
    finish(&voice);
}

#[cfg(not(any(target_os = "windows", target_os = "macos")))]
#[test]
fn linux_backend_reports_unavailable_without_audio() {
    assert!(matches!(
        crate::voice::native::open(),
        Err(VoiceError::BackendUnavailable)
    ));
}

#[test]
fn invalidation_during_an_already_admitted_start_purges_before_new_playback() {
    struct PausedStart(Fake, Option<Receiver<()>>);
    impl Backend for PausedStart {
        fn start(&mut self, summary: SpeechSummary) -> Result<(), VoiceError> {
            self.0.start(summary)?;
            if let Some(release) = self.1.take() {
                release.recv_timeout(TEST_TIMEOUT).unwrap();
            }
            Ok(())
        }
        fn stop(&mut self) -> Result<(), VoiceError> {
            self.0.stop()
        }
        fn active(&mut self) -> Result<bool, VoiceError> {
            self.0.active()
        }
    }
    let (events, rx) = mpsc::channel();
    let (release, blocked) = mpsc::channel();
    let blocked = Mutex::new(Some(blocked));
    let worker_events = events.clone();
    let voice = Voice::new(move || {
        worker_events.send(Event::Open).unwrap();
        Ok(Box::new(PausedStart(
            Fake {
                events: worker_events.clone(),
                speaking: false,
                fail: false,
            },
            blocked.lock().unwrap().take(),
        )))
    });
    enable(&voice, &events, &rx);
    new(&voice, 1);
    let first = put(&voice, 1, SpeechSummary::ReplyDraft).unwrap();
    assert_eq!(recv(&rx), Event::Start(SpeechSummary::ReplyDraft));
    // The native-start stand-in has not returned. These calls must be able to
    // cancel and stage a newer result without waiting for that backend call.
    voice.cancel(first);
    new(&voice, 2);
    put(&voice, 2, SpeechSummary::TablePreview).unwrap();
    release.send(()).unwrap();
    assert_eq!(recv(&rx), Event::Stop);
    assert_eq!(recv(&rx), Event::Start(SpeechSummary::TablePreview));
    finish(&voice);
    assert_eq!(recv(&rx), Event::Stop);
    assert_eq!(recv(&rx), Event::Drop);
}

#[test]
fn concurrent_acks_produce_one_start() {
    let (voice, tx, rx) = fixture(false);
    enable(&voice, &tx, &rx);
    let start = Instant::now();
    let session = Mutex::new(Session::default());
    let job = session.lock().unwrap().begin(start);
    voice.new_review(id(job.id), job.deadline());
    assert!(session.lock().unwrap().finish(
        job.id,
        start,
        Review {
            task: Task::Unknown {
                reason: "private test input".into()
            },
            evidence: String::new(),
            score: 0,
        },
        Times::default()
    ));
    let barrier = std::sync::Barrier::new(2);
    thread::scope(|scope| {
        for i in 1..=2 {
            let barrier = &barrier;
            let session = &session;
            let voice = &voice;
            let id = job.id;
            scope.spawn(move || {
                barrier.wait();
                let timing = presentation::acknowledge(session, voice, id, || {
                    start + Duration::from_millis(i)
                })
                .unwrap();
                assert!((1..=2).contains(&timing.total));
            });
        }
    });
    assert_eq!(recv(&rx), Event::Start(SpeechSummary::NoClearMatch));
    finish(&voice);
    assert_eq!(recv(&rx), Event::Stop);
    assert_eq!(recv(&rx), Event::Drop);
}

#[test]
fn native_idle_report_cannot_disarm_cancellation() {
    struct DelayedDevice(Fake, Sender<()>);
    impl Backend for DelayedDevice {
        fn start(&mut self, summary: SpeechSummary) -> Result<(), VoiceError> {
            self.0.start(summary)
        }
        fn stop(&mut self) -> Result<(), VoiceError> {
            self.0.stop()
        }
        fn active(&mut self) -> Result<bool, VoiceError> {
            let _ = self.1.send(());
            Ok(false) // May still have a submitted native utterance.
        }
    }
    let (events, rx) = mpsc::channel();
    let (idle, seen_idle) = mpsc::channel();
    let worker_events = events.clone();
    let voice = Voice::new(move || {
        worker_events.send(Event::Open).unwrap();
        Ok(Box::new(DelayedDevice(
            Fake {
                events: worker_events.clone(),
                speaking: false,
                fail: false,
            },
            idle.clone(),
        )))
    });
    enable(&voice, &events, &rx);
    new(&voice, 1);
    let id = put(&voice, 1, SpeechSummary::ReplyDraft).unwrap();
    assert_eq!(recv(&rx), Event::Start(SpeechSummary::ReplyDraft));
    seen_idle.recv_timeout(TEST_TIMEOUT).unwrap();
    voice.cancel(id);
    // The old device must get stop before shutdown, not just on drop.
    assert_eq!(recv(&rx), Event::Stop);
    finish(&voice);
    assert_eq!(recv(&rx), Event::Drop);
}
