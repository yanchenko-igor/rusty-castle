//! Per-participant human/computer settings (EN-05).
//!
//! A tournament can mix humans and engines, and two humans can play each other.

use rusty_castle::adapters::engines::Protocol;
use rusty_castle::application::tournament::{Format, Tournament};
use rusty_castle::application::tournament_run::TournamentRun;
use rusty_castle::application::tournament_runner::GameSettings;

fn tournament() -> Tournament {
    Tournament::new(
        "T",
        vec!["A".to_owned(), "B".to_owned(), "C".to_owned()],
        Format::RoundRobin,
    )
    .expect("valid")
}

fn settings(engine: &str) -> GameSettings {
    GameSettings {
        white: engine.to_owned(),
        black: engine.to_owned(),
        protocol: Protocol::Uci,
        depth: 1,
        max_moves: 100,
        opening: Vec::new(),
        options: rusty_castle::application::engine_options::OptionValues::default(),
    }
}

fn engine() -> String {
    // Each call writes its own script: a shared path can be opened for writing
    // while another test is executing it, which fails with ETXTBSY.
    let path = unique_script_path("engine");
    let script = "#!/bin/sh\nfen=\"\"\nwhile read line; do\n  case \"$line\" in\n    position*) fen=\"$line\" ;;\n    go*)\n      case \"$fen\" in\n        *\" w \"*) echo \"bestmove e2e4\" ;;\n        *\" b \"*) echo \"bestmove e7e5\" ;;\n        *) echo \"bestmove 0000\" ;;\n      esac\n      ;;\n    quit) exit 0 ;;\n  esac\ndone\n";
    std::fs::write(&path, script).expect("write");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = std::fs::metadata(&path).expect("meta").permissions();
        perms.set_mode(0o755);
        std::fs::set_permissions(&path, perms).expect("chmod");
    }
    path.to_string_lossy().into_owned()
}

/// A fresh temp path for a scripted engine, unique per call.
fn unique_script_path(tag: &str) -> std::path::PathBuf {
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let id = NEXT.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!(
        "rusty-castle-{}-{}-{}.sh",
        tag,
        std::process::id(),
        id
    ))
}

#[test]
fn en05_participants_default_to_computer() {
    let run = TournamentRun::new(tournament(), settings(""));
    for (_, human) in run.participants() {
        assert!(!human, "participants start as computers");
    }
}

#[test]
fn en05_a_participant_can_be_marked_human() {
    let mut run = TournamentRun::new(tournament(), settings(""));
    run.set_human("A", true);
    assert!(run.is_human("A"));
    assert!(!run.is_human("B"));
}

#[test]
fn en05_participants_report_their_kind() {
    let mut run = TournamentRun::new(tournament(), settings(""));
    run.set_human("B", true);
    let participants = run.participants();
    assert_eq!(participants.len(), 3);
    assert_eq!(participants[0], ("A".to_owned(), false));
    assert_eq!(participants[1], ("B".to_owned(), true));
    assert_eq!(participants[2], ("C".to_owned(), false));
}

#[test]
fn en05_two_humans_play_each_other() {
    let mut run = TournamentRun::new(tournament(), settings(&engine()));
    run.set_human("A", true);
    run.set_human("B", true);
    run.start_next().expect("start");

    // A vs B: both human, so the game waits for a person.
    assert!(run.awaiting_human());
    run.play_human_move("d2d4").expect("white moves");
    // Still a human's turn: black is human too.
    assert!(run.awaiting_human());
    run.play_human_move("d7d5").expect("black moves");
    assert_eq!(run.history().len(), 2);
}

#[test]
fn en05_human_versus_computer_waits_only_for_the_human() {
    let mut run = TournamentRun::new(tournament(), settings(&engine()));
    run.set_human("A", true);
    // B stays a computer.
    run.start_next().expect("start");

    assert!(run.awaiting_human(), "white is human");
    run.play_human_move("d2d4").expect("white moves");
    assert!(!run.awaiting_human(), "black is a computer");
}

#[test]
fn en05_all_computers_never_wait() {
    let mut run = TournamentRun::new(tournament(), settings(&engine()));
    run.start_next().expect("start");
    assert!(!run.awaiting_human(), "no humans in this game");
}

#[test]
fn en05_human_game_uses_the_standard_start() {
    let mut run = TournamentRun::new(tournament(), settings(&engine()));
    run.set_human("A", true);
    let position = run.start_next().expect("start").expect("position");
    assert_eq!(
        position.fen(),
        rusty_castle::domain::Position::default().fen(),
        "a game with a human starts from the standard position"
    );
}

#[test]
fn en05_computer_game_varies_the_opening() {
    let mut run = TournamentRun::new(tournament(), settings(&engine()));
    let position = run.start_next().expect("start").expect("position");
    assert_ne!(
        position.fen(),
        rusty_castle::domain::Position::default().fen(),
        "a computer game starts from a varied opening"
    );
}
