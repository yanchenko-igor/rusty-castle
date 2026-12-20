//! TournamentRun lifecycle acceptance seeds (EN-05).
//!
//! The run is the single owner of a tournament's game, progress, and engines.

use rusty_castle::adapters::engines::Protocol;
use rusty_castle::application::tournament::{Format, GameResult, Tournament};
use rusty_castle::application::tournament_run::{Outcome, TournamentRun};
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

/// An engine that answers with a legal move for the side to move.
fn alternating_engine() -> String {
    // Each call writes its own script: a shared path can be opened for writing
    // while another test is executing it, which fails with ETXTBSY.
    let path = unique_script_path("alternating-engine");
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
fn en05_run_starts_with_no_game() {
    let run = TournamentRun::new(tournament(), settings(""));
    assert!(run.current_pairing().is_none());
    assert!(run.position().is_none());
    assert!(!run.is_complete());
}

#[test]
fn en05_start_next_returns_the_starting_position() {
    let engine = alternating_engine();
    let mut run = TournamentRun::new(tournament(), settings(&engine));
    let position = run.start_next().expect("start").expect("position");
    // Engine games start from a varied opening, so the position is not the
    // standard start; it must still be a legal position.
    assert!(!position.fen().is_empty());
    assert!(run.current_pairing().is_some());
}

#[test]
fn en05_human_game_starts_from_the_standard_position() {
    let engine = alternating_engine();
    let mut run = TournamentRun::new(tournament(), settings(&engine));
    // Mark both participants human so the game waits for a person.
    run.set_human("A", true);
    run.set_human("B", true);
    let position = run.start_next().expect("start").expect("position");
    assert_eq!(
        position.fen(),
        rusty_castle::domain::Position::default().fen(),
        "a human game starts from the standard position"
    );
}

#[test]
fn en05_start_next_twice_is_rejected() {
    let engine = alternating_engine();
    let mut run = TournamentRun::new(tournament(), settings(&engine));
    run.start_next().expect("first");
    assert!(run.start_next().is_err(), "a game is already running");
}

#[test]
fn en05_human_game_starts_with_the_human_to_move() {
    let engine = alternating_engine();
    let mut run = TournamentRun::new(tournament(), settings(&engine));
    run.set_human("A", true);
    run.set_human("B", true);
    run.start_next().expect("start");
    assert!(run.awaiting_human(), "human plays white and moves first");
}

#[test]
fn en05_human_move_is_applied() {
    let engine = alternating_engine();
    let mut run = TournamentRun::new(tournament(), settings(&engine));
    run.set_human("A", true);
    run.set_human("B", true);
    run.start_next().expect("start");
    run.play_human_move("d2d4").expect("human move");
    assert_eq!(run.history().len(), 1);
    assert_eq!(run.history()[0], "d4");
}

#[test]
fn en05_engine_move_advances_the_game() {
    let engine = alternating_engine();
    let mut run = TournamentRun::new(tournament(), settings(&engine));
    run.start_next().expect("start");
    let before = run.position().expect("position").fen();
    let outcome = run.play_engine_move().expect("engine move");

    match outcome {
        Outcome::Finished(_) => {
            // The scripted engine cannot track position, so it may forfeit.
            // What matters is that the game ended cleanly.
            assert!(run.position().is_none(), "a finished game is cleared");
        }
        Outcome::AwaitingEngine | Outcome::AwaitingHuman => {
            assert_ne!(run.position().expect("position").fen(), before);
        }
    }
}

#[test]
fn en05_cancel_clears_the_game() {
    let engine = alternating_engine();
    let mut run = TournamentRun::new(tournament(), settings(&engine));
    run.start_next().expect("start");
    assert!(run.current_pairing().is_some());

    run.cancel();
    assert!(run.current_pairing().is_none());
    assert!(run.position().is_none());
    assert!(run.history().is_empty());
}

#[test]
fn en05_cancel_is_idempotent() {
    let engine = alternating_engine();
    let mut run = TournamentRun::new(tournament(), settings(&engine));
    run.start_next().expect("start");
    run.cancel();
    run.cancel();
    assert!(run.current_pairing().is_none());
}

#[test]
fn en05_cancel_keeps_completed_results() {
    let engine = alternating_engine();
    let mut run = TournamentRun::new(tournament(), settings(&engine));
    run.start_next().expect("start");
    // Play until the game ends.
    for _ in 0..200 {
        if let Outcome::Finished(_) = run.play_engine_move().expect("move") {
            break;
        }
    }
    let completed = run.progress().completed().len();
    assert!(completed > 0, "a game should have finished");

    run.cancel();
    assert_eq!(
        run.progress().completed().len(),
        completed,
        "cancel must not discard finished results"
    );
}

#[test]
fn en05_abandoning_a_game_records_a_draw() {
    let engine = alternating_engine();
    let mut run = TournamentRun::new(tournament(), settings(&engine));
    run.start_next().expect("start");
    run.abandon_current().expect("abandon");
    assert_eq!(run.progress().completed().len(), 1);
    assert_eq!(run.progress().completed()[0].result, GameResult::Draw);
    assert!(run.current_pairing().is_none());
}

#[test]
fn en05_run_is_complete_after_every_game() {
    let engine = alternating_engine();
    let mut run = TournamentRun::new(tournament(), settings(&engine));
    for _ in 0..3 {
        run.start_next().expect("start");
        for _ in 0..200 {
            if let Outcome::Finished(_) = run.play_engine_move().expect("move") {
                break;
            }
        }
    }
    assert!(run.is_complete(), "all three games should be played");
    assert!(run.start_next().expect("start").is_none());
}

#[test]
fn en05_dropping_the_run_releases_engines() {
    let engine = alternating_engine();
    let mut run = TournamentRun::new(tournament(), settings(&engine));
    run.start_next().expect("start");
    run.play_engine_move().expect("move");
    // Dropping the run must not panic and must shut the engines down.
    drop(run);
}
