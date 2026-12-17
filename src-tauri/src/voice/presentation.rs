use super::contracts::{OfflineSpeechOutput, PresentedSpeech, SpeechSummary};
use seam_core::{ReviewKind, Session, Times};
use std::{num::NonZeroU64, sync::Mutex, time::Instant};

fn summary(kind: ReviewKind) -> SpeechSummary {
    match kind {
        ReviewKind::Terminal => SpeechSummary::TerminalSuggestion,
        ReviewKind::Table => SpeechSummary::TablePreview,
        ReviewKind::Reply => SpeechSummary::ReplyDraft,
        ReviewKind::Unknown => SpeechSummary::NoClearMatch,
    }
}

pub fn acknowledge(
    session: &Mutex<Session>,
    output: &impl OfflineSpeechOutput,
    id: u64,
    now: impl FnOnce() -> Instant,
) -> Option<Times> {
    let (timing, kind) = {
        let mut session = session.lock().ok()?;
        session.acknowledge(id, now())?
    };
    if let (Some(kind), Some(review_id)) = (kind, NonZeroU64::new(id)) {
        let _ = output.enqueue(PresentedSpeech {
            review_id,
            summary: summary(kind),
        });
    }
    Some(timing)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_category_maps_to_a_fixed_short_template() {
        for (kind, cue) in [
            (ReviewKind::Terminal, SpeechSummary::TerminalSuggestion),
            (ReviewKind::Table, SpeechSummary::TablePreview),
            (ReviewKind::Reply, SpeechSummary::ReplyDraft),
            (ReviewKind::Unknown, SpeechSummary::NoClearMatch),
        ] {
            assert_eq!(summary(kind), cue);
            assert!(!cue.as_str().is_empty() && cue.as_str().split_whitespace().count() <= 12);
        }
    }
}
