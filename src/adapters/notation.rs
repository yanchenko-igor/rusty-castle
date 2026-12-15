//! Notation adapters currently delegate FEN validation to the domain.

use crate::{Error, domain::Position};

pub fn parse_fen(text: &str) -> Result<Position, Error> {
    Position::from_fen(text)
}
