//! No training or app-name signals. Synthetic held-out words only.
use seam_core::{
    tasks::{act, classify},
    Task, Word,
};
use std::time::Instant;
fn read(rows: &[&str], score: f32) -> Task {
    let mut words = vec![];
    for (r, row) in rows.iter().enumerate() {
        for (col, s) in row.split('|').enumerate() {
            if s.is_empty() {
                continue;
            }
            words.push(Word {
                text: s.into(),
                x: 10 + col as u32 * 200,
                y: r as u32 * 28 + 5,
                w: s.len() as u32 * 6,
                h: 16,
                confidence: score,
            })
        }
    }
    let start = Instant::now();
    let route = classify(&words, 1080, 700);
    println!("route only: {} microseconds", start.elapsed().as_micros());
    act(route).task
}
#[test]
fn table_warns_when_an_incompatible_row_truncates_the_preview() {
    let rows = ["SKU|Units|Total", "091|4|12.20", "214|2|-4.10"];
    let with_footer = [rows[0], rows[1], rows[2], "Page 1"];
    assert!(matches!(
        read(&with_footer, 0.97),
        Task::Table { cells, warning: false } if cells.len() == 3
    ));
    let with_unmatched_cells = [rows[0], rows[1], rows[2], "321|5|4.10|10"];
    assert!(matches!(
        read(&with_unmatched_cells, 0.97),
        Task::Table { cells, warning: true } if cells.len() == 3
    ));
}

#[test]
fn reply_does_not_borrow_an_unrelated_time_from_the_next_sentence() {
    assert!(matches!(
        read(&["Please send the report. Our office closes at 5 PM."], 0.97),
        Task::Reply { draft } if draft.contains("When do you need it?") && !draft.contains("5 PM")
    ));
    assert!(matches!(
        read(&["Could you send the report by 5 p.m.? We open at 9 AM."], 0.97),
        Task::Reply { draft } if draft.contains("5 p.m") && !draft.contains("9 AM")
    ));
}

#[test]
fn heldout() {
    assert!(
        matches!(read(&["Browser tab: build help","user@host% git dif","git: 'dif' is not a git command."],0.94),Task::Terminal{command,..} if command=="git diff")
    );
    assert!(
        matches!(read(&["Invoices","SKU|Units|Total","091|4|12.20","214||-4.10","Page 1"],0.97),Task::Table{cells,..} if cells.len()==3)
    );
    assert!(
        matches!(read(&["Hi Mira","Are you available on Thursday at 11 AM?","> git statsu"],0.96),Task::Reply{draft} if draft.contains("Thursday at 11 AM"))
    );
    for input in [
        vec![],
        vec!["Overview of the plan."],
        vec![
            "Subject: example",
            "$ git brach",
            "git: 'brach' is not a git command.",
        ],
        vec!["Could we meet?", "Can you share the slides?"],
        vec!["On Monday, Jen wrote:", "Could you meet at 4 PM?"],
    ] {
        assert!(matches!(read(&input, 0.9), Task::Unknown { .. }));
    }
    assert!(matches!(
        read(&["SKU|Units|Total", "091|4|12.20", "214||-4.10"], 0.31),
        Task::Unknown { .. }
    ));
}
