use super::*;
use std::sync::{
    atomic::{AtomicUsize, Ordering},
    mpsc::{self, Receiver, Sender},
};

const LIMIT: Duration = Duration::from_secs(3);

struct FakeModel(&'static str);
impl Recognizer for FakeModel {
    fn recognize(&mut self, audio: &[i16], cancel: &Cancellation) -> Result<String, VoiceError> {
        assert_eq!(audio.len(), 800);
        if cancel.is_cancelled() {
            return Err(VoiceError::Cancelled);
        }
        Ok(self.0.into())
    }
}
fn no_tts() -> Result<Box<dyn super::super::controller::Backend>, VoiceError> {
    Err(VoiceError::BackendUnavailable)
}

fn observe(tx: Sender<Snapshot>) -> Box<Observe> {
    Box::new(move |s| {
        let _ = tx.send(s);
    })
}
fn until(rx: &Receiver<Snapshot>, wanted: Status) -> Snapshot {
    let deadline = Instant::now() + LIMIT;
    loop {
        let x = rx
            .recv_timeout(deadline.saturating_duration_since(Instant::now()))
            .unwrap();
        if x.status == wanted {
            return x;
        }
    }
}

fn synthetic() -> Pcm {
    let mut pcm = Pcm::new(16_000, 1).unwrap();
    pcm.push(&[0.1; 1600], |n| n).unwrap();
    pcm
}

#[test]
fn opt_in_never_opens_mic_and_release_publishes_only_untrusted_text() {
    let voice = Arc::new(Voice::new(no_tts));
    let stt = Stt::new(Arc::clone(&voice));
    assert_eq!(stt.snapshot().status, Status::Off);
    assert_eq!(stt.press(1).status, Status::Off);
    let (tx, rx) = mpsc::channel();
    let (open, opened) = mpsc::channel();
    let (resume, unblock) = mpsc::channel();
    stt.configure(
        true,
        Box::new(|| Ok(Box::new(FakeModel("approve execute confirm save send")))),
        Box::new(move |h, d, listening| {
            assert!(audio::can_capture(h, d));
            open.send(()).unwrap();
            listening();
            unblock.recv_timeout(LIMIT).unwrap();
            assert!(!h.held() && !h.cancelled());
            Ok(synthetic())
        }),
        observe(tx),
    );
    until(&rx, Status::Ready);
    assert!(voice.stt_active());
    assert_eq!(
        voice.snapshot().status,
        super::super::controller::Status::Off
    );
    assert!(opened.try_recv().is_err());
    assert_eq!(stt.press(2).status, Status::Opening);
    opened.recv_timeout(LIMIT).unwrap();
    until(&rx, Status::Listening);
    stt.release(2);
    resume.send(()).unwrap();
    until(&rx, Status::Processing);
    let result = until(&rx, Status::TranscriptReady);
    assert_eq!(result.transcript_press, Some(2));
    assert_eq!(
        result.transcript.as_deref(),
        Some("approve execute confirm save send")
    );
    stt.cancel(None);
    assert!(stt.snapshot().transcript.is_none());
    stt.shutdown();
    assert!(stt.wait_for_exit(LIMIT));
}

#[test]
fn out_of_order_release_or_cancellation_does_not_open_or_publish_stale_input() {
    let stt = Stt::new(Arc::new(Voice::new(no_tts)));
    let (tx, rx) = mpsc::channel();
    let (open, opened) = mpsc::channel();
    let (resume, unblock) = mpsc::channel();
    stt.configure(
        true,
        Box::new(|| Ok(Box::new(FakeModel("never display")))),
        Box::new(move |h, _, listening| {
            open.send(()).unwrap();
            listening();
            unblock.recv_timeout(LIMIT).unwrap();
            assert!(h.cancelled());
            Ok(synthetic()) // Even a misbehaving fake's output must not publish.
        }),
        observe(tx),
    );
    until(&rx, Status::Ready);
    stt.release(1);
    assert_eq!(stt.press(1).status, Status::Ready);
    stt.cancel(Some(2));
    assert_eq!(stt.press(2).status, Status::Ready);
    assert!(opened.try_recv().is_err());
    stt.press(3);
    opened.recv_timeout(LIMIT).unwrap();
    stt.cancel(Some(3));
    resume.send(()).unwrap();
    assert!(stt.snapshot().transcript.is_none());
    assert_eq!(stt.snapshot().status, Status::Cancelled);
    stt.shutdown();
    assert!(stt.wait_for_exit(LIMIT));
    assert!(!rx.try_iter().any(|s| s.status == Status::TranscriptReady));
}

#[test]
fn microphone_failure_is_controlled_and_missing_model_never_opens_input() {
    let stt = Stt::new(Arc::new(Voice::new(no_tts)));
    let (tx, rx) = mpsc::channel();
    let attempts = Arc::new(AtomicUsize::new(0));
    let times = Arc::clone(&attempts);
    stt.configure(
        true,
        Box::new(move || {
            if times.fetch_add(1, Ordering::SeqCst) == 0 {
                Err(Problem::ModelUnavailable)
            } else {
                Ok(Box::new(FakeModel("")))
            }
        }),
        Box::new(|_, _, _| Err(Problem::MicrophoneUnavailable)),
        observe(tx),
    );
    until(&rx, Status::ModelUnavailable);
    assert_eq!(stt.press(1).status, Status::ModelUnavailable);
    assert_eq!(attempts.load(Ordering::SeqCst), 1);
    stt.set_enabled(false, None, |_| {});
    stt.set_enabled(true, None, |_| {});
    until(&rx, Status::Ready);
    stt.press(2);
    until(&rx, Status::MicrophoneUnavailable);
    stt.shutdown();
    assert!(stt.wait_for_exit(LIMIT));
}

#[test]
fn turning_stt_off_cancels_an_active_lease_and_preserves_tts_opt_in() {
    use super::super::{
        contracts::{OfflineSpeechOutput, PresentedSpeech, SpeechSummary},
        controller::{Backend, Status as TtsState},
    };
    use std::num::NonZeroU64;
    struct FakeVoice(Sender<&'static str>, bool);
    impl Backend for FakeVoice {
        fn start(&mut self, _: SpeechSummary) -> Result<(), VoiceError> {
            self.1 = true;
            self.0.send("playing").unwrap();
            Ok(())
        }
        fn stop(&mut self) -> Result<(), VoiceError> {
            if self.1 {
                self.0.send("stopped").unwrap();
            }
            self.1 = false;
            Ok(())
        }
        fn active(&mut self) -> Result<bool, VoiceError> {
            Ok(self.1)
        }
    }

    let (speaker, voice_events) = mpsc::channel();
    let voice_events = Arc::new(Mutex::new(voice_events));
    let input_events = Arc::clone(&voice_events);
    let voice = Arc::new(Voice::new(move || {
        Ok(Box::new(FakeVoice(speaker.clone(), false)))
    }));
    let (tx, rx) = mpsc::channel();
    voice.set_enabled(
        true,
        Box::new(move |s| {
            let _ = tx.send(s.status);
        }),
    );
    while rx.recv_timeout(LIMIT).unwrap() != TtsState::Ready {}
    let first = NonZeroU64::new(1).unwrap();
    voice.new_review(first, Instant::now() + LIMIT);
    let feedback = |review_id| PresentedSpeech {
        review_id,
        summary: SpeechSummary::ReplyDraft,
    };
    voice.enqueue(feedback(first)).unwrap();
    assert_eq!(
        voice_events.lock().unwrap().recv_timeout(LIMIT).unwrap(),
        "playing"
    );
    let stt = Stt::new(Arc::clone(&voice));
    let (tx, rx) = mpsc::channel();
    let (resume, unblock) = mpsc::channel();
    stt.configure(
        true,
        Box::new(|| Ok(Box::new(FakeModel("no output")))),
        Box::new(move |hold, _, listening| {
            // Admission to capture occurs only after the worker actually
            // stopped/drained the old utterance, not just after signaling it.
            assert_eq!(
                input_events.lock().unwrap().recv_timeout(LIMIT).unwrap(),
                "stopped"
            );
            listening();
            unblock.recv_timeout(LIMIT).unwrap();
            assert!(hold.cancelled());
            Err(Problem::Cancelled)
        }),
        observe(tx),
    );
    until(&rx, Status::Ready);
    stt.press(1);
    until(&rx, Status::Listening);
    let second = NonZeroU64::new(2).unwrap();
    voice.new_review(second, Instant::now() + LIMIT);
    assert_eq!(voice.enqueue(feedback(second)), Err(VoiceError::Cancelled));
    stt.set_enabled(false, None, |_| {});
    assert!(!voice.stt_active());
    assert_eq!(voice.snapshot().status, TtsState::Ready);
    resume.send(()).unwrap();
    stt.shutdown();
    assert!(stt.wait_for_exit(LIMIT));
    assert_eq!(voice.enqueue(feedback(second)), Err(VoiceError::Cancelled)); // no replay
    let third = NonZeroU64::new(3).unwrap();
    voice.new_review(third, Instant::now() + LIMIT);
    assert!(voice.enqueue(feedback(third)).is_ok());
    assert_eq!(
        voice_events.lock().unwrap().recv_timeout(LIMIT).unwrap(),
        "playing"
    );
    voice.shutdown();
    assert!(voice.wait_for_exit(LIMIT));
}

#[test]
fn master_shutdown_revokes_the_input_lease() {
    let voice = Voice::new(no_tts);
    assert!(voice.set_stt(true));
    let hold = Hold::default();
    let lease = voice.reserve_input(hold.cancel_handle()).unwrap();
    assert!(lease
        .wait_quiet(Instant::now() + LIMIT, || hold.held())
        .is_ok());
    voice.shutdown();
    assert!(!voice.stt_active());
    assert!(hold.cancelled());
    assert!(lease
        .wait_quiet(Instant::now() + LIMIT, || hold.held())
        .is_err());
}

#[test]
fn malformed_recognizer_result_cannot_cross_the_transcript_contract() {
    let mut fake = FakeModel("");
    let mut invocation = Invocation {
        recognizer: &mut fake,
        audio: &[0; 800],
    };
    assert!(matches!(
        invocation.recognize_push_to_talk(&Cancellation::default()),
        Err(VoiceError::InvalidRequest)
    ));
    let mut fake = FakeModel(concat!(
        "01234567890123456789012345678901234567890123456789012345678901234567890123456789",
        "01234567890123456789012345678901234567890123456789012345678901234567890123456789",
        "01234567890123456789012345678901234567890123456789012345678901234567890123456789",
        "01234567890123456789012345678901234567890123456789012345678901234567890123456789",
        "01234567890123456789012345678901234567890123456789012345678901234567890123456789",
        "01234567890123456789012345678901234567890123456789012345678901234567890123456789",
        "01234567890123456789012345678901234567890123456789012345678901234567890123456789"
    ));
    let mut invocation = Invocation {
        recognizer: &mut fake,
        audio: &[0; 800],
    };
    assert!(matches!(
        invocation.recognize_push_to_talk(&Cancellation::default()),
        Err(VoiceError::InvalidRequest)
    ));
}
