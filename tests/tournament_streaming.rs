//! Tournament game streaming (EN-05).
//!
//! Regression: the board only updated when the whole game finished, so a fast
//! engine game appeared to do nothing.

use rusty_castle::adapters::engines::Protocol;
use rusty_castle::application::tournament::{Format, Tournament};
use rusty_castle::application::tournament_run::{Outcome, TournamentRun};
use rusty_castle::application::tournament_runner::GameSettings;

fn tournament() -> Tournament {
    Tournament::new(
        "T",
        vec!["A".to_owned(), "B".to_owned()],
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
        max_moves: 20,
        opening: Vec::new(),
        options: rusty_castle::application::engine_options::OptionValues::default(),
    }
}

/// A real engine, when one is installed.
///
/// A scripted engine cannot track position, so it forfeits on its first move
/// and never exercises a multi-move game.
fn engine() -> Option<String> {
    for candidate in [
        "/usr/sbin/stockfish",
        "/usr/bin/stockfish",
        "/usr/local/bin/stockfish",
    ] {
        if std::path::Path::new(candidate).exists() {
            return Some(candidate.to_owned());
        }
    }
    None
}

#[test]
fn en05_each_engine_move_is_observable() {
    let Some(engine) = engine() else {
        eprintln!("skipping: no engine installed");
        return;
    };
    let mut run = TournamentRun::new(tournament(), settings(&engine));
    run.start_next().expect("start");

    // The position must be readable before any move is played.
    assert!(run.position().is_some(), "starting position is available");

    let mut seen = Vec::new();
    for _ in 0..20 {
        match run.play_engine_move().expect("move") {
            Outcome::AwaitingEngine => {
                // A position is available after every move.
                let position = run.position().expect("position after move");
                seen.push(position.fen());
            }
            Outcome::AwaitingHuman => break,
            Outcome::Finished(_) => break,
        }
    }

    assert!(!seen.is_empty(), "at least one move should be observable");
    // Positions must differ: the game actually progressed.
    let distinct: std::collections::HashSet<_> = seen.iter().collect();
    assert!(
        distinct.len() > 1,
        "positions must change as the game plays"
    );
}

#[test]
fn en05_history_grows_during_play() {
    let Some(engine) = engine() else {
        eprintln!("skipping: no engine installed");
        return;
    };
    let mut run = TournamentRun::new(tournament(), settings(&engine));
    run.start_next().expect("start");
    // The tournament may open the game with a few moves; those are part of the
    // history now, so it need not start empty.
    let start = run.history().len();

    let mut lengths = Vec::new();
    for _ in 0..20 {
        match run.play_engine_move().expect("move") {
            Outcome::AwaitingEngine => lengths.push(run.history().len()),
            _ => break,
        }
    }

    assert!(!lengths.is_empty());
    // The move list grows monotonically while the game runs.
    for pair in lengths.windows(2) {
        assert!(pair[1] >= pair[0], "history must not shrink: {lengths:?}");
    }
    assert!(lengths.last().copied().unwrap_or(0) > start);
}

#[test]
fn en05_starting_position_is_available_before_the_first_move() {
    let Some(engine) = engine() else {
        eprintln!("skipping: no engine installed");
        return;
    };
    let mut run = TournamentRun::new(tournament(), settings(&engine));
    let position = run.start_next().expect("start").expect("position");
    assert_eq!(run.position().expect("position").fen(), position.fen());
}
