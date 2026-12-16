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
        }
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

    /// Starts the next game. `human_plays_white` makes the human take white.
    ///
    /// Returns the starting position, or `None` when the tournament is over.
    pub fn start_next(&mut self, human_plays_white: bool) -> Result<Option<Position>, Error> {
        if self.game.is_some() {
            return Err(Error::InvalidInput("a game is already in progress".into()));
        }
        let Some(pairing) = self.next_pairing() else {
            return Ok(None);
        };

        // Vary the opening per pairing so a deterministic engine does not
        // replay the same game in every round.
        let mut settings = self.settings.clone();
        settings.opening = if human_plays_white {
            // A human game starts from the standard position: the human must
            // make the first move.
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

        let (white, black) = if human_plays_white {
            (Player::Human, Player::Engine(settings.black.clone()))
        } else {
            (
                Player::Engine(settings.white.clone()),
                Player::Engine(settings.black.clone()),
            )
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
        if let Some(pairing) = self.current.take() {
            self.progress.record(pairing, result)?;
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
