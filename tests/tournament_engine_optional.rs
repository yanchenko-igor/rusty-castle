//! Engine configuration is shared, and all-human tournaments need no engine
//! (EN-05).

use rusty_castle::adapters::engines::Protocol;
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

fn no_engine() -> GameSettings {
    GameSettings {
        white: String::new(),
        black: String::new(),
        protocol: Protocol::Uci,
        depth: 1,
        max_moves: 20,
        opening: Vec::new(),
        options: rusty_castle::application::engine_options::OptionValues::default(),
    }
}

#[test]
fn en05_all_human_tournament_needs_no_engine() {
    let mut run = TournamentRun::new(tournament(), no_engine());
    run.set_human("A", true);
    run.set_human("B", true);

    let position = run.start_next().expect("all-human game starts");
    assert!(position.is_some());
    assert!(run.awaiting_human());
}

#[test]
fn en05_computer_participant_without_engine_is_rejected_up_front() {
    let mut run = TournamentRun::new(tournament(), no_engine());
    // Both default to computer, and no engine is configured.
    let result = run.start_next();
    assert!(result.is_err(), "a computer game needs an engine");
    let message = format!("{}", result.unwrap_err());
    assert!(
        message.contains("engine"),
        "the error should mention the engine: {message}"
    );
}

#[test]
fn en05_mixed_game_without_engine_is_rejected() {
    let mut run = TournamentRun::new(tournament(), no_engine());
    run.set_human("A", true);
    // B is still a computer, so an engine is required.
    assert!(run.start_next().is_err());
}

#[test]
fn en05_computer_game_with_engine_starts() {
    let Some(engine) = find_engine() else {
        eprintln!("skipping: no engine installed");
        return;
    };
    let settings = GameSettings {
        white: engine.clone(),
        black: engine,
        ..no_engine()
    };
    let mut run = TournamentRun::new(tournament(), settings);
    assert!(run.start_next().expect("starts").is_some());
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
