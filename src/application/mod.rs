//! Commands own accepted state; widgets will submit intent.

use crate::{Error, adapters::notation, domain::Position};

#[derive(Debug, Default)]
pub struct Session {
    accepted: Position,
    inspected: Option<Position>,
}

impl Session {
    pub fn accepted_position(&self) -> &Position {
        &self.accepted
    }

    pub fn play_coordinate_move(&mut self, text: &str) -> Result<(), Error> {
        self.accepted = self.accepted.play_uci(text)?;
        self.inspected = None;
        Ok(())
    }

    pub fn play_san_move(&mut self, text: &str) -> Result<(), Error> {
        self.accepted = self.accepted.play_san(text)?;
        self.inspected = None;
        Ok(())
    }

    pub fn inspected_position(&self) -> &Position {
        self.inspected.as_ref().unwrap_or(&self.accepted)
    }

    pub fn inspect_ply(&mut self, ply: usize) -> Result<(), Error> {
        if ply == 0 {
            self.inspected = Some(Position::default());
            Ok(())
        } else {
            Err(Error::InvalidInput(format!("ply {ply} is not available")))
        }
    }

    pub fn import_fen(&mut self, text: &str) -> Result<(), Error> {
        let position = notation::parse_fen(text)?;
        self.accepted = position;
        self.inspected = None;
        Ok(())
    }

    pub fn status_text(&self) -> String {
        self.accepted.fen()
    }
}
