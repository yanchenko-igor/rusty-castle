//! Game state and rules: independent of GTK and I/O.
//!
//! Shakmaty is the ordinary-chess rule authority. Its types stay behind this
//! boundary so the application and presentation do not depend on its API.

use shakmaty::{CastlingMode, Chess, EnPassantMode, Position as _, fen::Fen};

use crate::Error;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Position {
    pub(crate) chess: Chess,
}

impl Position {
    pub fn fen(&self) -> String {
        Fen::from_position(&self.chess, EnPassantMode::Always).to_string()
    }

    pub fn from_fen(text: &str) -> Result<Self, Error> {
        let fen: Fen = text
            .parse()
            .map_err(|_| Error::InvalidInput("malformed FEN".into()))?;
        let mode = CastlingMode::detect(fen.as_setup());
        let chess = fen
            .into_position(mode)
            .map_err(|_| Error::InvalidInput("illegal FEN position".into()))?;
        Ok(Self { chess })
    }

    pub fn play_uci(&self, text: &str) -> Result<Self, Error> {
        let uci: shakmaty::uci::UciMove = text
            .parse()
            .map_err(|_| Error::IllegalMove(text.to_owned()))?;
        let chess = self
            .chess
            .clone()
            .play(
                uci.to_move(&self.chess)
                    .map_err(|_| Error::IllegalMove(text.to_owned()))?,
            )
            .map_err(|_| Error::IllegalMove(text.to_owned()))?;
        Ok(Self { chess })
    }
}
