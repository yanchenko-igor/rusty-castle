//! Engine options reach tournament engines (EN-01/EN-05).
//!
//! Regression: the Engines page built option controls but never sent them, and
//! a deep search timed out after 30 seconds.

use rusty_castle::adapters::engines::Protocol;
use rusty_castle::application::engine_options::OptionValues;
use rusty_castle::application::tournament::{Format, Tournament};
use rusty_castle::application::tournament_run::{Outcome, TournamentRun};
use rusty_castle::application::tournament_runner::GameSettings;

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

fn tournament() -> Tournament {
    Tournament::new(
        "T",
        vec!["A".to_owned(), "B".to_owned()],
        Format::RoundRobin,
    )
    .expect("valid")
}

#[test]
fn en05_tournament_applies_configured_options() {
    let Some(engine) = find_engine() else {
        eprintln!("skipping: no engine installed");
        return;
    };

    let mut options = OptionValues::default();
    options.set("Threads", "2");
    options.set("Hash", "64");

    let settings = GameSettings {
        white: engine.clone(),
        black: engine,
        protocol: Protocol::Uci,
        depth: 2,
        max_moves: 6,
        opening: Vec::new(),
        options,
    };

    let mut run = TournamentRun::new(tournament(), settings);
    run.start_next().expect("start");

    // The engine must accept the options and still play.
    let outcome = run.play_engine_move().expect("engine move with options");
    assert!(
        !matches!(outcome, Outcome::AwaitingHuman),
        "no humans in this game"
    );
}

#[test]
fn en05_a_deep_search_is_not_cut_short() {
    let Some(engine) = find_engine() else {
        eprintln!("skipping: no engine installed");
        return;
    };

    // Depth 12 takes well over the old 30-second limit on a slow machine but
    // should still complete. This guards the timeout, not the speed.
    let settings = GameSettings {
        white: engine.clone(),
        black: engine,
        protocol: Protocol::Uci,
        depth: 12,
        max_moves: 2,
        opening: Vec::new(),
        options: OptionValues::default(),
    };

    let mut run = TournamentRun::new(tournament(), settings);
    run.start_next().expect("start");
    let result = run.play_engine_move();
    assert!(
        result.is_ok(),
        "a deep search must not time out: {result:?}"
    );
}
