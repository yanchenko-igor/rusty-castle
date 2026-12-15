//! Commands own accepted state; widgets will submit intent.

use crate::{Error, adapters::notation, domain::Position};

/// One accepted move in the game tree.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MoveRecord {
    pub san: String,
    pub uci: String,
    pub position: Position,
}

#[derive(Debug, Default)]
pub struct Session {
    start: Position,
    accepted: Position,
    history: Vec<MoveRecord>,
    inspected: Option<usize>,
}

impl Session {
    pub fn accepted_position(&self) -> &Position {
        &self.accepted
    }

    pub fn history(&self) -> &[MoveRecord] {
        &self.history
    }

    pub fn inspected_index(&self) -> Option<usize> {
        self.inspected
    }

    pub fn play_coordinate_move(&mut self, text: &str) -> Result<(), Error> {
        let next = self.accepted.play_uci(text)?;
        self.record(text, next);
        Ok(())
    }

    pub fn play_san_move(&mut self, text: &str) -> Result<(), Error> {
        let next = self.accepted.play_san(text)?;
        self.record(text, next);
        Ok(())
    }

    fn record(&mut self, text: &str, next: Position) {
        let san = self
            .accepted
            .san_for(text)
            .unwrap_or_else(|| text.to_owned());
        self.history.push(MoveRecord {
            san,
            uci: text.to_owned(),
            position: next.clone(),
        });
        self.accepted = next;
        self.inspected = None;
    }

    /// Position currently shown: the inspected ply, or the live game.
    pub fn inspected_position(&self) -> &Position {
        match self.inspected {
            Some(ply) => self.position_at(ply).unwrap_or(&self.accepted),
            None => &self.accepted,
        }
    }

    /// Inspects a ply: 0 is the start position, `n` is after move `n`.
    pub fn inspect_ply(&mut self, ply: usize) -> Result<(), Error> {
        if ply > self.history.len() {
            return Err(Error::InvalidInput(format!("ply {ply} is not available")));
        }
        self.inspected = if ply == self.history.len() {
            None
        } else {
            Some(ply)
        };
        Ok(())
    }

    /// Position at a ply: 0 is the start, `n` is after move `n`.
    pub fn position_at(&self, ply: usize) -> Option<&Position> {
        if ply == 0 {
            Some(&self.start)
        } else {
            self.history.get(ply - 1).map(|record| &record.position)
        }
    }

    pub fn step_back(&mut self) -> Result<(), Error> {
        let current = self.inspected.unwrap_or(self.history.len());
        self.inspected = Some(current.saturating_sub(1));
        Ok(())
    }

    pub fn step_forward(&mut self) -> Result<(), Error> {
        let current = self.inspected.unwrap_or(self.history.len());
        let next = (current + 1).min(self.history.len());
        self.inspected = if next == self.history.len() {
            None
        } else {
            Some(next)
        };
        Ok(())
    }

    pub fn to_start(&mut self) -> Result<(), Error> {
        self.inspected = Some(0);
        Ok(())
    }

    pub fn to_end(&mut self) -> Result<(), Error> {
        self.inspected = None;
        Ok(())
    }

    pub fn import_fen(&mut self, text: &str) -> Result<(), Error> {
        let position = notation::parse_fen(text)?;
        self.start = position.clone();
        self.accepted = position;
        self.history.clear();
        self.inspected = None;
        Ok(())
    }

    pub fn status_text(&self) -> String {
        let shown = self.inspected_position().fen();
        match self.inspected {
            Some(index) => format!("Inspecting ply {index} — {shown}"),
            None => shown,
        }
    }
}
