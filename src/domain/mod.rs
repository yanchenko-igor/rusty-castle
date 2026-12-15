//! Game state and rules: independent of GTK and I/O.
//!
//! Shakmaty is the ordinary-chess rule authority. Its types stay behind this
//! boundary so the application and presentation do not depend on its API.

use shakmaty::{CastlingMode, Chess, EnPassantMode, Position as _, fen::Fen, san::San};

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

    pub fn play_san(&self, text: &str) -> Result<Self, Error> {
        let san: San = text
            .parse()
            .map_err(|_| Error::IllegalMove(text.to_owned()))?;
        let chess = self
            .chess
            .clone()
            .play(
                san.to_move(&self.chess)
                    .map_err(|_| Error::IllegalMove(text.to_owned()))?,
            )
            .map_err(|_| Error::IllegalMove(text.to_owned()))?;
        Ok(Self { chess })
    }

    /// SAN for a move entered as UCI, when it is legal.
    pub fn san_for(&self, text: &str) -> Option<String> {
        let uci: shakmaty::uci::UciMove = text.parse().ok()?;
        let mv = uci.to_move(&self.chess).ok()?;
        Some(shakmaty::san::SanPlus::from_move(self.chess.clone(), mv).to_string())
    }

    /// Piece placement as 64 entries, rank 8 first, file a first.
    pub fn squares(&self) -> Vec<Option<(char, bool)>> {
        let board = self.chess.board();
        let mut out = Vec::with_capacity(64);
        for rank in (0..8).rev() {
            for file in 0..8 {
                let square = shakmaty::Square::new(rank * 8 + file);
                out.push(board.piece_at(square).map(|piece| {
                    let letter = match piece.role {
                        shakmaty::Role::Pawn => 'p',
                        shakmaty::Role::Knight => 'n',
                        shakmaty::Role::Bishop => 'b',
                        shakmaty::Role::Rook => 'r',
                        shakmaty::Role::Queen => 'q',
                        shakmaty::Role::King => 'k',
                    };
                    (letter, piece.color == shakmaty::Color::White)
                }));
            }
        }
        out
    }
}
