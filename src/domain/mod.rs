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
    ///
    /// Index 0 is a8, index 63 is h1 — the order the board is drawn in.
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

    /// Whether the piece on `from` may move to `to` at all.
    pub fn is_legal_move(&self, from: usize, to: usize) -> bool {
        let (Some(from), Some(to)) = (square(from), square(to)) else {
            return false;
        };
        self.chess
            .legal_moves()
            .iter()
            .any(|mv| mv.from() == Some(from) && mv.to() == to)
    }

    /// Whether moving `from` to `to` is a pawn promotion.
    pub fn is_promotion(&self, from: usize, to: usize) -> bool {
        let (Some(from), Some(to)) = (square(from), square(to)) else {
            return false;
        };
        self.chess.legal_moves().iter().any(|mv| {
            mv.from() == Some(from)
                && mv.to() == to
                && matches!(
                    mv,
                    shakmaty::Move::Normal {
                        promotion: Some(_),
                        ..
                    }
                )
        })
    }

    /// Legal destination squares for the piece on `from`.
    pub fn legal_targets(&self, from: usize) -> Vec<usize> {
        let Some(from) = square(from) else {
            return Vec::new();
        };
        self.chess
            .legal_moves()
            .iter()
            .filter(|mv| mv.from() == Some(from))
            .filter_map(|mv| index_of(mv.to()))
            .collect()
    }
}

/// Converts a board index (0 = a8, 63 = h1) to a shakmaty square.
fn square(index: usize) -> Option<shakmaty::Square> {
    if index >= 64 {
        return None;
    }
    let rank = 7 - (index / 8);
    let file = index % 8;
    Some(shakmaty::Square::new((rank * 8 + file) as u32))
}

/// Converts a shakmaty square to a board index (0 = a8, 63 = h1).
fn index_of(square: shakmaty::Square) -> Option<usize> {
    let raw = usize::from(square);
    let rank = raw / 8;
    let file = raw % 8;
    Some((7 - rank) * 8 + file)
}
