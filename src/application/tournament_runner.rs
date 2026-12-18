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
    /// Opening moves applied before engines take over, as UCI text.
    ///
    /// Varying the opening is what stops a deterministic engine from
    /// replaying the same game in every round.
    pub opening: Vec<String>,
    /// Engine options to send before the first search.
    pub options: crate::application::engine_options::OptionValues,
}

impl Default for GameSettings {
    fn default() -> Self {
        Self {
            white: String::new(),
            black: String::new(),
            protocol: Protocol::Uci,
            depth: 4,
            max_moves: 300,
            opening: Vec::new(),
            options: crate::application::engine_options::OptionValues::default(),
        }
    }
}

/// A small set of legal openings, used to vary games between rounds.
///
/// A deterministic engine replays the same game from the same start, so each
/// round begins from a different opening.
pub const OPENINGS: &[&[&str]] = &[
    &[],
    &["e2e4", "e7e5"],
    &["d2d4", "d7d5"],
    &["c2c4", "e7e5"],
    &["g1f3", "d7d5"],
    &["e2e4", "c7c5"],
    &["d2d4", "g8f6"],
    &["e2e4", "e7e6"],
];

/// The opening for a given game index, cycling through the list.
pub fn opening_for(index: usize) -> Vec<String> {
    OPENINGS[index % OPENINGS.len()]
        .iter()
        .map(|mv| (*mv).to_owned())
        .collect()
}

/// Who plays each side in a tournament game.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Player {
    /// A human plays this side; the game pauses for their move.
    Human,
    /// An engine command plays this side.
    Engine(String),
}

/// A game where one side may be human.
///
/// The runner stops at each human turn and returns control, so the UI can
/// collect the move and resume.
pub struct InteractiveGame {
    settings: GameSettings,
    white: Option<EngineSession>,
    black: Option<EngineSession>,
    position: Position,
    moves: u32,
    white_player: Player,
    black_player: Player,
    /// Every move played, as SAN, in order.
    history: Vec<String>,
}

impl InteractiveGame {
    /// Starts a game. Engines are launched lazily on their first turn.
    pub fn new(
        settings: GameSettings,
        white_player: Player,
        black_player: Player,
    ) -> Result<Self, Error> {
        let mut position = Position::default();
        // The opening is part of the game. Record it in the same notation as
        // the moves that follow, so the saved game replays from move one.
        let mut history = Vec::with_capacity(settings.opening.len());
        for mv in &settings.opening {
            let san = position.san_for(mv).unwrap_or_else(|| mv.clone());
            position = position.play_uci(mv)?;
            history.push(san);
        }
        Ok(Self {
            settings,
            white: None,
            black: None,
            position,
            moves: history.len() as u32,
            white_player,
            black_player,
            history,
        })
    }

    /// Every move played so far, as SAN.
    pub fn history(&self) -> &[String] {
        &self.history
    }

    pub fn position(&self) -> &Position {
        &self.position
    }

    /// Whether the side to move is human.
    pub fn awaiting_human(&self) -> bool {
        if self.position.is_game_over() {
            return false;
        }
        matches!(self.current_player(), Player::Human)
    }

    fn current_player(&self) -> &Player {
        if self.position.white_to_move() {
            &self.white_player
        } else {
            &self.black_player
        }
    }

