//! A running tournament: the single owner of its game, progress, and lifecycle.
//!
//! The UI holds `Option<TournamentRun>`. Every way of leaving a tournament goes
//! through [`TournamentRun::cancel`], so engines are always shut down and state
//! is always cleared in one place.

use crate::{
    Error,
    application::{
        tournament::{GameResult, Pairing, Progress, Tournament},
        tournament_runner::{GameSettings, InteractiveGame, Player},
    },
    domain::Position,
};

/// What happened when a game was played.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// The game continues; a human must move.
    AwaitingHuman,
    /// The game continues; an engine must move.
    AwaitingEngine,
    /// The game finished with this result.
    Finished(GameResult),
}

/// A tournament in progress.
pub struct TournamentRun {
    tournament: Tournament,
    progress: Progress,
    game: Option<InteractiveGame>,
    settings: GameSettings,
    /// The pairing currently being played, if any.
    current: Option<Pairing>,
    /// Whether each participant is played by a human.
    ///
    /// Participants absent from this map are played by the engine.
    humans: std::collections::BTreeMap<String, bool>,
}

impl TournamentRun {
    /// Creates a run for a tournament. No game is started yet.
    pub fn new(tournament: Tournament, settings: GameSettings) -> Self {
        Self {
            tournament,
            progress: Progress::new(),
            game: None,
            settings,
            current: None,
            humans: std::collections::BTreeMap::new(),
        }
    }

    /// Updates the engine settings used for the next game.
    ///
    /// Depth and options are read when a game starts, so changing them on the
    /// Engines page after creating a tournament still takes effect.
    pub fn set_settings(&mut self, settings: GameSettings) {
        self.settings = settings;
    }

    /// The settings the next game will use.
    pub fn settings(&self) -> &GameSettings {
        &self.settings
    }

    /// Marks a participant as human or computer.
    pub fn set_human(&mut self, participant: &str, human: bool) {
        self.humans.insert(participant.to_owned(), human);
    }

    /// Whether a participant is played by a human.
    pub fn is_human(&self, participant: &str) -> bool {
        self.humans.get(participant).copied().unwrap_or(false)
    }

    /// The participants and whether each is human, in tournament order.
    pub fn participants(&self) -> Vec<(String, bool)> {
        self.tournament
            .participants
            .iter()
            .map(|name| (name.clone(), self.is_human(name)))
            .collect()
    }

    pub fn tournament(&self) -> &Tournament {
        &self.tournament
    }

    pub fn progress(&self) -> &Progress {
        &self.progress
    }

    /// The pairing being played, if a game is in progress.
    pub fn current_pairing(&self) -> Option<&Pairing> {
        self.current.as_ref()
    }

    /// The position of the game in progress.
    pub fn position(&self) -> Option<&Position> {
        self.game.as_ref().map(InteractiveGame::position)
    }

    /// The move list of the game in progress.
    pub fn history(&self) -> &[String] {
        self.game
            .as_ref()
            .map(InteractiveGame::history)
            .unwrap_or(&[])
    }

    /// Whether a human must move.
    pub fn awaiting_human(&self) -> bool {
        self.game
            .as_ref()
            .is_some_and(InteractiveGame::awaiting_human)
    }

    /// Whether every scheduled game has been played.
    pub fn is_complete(&self) -> bool {
        self.next_pairing().is_none() && self.game.is_none()
    }

    /// The next unplayed pairing.
    pub fn next_pairing(&self) -> Option<Pairing> {
        self.tournament
            .schedule()
            .into_iter()
            .find(|pairing| !self.progress.is_completed(pairing))
    }

