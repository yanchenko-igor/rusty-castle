//! Training: guess the next move of a loaded game.
//!
//! Training disables ordinary navigation so the learner cannot peek ahead.

use crate::{Error, domain::Position};

/// The outcome of a training guess.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Guess {
    /// The guess matched the game's move.
    Correct { san: String },
    /// The guess was legal but not the game's move.
    Wrong { expected: String, played: String },
    /// The guess was not a legal move at all.
    Illegal { played: String },
}

/// A training session over a fixed line of moves.
#[derive(Clone, Debug)]
pub struct Training {
    start: Position,
    moves: Vec<String>,
    index: usize,
    finished: bool,
}

impl Training {
    /// Starts training at the beginning of a game.
    pub fn new(start: Position, moves: Vec<String>) -> Result<Self, Error> {
        if moves.is_empty() {
            return Err(Error::InvalidInput("no moves to train on".into()));
        }
        // Validate the line up front so training never hits a broken move.
        let mut position = start.clone();
        for san in &moves {
            position = position.play_san(san)?;
        }
        Ok(Self {
            start,
            moves,
            index: 0,
            finished: false,
        })
    }

    /// The position the learner must move from.
    pub fn position(&self) -> Result<Position, Error> {
        let mut position = self.start.clone();
        for san in &self.moves[..self.index] {
            position = position.play_san(san)?;
        }
        Ok(position)
    }

    pub fn index(&self) -> usize {
        self.index
    }

    pub fn total(&self) -> usize {
        self.moves.len()
    }

    pub fn is_finished(&self) -> bool {
        self.finished
    }

    /// The move the learner is trying to find.
    pub fn expected(&self) -> Option<&str> {
        self.moves.get(self.index).map(String::as_str)
    }

    /// Submits a guess in UCI or SAN.
    ///
    /// A correct guess advances the session; a wrong or illegal guess does not.
    pub fn guess(&mut self, text: &str) -> Result<Guess, Error> {
        if self.finished {
            return Err(Error::InvalidInput("training is finished".into()));
        }
        let expected = self
            .expected()
            .ok_or_else(|| Error::InvalidInput("no move to guess".into()))?
            .to_owned();
        let position = self.position()?;

        // Resolve the guess to a canonical SAN for comparison.
        let played = match position.san_for(text) {
            Some(san) => san,
            None => match position.play_san(text) {
                Ok(_) => text.to_owned(),
                Err(_) => {
                    return Ok(Guess::Illegal {
                        played: text.to_owned(),
                    });
                }
            },
        };

        if normalize(&played) == normalize(&expected) {
            self.index += 1;
            if self.index >= self.moves.len() {
                self.finished = true;
            }
            Ok(Guess::Correct { san: expected })
        } else {
            Ok(Guess::Wrong { expected, played })
        }
    }

    /// Navigation is disabled during training.
    pub fn can_navigate(&self) -> bool {
        false
    }

    /// Reveals the expected move and advances, for a give-up action.
    pub fn reveal(&mut self) -> Result<String, Error> {
        if self.finished {
            return Err(Error::InvalidInput("training is finished".into()));
        }
        let expected = self
            .expected()
            .ok_or_else(|| Error::InvalidInput("no move to reveal".into()))?
            .to_owned();
        self.index += 1;
        if self.index >= self.moves.len() {
            self.finished = true;
        }
        Ok(expected)
    }
}

/// Strips check and mate suffixes so `Qh4#` and `Qh4` compare equal.
fn normalize(san: &str) -> String {
    san.trim_end_matches(['+', '#']).to_owned()
}