    /// Plays one engine move. Returns `None` when a human must move or the
    /// game is over.
    pub fn play_engine_move(&mut self) -> Result<Option<GameResult>, Error> {
        if self.position.is_game_over() {
            return Ok(Some(result_from_outcome(
                self.position.outcome().as_deref(),
            )));
        }
        if self.moves >= self.settings.max_moves {
            // The cap is a safety net, not a chess result. Adjudicate by
            // material so a winning position is not recorded as a draw.
            return Ok(Some(self.adjudicate()));
        }
        if self.awaiting_human() {
            return Ok(None);
        }

        let white_to_move = self.position.white_to_move();
        let command = match self.current_player() {
            Player::Engine(command) => command.clone(),
            Player::Human => return Ok(None),
        };

        let engine = if white_to_move {
            if self.white.is_none() {
                let mut engine = launch(&command, self.settings.protocol)?;
                // Options are sent once, before the first search.
                engine.set_options(self.settings.options.clone());
                let available = engine.read_options();
                engine.apply_options(&available)?;
                self.white = Some(engine);
            }
            self.white.as_mut().expect("launched")
        } else {
            if self.black.is_none() {
                let mut engine = launch(&command, self.settings.protocol)?;
                engine.set_options(self.settings.options.clone());
                let available = engine.read_options();
                engine.apply_options(&available)?;
                self.black = Some(engine);
            }
            self.black.as_mut().expect("launched")
        };

        engine.request_move_at_depth(&self.position, self.settings.depth)?;
        let mv = wait_for_move(engine)?;

        let san = self.position.san_for(&mv).unwrap_or_else(|| mv.clone());

        match self.position.play_uci(&mv) {
            Ok(next) => {
                self.position = next;
                self.history.push(san);
                self.moves += 1;
                Ok(None)
            }
            Err(_) => Ok(Some(if white_to_move {
                GameResult::BlackWin
            } else {
                GameResult::WhiteWin
            })),
        }
    }

    /// Decides a game that reached the move cap.
    ///
    /// Material decides: a clear advantage wins, otherwise the game is drawn.
    /// This is an adjudication, not a chess result, and the UI says so.
    fn adjudicate(&self) -> GameResult {
        let squares = self.position.squares();
        let mut balance: i32 = 0;
        for piece in squares.iter().flatten() {
            let value = match piece.0 {
                'p' => 1,
                'n' | 'b' => 3,
                'r' => 5,
                'q' => 9,
                _ => 0,
            };
            balance += if piece.1 { value } else { -value };
        }
        // A rook or more is a decisive advantage for adjudication purposes.
        if balance >= 5 {
            GameResult::WhiteWin
        } else if balance <= -5 {
            GameResult::BlackWin
        } else {
            GameResult::Draw
        }
    }

    /// Applies a human move.
    pub fn play_human_move(&mut self, text: &str) -> Result<(), Error> {
        if !self.awaiting_human() {
            return Err(Error::InvalidInput("it is not the human's turn".into()));
        }
        let san = self
            .position
            .san_for(text)
            .unwrap_or_else(|| text.to_owned());
        self.position = self.position.play_uci(text)?;
        self.history.push(san);
        self.moves += 1;
        Ok(())
    }

    /// The result, when the game has ended.
    pub fn result(&self) -> Option<GameResult> {
        if self.position.is_game_over() {
            Some(result_from_outcome(self.position.outcome().as_deref()))
        } else if self.moves >= self.settings.max_moves {
            Some(GameResult::Draw)
        } else {
            None
        }
    }

    pub fn shutdown(&mut self) {
        if let Some(engine) = self.white.take() {
            let _ = engine.shutdown();
        }
        if let Some(engine) = self.black.take() {
            let _ = engine.shutdown();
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

    // Play the configured opening first, so rounds differ.
    for mv in &settings.opening {
        position = position.play_uci(mv)?;
        moves += 1;
    }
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
        engine.request_move_at_depth(&position, settings.depth)?;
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

fn wait_for_move(engine: &mut EngineSession) -> Result<String, Error> {
    // A deep search at high thread counts can take minutes per move. Rather
    // than fail, ask the engine to stop and take the best move it has found:
    // a partial search still yields a legal move, so the game continues.
    let soft_limit = std::time::Duration::from_secs(120);
    let hard_limit = std::time::Duration::from_secs(180);
    let start = std::time::Instant::now();
    let mut asked_to_stop = false;

    loop {
        if let Some(result) = engine.poll_move() {
            return result;
        }

        let elapsed = start.elapsed();
        if !asked_to_stop && elapsed >= soft_limit {
            // Ask for the best move so far; the engine answers with `bestmove`.
            engine.stop_search()?;
            asked_to_stop = true;
        }
        if elapsed >= hard_limit {
            return Err(Error::InvalidInput(
                "engine did not answer even after being asked to stop".into(),
            ));
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

fn result_from_outcome(outcome: Option<&str>) -> GameResult {
    match outcome {
        Some("1-0") => GameResult::WhiteWin,
        Some("0-1") => GameResult::BlackWin,
        _ => GameResult::Draw,
    }
}
