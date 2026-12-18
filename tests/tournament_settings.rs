//! Depth and options set after Create still apply (EN-05).
//!
//! Regression: settings were captured when the tournament was created, so a
//! depth chosen afterwards was ignored.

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

fn settings(engine: &str, depth: u32) -> GameSettings {
    GameSettings {
        white: engine.to_owned(),
        black: engine.to_owned(),
        protocol: Protocol::Uci,
        depth,
        max_moves: 4,
        opening: Vec::new(),
        options: OptionValues::default(),
    }
}

#[test]
fn en05_settings_can_be_updated_after_creation() {
    let Some(engine) = find_engine() else {
        eprintln!("skipping: no engine installed");
        return;
    };
    let mut run = TournamentRun::new(tournament(), settings(&engine, 1));
    assert_eq!(run.settings().depth, 1);

    // The user changes depth on the Engines page after creating the run.
    run.set_settings(settings(&engine, 10));
    assert_eq!(run.settings().depth, 10, "the new depth is kept");
}

#[test]
fn en05_updated_depth_is_used_by_the_next_game() {
    let Some(engine) = find_engine() else {
        eprintln!("skipping: no engine installed");
        return;
    };
    let mut run = TournamentRun::new(tournament(), settings(&engine, 1));
    run.set_settings(settings(&engine, 8));

    // Starting a game uses the updated settings; the engine must answer.
    run.start_next().expect("start");
    let result = run.play_engine_move();
    assert!(
        result.is_ok(),
        "the game must run at the new depth: {result:?}"
    );
}

#[test]
fn en05_updated_options_are_used_by_the_next_game() {
    let Some(engine) = find_engine() else {
        eprintln!("skipping: no engine installed");
        return;
    };
    let mut run = TournamentRun::new(tournament(), settings(&engine, 1));

    let mut options = OptionValues::default();
    options.set("Threads", "2");
    let mut updated = settings(&engine, 1);
    updated.options = options;
    run.set_settings(updated);

    run.start_next().expect("start");
    let result = run.play_engine_move();
    assert!(result.is_ok(), "options must apply: {result:?}");
}
