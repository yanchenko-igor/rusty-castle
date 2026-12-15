//! Running a tournament: play each scheduled game between two engines.
//!
//! The runner is synchronous and blocking: it plays one game to completion and
//! returns the result. The UI drives it from a worker thread so the window
//! stays responsive.

use std::time::Duration;

use crate::{
    Error,
    adapters::engines::Protocol,
    application::{
        engine_session::EngineSession,
        tournament::{GameResult, Pairing, Progress},
    },
    domain::Position,
};

/// How a tournament game is played.
#[derive(Clone, Debug)]
pub struct GameSettings {
    /// Engine command for the white side.
    pub white: String,
    /// Engine command for the black side.
    pub black: String,
    /// Protocol both engines speak.
    pub protocol: Protocol,
    /// Search depth per move.
    pub depth: u32,
    /// Safety cap on total moves, so a broken engine cannot loop forever.
    pub max_moves: u32,
}

impl Default for GameSettings {
    fn default() -> Self {
        Self {
            white: String::new(),
            black: String::new(),
            protocol: Protocol::Uci,
            depth: 4,
            max_moves: 300,
        }
    }
}

/// Plays one tournament game, reporting each position as it is reached.
///
/// The callback receives the position after every move, so a UI can show the
/// game live instead of only its final result.
pub fn play_game_with(
    settings: &GameSettings,
    mut on_position: impl FnMut(&Position),
) -> Result<GameResult, Error> {
    let mut white = launch(&settings.white, settings.protocol)?;
    let mut black = launch(&settings.black, settings.protocol)?;

    let mut position = Position::default();
    let mut moves = 0;
    on_position(&position);

    let outcome = loop {
        if position.is_game_over() {
            break result_from_outcome(position.outcome().as_deref());
        }
        if moves >= settings.max_moves {
            break GameResult::Draw;
        }

        let white_to_move = position.white_to_move();
        let engine = if white_to_move {
            &mut white
        } else {
            &mut black
        };
        engine.request_move(&position)?;
        let mv = wait_for_move(engine)?;

        match position.play_uci(&mv) {
            Ok(next) => {
                position = next;
                on_position(&position);
            }
            Err(_) => {
                // The side that produced an illegal move forfeits.
                break if white_to_move {
                    GameResult::BlackWin
                } else {
                    GameResult::WhiteWin
                };
            }
        }
        moves += 1;
    };

    let _ = white.shutdown();
    let _ = black.shutdown();
    Ok(outcome)
}

/// Plays one tournament game and returns its result.
///
/// An engine that returns an illegal move loses the game: a tournament must
/// not abort because one engine misbehaved.
pub fn play_game(settings: &GameSettings) -> Result<GameResult, Error> {
    play_game_with(settings, |_| {})
}

/// Plays every remaining game in a tournament, reporting each result.
pub fn run_tournament(
    settings: &GameSettings,
    progress: &mut Progress,
    schedule: &[Pairing],
    mut on_result: impl FnMut(&Pairing, GameResult),
) -> Result<(), Error> {
    for pairing in schedule {
        if progress.is_completed(pairing) {
            continue;
        }
        let result = play_game(settings)?;
        progress.record(pairing.clone(), result)?;
        on_result(pairing, result);
    }
    Ok(())
}

fn launch(command: &str, protocol: Protocol) -> Result<EngineSession, Error> {
    let mut parts = command.split_whitespace();
    let binary = parts
        .next()
        .ok_or_else(|| Error::InvalidInput("empty engine command".into()))?;
    let args: Vec<&str> = parts.collect();
    EngineSession::launch(binary, &args, protocol)
}

fn wait_for_move(engine: &EngineSession) -> Result<String, Error> {
    // Engines answer within a bounded time; a silent engine is a failure.
    for _ in 0..600 {
        if let Some(result) = engine.poll_move() {
            return result;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    Err(Error::InvalidInput("engine did not answer in time".into()))
}

fn result_from_outcome(outcome: Option<&str>) -> GameResult {
    match outcome {
        Some("1-0") => GameResult::WhiteWin,
        Some("0-1") => GameResult::BlackWin,
        _ => GameResult::Draw,
    }
}
