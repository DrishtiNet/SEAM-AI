use std::{
    fmt,
    num::NonZeroU64,
    sync::atomic::{AtomicBool, Ordering},
};

/// A speech ID managed by the backend, unique among its live jobs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpeechId(pub NonZeroU64);

/// Fixed, short messages only. There is deliberately no constructor from text:
/// OCR, paths, messages, transcript text and credentials cannot supply a summary.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpeechSummary {
    TerminalSuggestion,
    TablePreview,
    ReplyDraft,
    NoClearMatch,
}

impl SpeechSummary {
    pub const MAX_CHARS: usize = 180;

    pub const fn as_str(self) -> &'static str {
        let text = match self {
            Self::TerminalSuggestion => "A terminal suggestion is ready for review.",
            Self::TablePreview => "A table preview is ready for review.",
            Self::ReplyDraft => "A reply draft is ready for review.",
            Self::NoClearMatch => "There is no clear match.",
        };
        // These templates are ASCII. Bytes and characters have the same count.
        assert!(!text.is_empty() && text.len() <= Self::MAX_CHARS);
        text
    }
}

/// For future use only. A controller must construct this from a live, newly
/// acknowledged review, not from arrival of the review event. The ID correlates
/// requests; it is not an authorization token and does not validate the ack.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PresentedSpeech {
    pub review_id: NonZeroU64,
    pub summary: SpeechSummary,
}

/// Future offline TTS queue-control handle. Neither method may block on device
/// work, initialization, playback or queue capacity. Call enqueue only after
/// the presentation timer has been recorded and outside the core session lock.
pub trait OfflineSpeechOutput: Send + Sync {
    /// Enqueue the fixed summary for local playback, or return a controlled
    /// error (e.g. Disabled, BackendUnavailable). Never wait for free capacity.
    fn enqueue(&self, presented: PresentedSpeech) -> Result<SpeechId, VoiceError>;

    /// Request an immediate stop and invalidate pending speech for this ID.
    /// Callbacks arriving after cancellation must not restart it. Safe to repeat.
    fn cancel(&self, id: SpeechId);
}

/// One request's cooperative cancellation signal, shareable with its worker.
#[derive(Default)]
pub struct Cancellation(AtomicBool);

impl Cancellation {
    pub fn cancel(&self) {
        self.0.store(true, Ordering::Release);
    }

    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::Acquire)
    }
}

/// Untrusted recognition data. No Debug, Display or serde implementation:
/// this value does not belong in IPC, diagnostics or action dispatch.
pub struct UntrustedTranscript(String);

impl UntrustedTranscript {
    pub const MAX_BYTES: usize = 512;

    pub fn new(text: String) -> Result<Self, VoiceError> {
        if text.len() > Self::MAX_BYTES
            || text.trim().is_empty()
            || text.chars().any(char::is_control)
        {
            return Err(VoiceError::InvalidRequest);
        }
        Ok(Self(text))
    }

    /// For local interpretation only, never for logging or execution.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Future worker-owned offline recognizer. The controller may call this only
/// after explicit push-to-talk, on a background worker, and must check the
/// effective STT setting before any lazy device/model access.
pub trait OfflinePushToTalk {
    /// Keep audio buffers private and in RAM; never emit them or write them
    /// to disk. Honor cancellation before opening devices and during work;
    /// release input and discard late data rather than returning a stale result.
    fn recognize_push_to_talk(
        &mut self,
        cancellation: &Cancellation,
    ) -> Result<UntrustedTranscript, VoiceError>;
}

/// Fixed variants and messages only: no backend strings, payloads or paths.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VoiceError {
    Disabled,
    BackendUnavailable,
    MicrophoneUnavailable,
    PermissionDenied,
    LocalModelUnavailable,
    Cancelled,
    InvalidRequest,
    BackendFailure,
}

impl fmt::Display for VoiceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Disabled => "Voice is disabled.",
            Self::BackendUnavailable => "Voice backend is unavailable.",
            Self::MicrophoneUnavailable => "Microphone is unavailable.",
            Self::PermissionDenied => "Voice permission was denied.",
            Self::LocalModelUnavailable => "Local speech model is unavailable.",
            Self::Cancelled => "Voice request cancelled.",
            Self::InvalidRequest => "Invalid voice request.",
            Self::BackendFailure => "Voice backend failed.",
        })
    }
}

impl std::error::Error for VoiceError {}
