//! Tournament engine configuration (EN-05).
//!
//! Regression: the tournament tab used default settings with empty engine
//! commands, so every computer game failed after the opening move.

use rs_board::adapters::engines::Protocol;
use rs_board::application::tournament::{Format, Tournament};
use rs_board::application::tournament_run::TournamentRun;
use rs_board::application::tournament_runner::GameSettings;

fn tournament() -> Tournament {
    Tournament::new(
        "T",
        vec!["A".to_owned(), "B".to_owned()],
        Format::RoundRobin,
    )
    .expect("valid")
}

#[test]
fn en05_default_settings_have_no_engine() {
    // This is why the UI must supply an engine command.
    let settings = GameSettings::default();
    assert!(settings.white.is_empty());
    assert!(settings.black.is_empty());
}

#[test]
fn en05_empty_engine_fails_the_game() {
    let mut run = TournamentRun::new(tournament(), GameSettings::default());
    run.start_next().expect("start");
    // The first engine move cannot launch, so it reports an error.
    let result = run.play_engine_move();
    assert!(result.is_err(), "an empty engine command must fail");
}

#[test]
fn en05_configured_engine_plays() {
    let Some(engine) = find_engine() else {
        eprintln!("skipping: no engine installed");
        return;
    };
    let settings = GameSettings {
        white: engine.clone(),
        black: engine,
        protocol: Protocol::Uci,
        depth: 1,
        max_moves: 10,
        opening: Vec::new(),
    };
    let mut run = TournamentRun::new(tournament(), settings);
    run.start_next().expect("start");

    // The engine must produce at least one move without error.
    let outcome = run.play_engine_move().expect("engine move");
    assert!(
        !matches!(
            outcome,
            rs_board::application::tournament_run::Outcome::AwaitingHuman
        ),
        "no humans in this game"
    );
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
