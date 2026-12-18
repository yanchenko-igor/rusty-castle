//! Tournament move history (EN-05).
//!
//! Regression: the move list stayed empty during a tournament game because the
//! streaming path only redrew the board.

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
        max_moves: 12,
        opening: Vec::new(),
        options: rusty_castle::application::engine_options::OptionValues::default(),
    }
}

fn find_engine() -> Option<String> {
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
fn en05_history_is_available_while_the_game_runs() {
    let Some(engine) = find_engine() else {
        eprintln!("skipping: no engine installed");
        return;
    };
    let mut run = TournamentRun::new(tournament(), settings(&engine));
    run.start_next().expect("start");

    // Play a few moves and check the history grows.
    let mut lengths = Vec::new();
    for _ in 0..6 {
        match run.play_engine_move().expect("move") {
            Outcome::AwaitingEngine => lengths.push(run.history().len()),
            _ => break,
        }
    }

    assert!(!lengths.is_empty(), "moves should have been played");
    assert!(
        lengths.iter().any(|len| *len > 0),
        "history must not stay empty: {lengths:?}"
    );
}

#[test]
fn en05_history_entries_are_san() {
    let Some(engine) = find_engine() else {
        eprintln!("skipping: no engine installed");
        return;
    };
    let mut run = TournamentRun::new(tournament(), settings(&engine));
    run.start_next().expect("start");

    for _ in 0..4 {
        if !matches!(
            run.play_engine_move().expect("move"),
            Outcome::AwaitingEngine
        ) {
            break;
        }
    }

    let history = run.history();
    assert!(!history.is_empty(), "history should have moves");
    // A raw UCI move is exactly four characters: file, rank, file, rank.
    for san in history {
        let is_uci = san.len() == 4
            && san.chars().next().is_some_and(|c| ('a'..='h').contains(&c))
            && san.chars().nth(1).is_some_and(|c| c.is_ascii_digit())
            && san.chars().nth(2).is_some_and(|c| ('a'..='h').contains(&c))
            && san.chars().nth(3).is_some_and(|c| c.is_ascii_digit());
        assert!(!is_uci, "expected SAN, got raw UCI {san}");
    }
}

#[test]
fn en05_history_survives_until_the_game_ends() {
    let Some(engine) = find_engine() else {
        eprintln!("skipping: no engine installed");
        return;
    };
    let mut run = TournamentRun::new(tournament(), settings(&engine));
    run.start_next().expect("start");

    let mut last = 0;
    for _ in 0..20 {
        match run.play_engine_move().expect("move") {
            Outcome::AwaitingEngine => {
                let len = run.history().len();
                assert!(len >= last, "history must not shrink");
                last = len;
            }
            _ => break,
        }
    }
    assert!(last > 0, "at least one move should be recorded");
}
