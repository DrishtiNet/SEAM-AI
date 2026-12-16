use seam_core::{
    tasks::{act, classify},
    Task, Word,
};

fn route(rows: &[&str]) -> Task {
    let words = rows
        .iter()
        .enumerate()
        .flat_map(|(row, line)| {
            let mut x = 20;
            line.split_whitespace().map(move |text| {
                let w = text.chars().count() as u32 * 8;
                let word = Word {
                    text: text.into(),
                    x,
                    y: 20 + row as u32 * 28,
                    w,
                    h: 15,
                    confidence: 0.96,
                };
                x += w + 7;
                word
            })
        })
        .collect::<Vec<_>>();
    act(classify(&words, 1200, 720)).task
}

#[test]
fn split_diagnostic_colon_preserves_matching_and_recency() {
    for (bad, corrected) in [
        ("statsu", "status"),
        ("sattus", "status"),
        ("remtoe", "remote"),
    ] {
        let prompt = format!("PS C:\\Demo Workspace> git {bad}");
        let diagnostic = format!("git : '{bad}' is not a git command. See 'git --help'.");
        assert!(matches!(
            route(&[&prompt, &diagnostic, r"PS C:\Demo Workspace>"]),
            Task::Terminal { command, .. } if command == format!("git {corrected}")
        ));
        for trailing in [r"PS C:\Demo Workspace> git version", "$ git log"] {
            assert!(matches!(
                route(&[&prompt, &diagnostic, trailing]),
                Task::Unknown { .. }
            ));
        }
    }
    for incompatible in ["$ git remote -v", "$ git haed", "$ git statsu && echo ok"] {
        assert!(matches!(
            route(&[incompatible, "git : 'statsu' is not a git command."]),
            Task::Unknown { .. }
        ));
    }
    assert!(matches!(
        route(&["$ git statsu", "git : 'statsu' is not"]),
        Task::Unknown { .. }
    ));
}

const ERROR: &str = "git: 'brahch' is not a git command.";
const PS: &str = r"PS C:\work> git brahch";
const SPLIT: &str = "sam@desk % git versoin";
const VERSION_ERROR: &str = "git: 'versoin' is not a git command.";

#[test]
fn windows_powershell_drive_prompts() {
    for prompt in [
        PS,
        r"PS D:\Release Work (2026)> git brahch",
        r"PS D:\পরীক্ষা> git brahch",
    ] {
        assert!(matches!(
            route(&[prompt, ERROR, r"PS C:\work>"]),
            Task::Terminal { command, .. } if command == "git branch"
        ));
    }
}

#[test]
fn separated_shell_markers() {
    for prompt in [SPLIT, "sam@desk $ git versoin"] {
        assert!(matches!(
            route(&[prompt, VERSION_ERROR, "sam@desk $"]),
            Task::Terminal { command, .. } if command == "git version"
        ));
    }
}

#[test]
fn quoted_or_embedded_prompt_still_abstains() {
    for rows in [
        vec![r"> PS C:\work> git brahch", ERROR],
        vec!["Subject: Screenshot of the test console", PS, ERROR],
        vec!["On Monday, Jo wrote:", PS, ERROR],
        vec![r"Instructions: PS C:\work> git brahch", ERROR],
        vec![r"Terminal PS C:\work> git brahch", ERROR],
        vec![r"PS \\server\shared> git brahch", ERROR],
        vec![r"PS C:\work & hello> git brahch", ERROR],
        vec![r#"PS C:\a"b> git brahch"#, ERROR],
        vec!["narrator > git brahch", ERROR],
        vec!["cat > git brahch", ERROR],
        vec!["not a prompt sam@desk % git versoin", VERSION_ERROR],
    ] {
        assert!(
            matches!(route(&rows), Task::Unknown { .. }),
            "unexpected route on {rows:?}"
        );
    }
}

#[test]
fn authority_remains_a_matching_diagnostic_and_one_safe_git_subcommand() {
    for rows in [
        vec![PS, "git: 'statsu' is not a git command."],
        vec![PS, "fatal: not a git repository."],
        vec![
            r"PS C:\work> git branch",
            "git: 'branch' is not a git command.",
        ],
        vec![r"PS C:\work> git brahch --all", ERROR],
        vec![r"PS C:\work> git brahch && echo done", ERROR],
        vec![r"PS C:\work> git brahch; echo done", ERROR],
        vec![r"PS C:\work> git brahch | echo done", ERROR],
        vec![r"PS C:\work> git brahch > results.txt", ERROR],
        vec![r"PS C:\work> git brahch < results.txt", ERROR],
        vec![r"PS C:\work> $ git brahch", ERROR],
        vec![r"PS C:\work> git pus", "git: 'pus' is not a git command."],
        vec!["sam@desk % git versoin --help", VERSION_ERROR],
        vec!["sam@desk % git versoin ; echo done", VERSION_ERROR],
        vec!["sam@desk % git versoin # comment", VERSION_ERROR],
        vec!["sam@desk % git versoin >/dev/null", VERSION_ERROR],
    ] {
        assert!(
            matches!(route(&rows), Task::Unknown { .. }),
            "unexpected route on {rows:?}"
        );
    }
}

#[test]
fn newer_prompted_commands_win_over_a_matching_older_error() {
    for later in [
        r"PS C:\work> git status",
        r"PS C:\work> git status --short",
        r"PS C:\work> Get-Date",
        "sam@desk % git status",
        "sam@desk % git status --short",
        "sam@desk % echo ready",
    ] {
        let rows = ["$ git brahch", ERROR, later];
        assert!(
            matches!(route(&rows), Task::Unknown { .. }),
            "unexpected route on {rows:?}"
        );
    }
}

#[test]
fn ordinary_terminal_examples_are_unchanged() {
    for prompt in ["git brahch", "$ git brahch", "root@desk:/tmp# git brahch"] {
        assert!(matches!(
            route(&[prompt, ERROR, "$"]),
            Task::Terminal { command, .. } if command == "git branch"
        ));
    }
}
