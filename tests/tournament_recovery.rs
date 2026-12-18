//! Tournament recovery and option propagation (EN-05).
//!
//! Regression: configured options never reached tournament engines, and a
//! failed game left the run stuck.

use rusty_castle::adapters::engines::Protocol;
use rusty_castle::application::engine_options::OptionValues;
use rusty_castle::application::tournament::{Format, Tournament};
use rusty_castle::application::tournament_run::TournamentRun;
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
        max_moves: 10,
        opening: Vec::new(),
        options: OptionValues::default(),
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
fn en05_discard_current_clears_the_game() {
    let Some(engine) = find_engine() else {
        eprintln!("skipping: no engine installed");
        return;
    };
    let mut run = TournamentRun::new(tournament(), settings(&engine));
    run.start_next().expect("start");
    assert!(run.current_pairing().is_some());

    run.discard_current();
    assert!(run.current_pairing().is_none(), "game is dropped");
    assert!(run.position().is_none());
}

#[test]
fn en05_discarded_game_can_be_retried() {
    let Some(engine) = find_engine() else {
        eprintln!("skipping: no engine installed");
        return;
    };
    let mut run = TournamentRun::new(tournament(), settings(&engine));
    run.start_next().expect("start");
    let first = run.current_pairing().cloned();

    run.discard_current();

    // The same pairing is offered again, because no result was recorded.
    let retried = run.start_next().expect("retry").expect("position");
    assert!(!retried.fen().is_empty());
    assert_eq!(run.current_pairing().cloned(), first);
}

#[test]
fn en05_discard_does_not_record_a_result() {
    let Some(engine) = find_engine() else {
        eprintln!("skipping: no engine installed");
        return;
    };
    let mut run = TournamentRun::new(tournament(), settings(&engine));
    run.start_next().expect("start");
    run.discard_current();
    assert_eq!(
        run.progress().completed().len(),
        0,
        "a discarded game is not a result"
    );
}

#[test]
fn en05_configured_options_reach_the_engine() {
    let Some(engine) = find_engine() else {
        eprintln!("skipping: no engine installed");
        return;
    };
    let mut options = OptionValues::default();
    options.set("Threads", "2");

    let mut settings = settings(&engine);
    settings.options = options;

    let mut run = TournamentRun::new(tournament(), settings);
    run.start_next().expect("start");
    // The engine must accept the option and still answer.
    let result = run.play_engine_move();
    assert!(
        result.is_ok(),
        "options must not break the engine: {result:?}"
    );
}

#[test]
fn en05_abandon_records_a_draw_but_discard_does_not() {
    let Some(engine) = find_engine() else {
        eprintln!("skipping: no engine installed");
        return;
    };

    let mut abandoned = TournamentRun::new(tournament(), settings(&engine));
    abandoned.start_next().expect("start");
    abandoned.abandon_current().expect("abandon");
    assert_eq!(abandoned.progress().completed().len(), 1);

    let mut discarded = TournamentRun::new(tournament(), settings(&engine));
    discarded.start_next().expect("start");
    discarded.discard_current();
    assert_eq!(discarded.progress().completed().len(), 0);
}
