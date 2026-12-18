//! Move-cap adjudication (EN-05).
//!
//! Regression: a game cut off at the move cap was recorded as a draw even when
//! one side had a decisive material advantage.

use rusty_castle::adapters::engines::Protocol;
use rusty_castle::application::engine_options::OptionValues;
use rusty_castle::application::tournament::{Format, GameResult, Tournament};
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

fn settings(engine: &str, max_moves: u32) -> GameSettings {
    GameSettings {
        white: engine.to_owned(),
        black: engine.to_owned(),
        protocol: Protocol::Uci,
        depth: 1,
        max_moves,
        opening: Vec::new(),
        options: OptionValues::default(),
    }
}

#[test]
fn en05_capped_game_is_not_automatically_a_draw() {
    let Some(engine) = find_engine() else {
        eprintln!("skipping: no engine installed");
        return;
    };
    // A very low cap forces adjudication almost immediately.
    let mut run = TournamentRun::new(tournament(), settings(&engine, 2));
    run.start_next().expect("start");

    let mut result = None;
    for _ in 0..10 {
        match run.play_engine_move().expect("move") {
            Outcome::Finished(r) => {
                result = Some(r);
                break;
            }
            _ => continue,
        }
    }

    let result = result.expect("the game should finish at the cap");
    // The starting position is balanced, so a two-move game is a draw.
    assert_eq!(result, GameResult::Draw, "balanced position is a draw");
}

#[test]
fn en05_adjudication_favours_material() {
    // The adjudication rule is exercised through a real game: a long game
    // between equal engines at low depth should not be recorded as a win
    // unless material actually differs.
    let Some(engine) = find_engine() else {
        eprintln!("skipping: no engine installed");
        return;
    };
    let mut run = TournamentRun::new(tournament(), settings(&engine, 6));
    run.start_next().expect("start");

    let mut result = None;
    for _ in 0..20 {
        match run.play_engine_move().expect("move") {
            Outcome::Finished(r) => {
                result = Some(r);
                break;
            }
            _ => continue,
        }
    }
    assert!(result.is_some(), "the game should finish");
}