    /// Starts the next game, using each participant's human/computer setting.
    ///
    /// Returns the starting position, or `None` when the tournament is over.
    pub fn start_next(&mut self) -> Result<Option<Position>, Error> {
        if self.game.is_some() {
            return Err(Error::InvalidInput("a game is already in progress".into()));
        }
        let Some(pairing) = self.next_pairing() else {
            return Ok(None);
        };

        let white_human = self.is_human(&pairing.white);
        let black_human = self.is_human(&pairing.black);
        let any_human = white_human || black_human;

        // A computer participant needs an engine. Fail before the game starts
        // rather than after the opening move.
        if (!white_human || !black_human) && self.settings.white.trim().is_empty() {
            return Err(Error::InvalidInput(
                "a computer player needs an engine; configure one on the Engines page".into(),
            ));
        }

        // Vary the opening per pairing so a deterministic engine does not
        // replay the same game in every round. A game with a human starts
        // from the standard position so the human is never handed a move
        // they did not see.
        let mut settings = self.settings.clone();
        settings.opening = if any_human {
            Vec::new()
        } else {
            let seed = pairing
                .white
                .bytes()
                .chain(pairing.black.bytes())
                .fold(0usize, |acc, byte| {
                    acc.wrapping_mul(31).wrapping_add(byte as usize)
                });
            crate::application::tournament_runner::opening_for(
                self.progress.completed().len() + seed,
            )
        };

        let white = if white_human {
            Player::Human
        } else {
            Player::Engine(settings.white.clone())
        };
        let black = if black_human {
            Player::Human
        } else {
            Player::Engine(settings.black.clone())
        };

        let game = InteractiveGame::new(settings, white, black)?;
        let position = game.position().clone();
        self.game = Some(game);
        self.current = Some(pairing);
        Ok(Some(position))
    }

    /// Plays one engine move in the current game.
    pub fn play_engine_move(&mut self) -> Result<Outcome, Error> {
        let Some(game) = self.game.as_mut() else {
            return Err(Error::InvalidInput("no game in progress".into()));
        };
        match game.play_engine_move()? {
            Some(result) => {
                self.finish(result)?;
                Ok(Outcome::Finished(result))
            }
            None => {
                if game.awaiting_human() {
                    Ok(Outcome::AwaitingHuman)
                } else {
                    Ok(Outcome::AwaitingEngine)
                }
            }
        }
    }

    /// Applies a human move in the current game.
    pub fn play_human_move(&mut self, text: &str) -> Result<(), Error> {
        let Some(game) = self.game.as_mut() else {
            return Err(Error::InvalidInput("no game in progress".into()));
        };
        game.play_human_move(text)
    }

    /// Records the current game's result and clears it.
    fn finish(&mut self, result: GameResult) -> Result<(), Error> {
        // Keep the moves with the result so the game can be reviewed later.
        let moves = self
            .game
            .as_ref()
            .map(|game| game.history().to_vec())
            .unwrap_or_default();
        if let Some(pairing) = self.current.take() {
            self.progress.record_with_moves(pairing, result, moves)?;
        }
        if let Some(mut game) = self.game.take() {
            game.shutdown();
        }
        Ok(())
    }

    /// Ends the current game as a draw, for a game abandoned mid-play.
    pub fn abandon_current(&mut self) -> Result<(), Error> {
        if self.game.is_some() {
            self.finish(GameResult::Draw)?;
        }
        Ok(())
    }

    /// Discards the current game without recording a result.
    ///
    /// Used to recover from an engine failure: the game is dropped and the
    /// pairing stays unplayed, so pressing Run starts it again.
    pub fn discard_current(&mut self) {
        if let Some(mut game) = self.game.take() {
            game.shutdown();
        }
        self.current = None;
    }

    /// The completed games, with their moves, for review.
    pub fn completed_games(&self) -> &[crate::application::tournament::CompletedGame] {
        self.progress.completed()
    }

    /// Describes a completed game as a history entry.
    pub fn history_entry(
        &self,
        game: &crate::application::tournament::CompletedGame,
    ) -> crate::application::history::HistoryEntry {
        crate::application::history::HistoryEntry {
            source: format!("Tournament: {}", self.tournament.name),
            white: game.pairing.white.clone(),
            black: game.pairing.black.clone(),
            result: match game.result {
                GameResult::WhiteWin => "1-0".to_owned(),
                GameResult::BlackWin => "0-1".to_owned(),
                GameResult::Draw => "1/2-1/2".to_owned(),
            },
            moves: game.moves.clone(),
            start_fen: None,
            clock: None,
            review: None,
        }
    }

    /// The standings, best first.
    pub fn standings(&self) -> Vec<crate::application::tournament::Standing> {
        self.progress.standings(&self.tournament.participants)
    }

    /// Leaves the tournament entirely: stops the game and releases engines.
    pub fn cancel(&mut self) {
        if let Some(mut game) = self.game.take() {
            game.shutdown();
        }
        self.current = None;
    }
}

impl Drop for TournamentRun {
    fn drop(&mut self) {
        self.cancel();
    }
}
