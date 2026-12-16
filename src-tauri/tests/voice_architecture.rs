//! Verify the original Phase 01 contracts in isolation.
#[path = "../src/voice/config.rs"]
mod config;
#[path = "../src/voice/contracts.rs"]
mod contracts;

use std::num::NonZeroU64;

use config::VoiceConfig;
use contracts::{
    Cancellation, OfflinePushToTalk, OfflineSpeechOutput, PresentedSpeech, SpeechId, SpeechSummary,
    UntrustedTranscript, VoiceError,
};
use serde::{
    de::value::{Error as DecodeError, MapDeserializer},
    Deserialize, Serialize,
};

#[test]
fn default_is_off() {
    let config = VoiceConfig::default();
    assert!(!config.enabled && !config.tts_enabled && !config.stt_enabled);
    assert!(!config.tts_active() && !config.stt_active());
}

#[test]
fn effective_settings_follow_all_eight_combinations() {
    let cases = [
        (false, false, false, false, false),
        (false, false, true, false, false),
        (false, true, false, false, false),
        (false, true, true, false, false),
        (true, false, false, false, false),
        (true, false, true, false, true),
        (true, true, false, true, false),
        (true, true, true, true, true),
    ];
    for (enabled, tts_enabled, stt_enabled, expected_tts, expected_stt) in cases {
        let config = VoiceConfig {
            enabled,
            tts_enabled,
            stt_enabled,
        };
        assert_eq!(config.tts_active(), expected_tts);
        assert_eq!(config.stt_active(), expected_stt);
    }
}

fn decode<const N: usize>(fields: [(&str, bool); N]) -> Result<VoiceConfig, DecodeError> {
    VoiceConfig::deserialize(MapDeserializer::new(fields.into_iter()))
}

#[test]
fn missing_flags_do_not_opt_in() {
    assert_eq!(decode([]).unwrap(), VoiceConfig::default());
    let children_only = decode([("tts_enabled", true), ("stt_enabled", true)]).unwrap();
    assert!(children_only.tts_enabled && children_only.stt_enabled);
    assert!(!children_only.tts_active() && !children_only.stt_active());
    let master_only = decode([("enabled", true)]).unwrap();
    assert!(master_only.enabled);
    assert!(!master_only.tts_active() && !master_only.stt_active());
}

#[test]
fn invalid_configuration_is_rejected() {
    fn requires_serialize<T: Serialize>() {}
    requires_serialize::<VoiceConfig>();
    assert!(decode([("enable", true)]).is_err());
    assert!(decode([("enabled", false), ("enabled", true)]).is_err());
    let wrong_type = MapDeserializer::<_, DecodeError>::new([("enabled", 1_u64)].into_iter());
    assert!(VoiceConfig::deserialize(wrong_type).is_err());
}

#[test]
fn summaries_are_fixed_and_bounded() {
    let summaries = [
        (
            SpeechSummary::TerminalSuggestion,
            "A terminal suggestion is ready for review.",
        ),
        (
            SpeechSummary::TablePreview,
            "A table preview is ready for review.",
        ),
        (
            SpeechSummary::ReplyDraft,
            "A reply draft is ready for review.",
        ),
        (SpeechSummary::NoClearMatch, "There is no clear match."),
    ];
    for (summary, expected) in summaries {
        let text = summary.as_str();
        assert_eq!(text, expected);
        assert!(text.is_ascii() && (1..=SpeechSummary::MAX_CHARS).contains(&text.len()));
    }
}

#[test]
fn transcript_is_bounded_untrusted_data_even_if_it_says_approve() {
    for invalid in [String::new(), "  ".into(), "x\ny".into(), "é".repeat(257)] {
        assert!(matches!(
            UntrustedTranscript::new(invalid),
            Err(VoiceError::InvalidRequest)
        ));
    }
    assert!(UntrustedTranscript::new("é".repeat(256)).is_ok());
    assert_eq!(
        UntrustedTranscript::new("approve".into()).unwrap().as_str(),
        "approve"
    );
}

#[test]
fn contracts_accept_test_doubles_without_a_device() {
    struct UnavailableOutput;
    impl OfflineSpeechOutput for UnavailableOutput {
        fn enqueue(&self, request: PresentedSpeech) -> Result<SpeechId, VoiceError> {
            assert_eq!(request.review_id.get(), 1);
            assert_eq!(request.summary, SpeechSummary::ReplyDraft);
            Err(VoiceError::BackendUnavailable)
        }

        fn cancel(&self, _: SpeechId) {}
    }

    struct MissingInput;
    impl OfflinePushToTalk for MissingInput {
        fn recognize_push_to_talk(
            &mut self,
            cancellation: &Cancellation,
        ) -> Result<UntrustedTranscript, VoiceError> {
            Err(if cancellation.is_cancelled() {
                VoiceError::Cancelled
            } else {
                VoiceError::MicrophoneUnavailable
            })
        }
    }

    let output: &dyn OfflineSpeechOutput = &UnavailableOutput;
    let id = NonZeroU64::MIN;
    assert_eq!(
        output.enqueue(PresentedSpeech {
            review_id: id,
            summary: SpeechSummary::ReplyDraft,
        }),
        Err(VoiceError::BackendUnavailable)
    );
    output.cancel(SpeechId(id));
    output.cancel(SpeechId(id));

    let input: &mut dyn OfflinePushToTalk = &mut MissingInput;
    let stop = Cancellation::default();
    assert!(!stop.is_cancelled());
    assert!(matches!(
        input.recognize_push_to_talk(&stop),
        Err(VoiceError::MicrophoneUnavailable)
    ));
    std::thread::scope(|scope| {
        scope.spawn(|| {
            stop.cancel();
            stop.cancel();
        });
    });
    assert!(matches!(
        input.recognize_push_to_talk(&stop),
        Err(VoiceError::Cancelled)
    ));
}

#[test]
fn errors_have_only_fixed_safe_messages() {
    for (error, message) in [
        (VoiceError::Disabled, "Voice is disabled."),
        (
            VoiceError::BackendUnavailable,
            "Voice backend is unavailable.",
        ),
        (
            VoiceError::MicrophoneUnavailable,
            "Microphone is unavailable.",
        ),
        (VoiceError::PermissionDenied, "Voice permission was denied."),
        (
            VoiceError::LocalModelUnavailable,
            "Local speech model is unavailable.",
        ),
        (VoiceError::Cancelled, "Voice request cancelled."),
        (VoiceError::InvalidRequest, "Invalid voice request."),
        (VoiceError::BackendFailure, "Voice backend failed."),
    ] {
        assert_eq!(error.to_string(), message);
    }
}
