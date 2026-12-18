//! Game state and rules: independent of GTK and I/O.
//!
//! Shakmaty is the ordinary-chess rule authority. Its types stay behind this
//! boundary so the application and presentation do not depend on its API.

pub mod variants;

use shakmaty::{CastlingMode, Chess, EnPassantMode, FromSetup, Position as _, fen::Fen, san::San};

use crate::Error;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Position {
    pub(crate) chess: Chess,
    /// Pending authoring edits that may not yet be a playable position.
    pub(crate) setup: Option<shakmaty::Setup>,
}

impl Position {
    pub fn fen(&self) -> String {
        match &self.setup {
            Some(setup) => match Fen::try_from_setup(setup.clone()) {
                Ok(fen) => fen.to_string(),
                Err(error) => error.ignore().to_string(),
            },
            None => {
                let fen = Fen::from_position(&self.chess, EnPassantMode::Always).to_string();
                if self.chess.castles().mode().is_chess960() {
                    // Shredder-FEN castling letters keep the Chess960 mode
                    // detectable after a round trip through a FEN.
                    let castling = shredder_castling(&self.chess);
                    let mut fields = fen.split_whitespace();
                    let board = fields.next().unwrap_or_default();
                    let turn = fields.next().unwrap_or_default();
                    let _old_castling = fields.next();
                    let ep = fields.next().unwrap_or("-");
                    let half = fields.next().unwrap_or("0");
                    let full = fields.next().unwrap_or("1");
                    format!("{board} {turn} {castling} {ep} {half} {full}")
                } else {
                    fen
                }
            }
        }
    }

    /// A Chess960 starting position using Sharnagl's index.
    ///
    /// The position is ordinary chess with a shuffled back rank and
    /// Chess960-style castling rights.
    pub fn chess960_start(index: u32) -> Self {
        let board = shakmaty::Board::chess960(index % 960);
        let setup = shakmaty::Setup {
            board: board.clone(),
            castling_rights: board.rooks(),
            ..shakmaty::Setup::empty()
        };
        let chess = Chess::from_setup(setup, CastlingMode::Chess960)
            .expect("a generated Chess960 start is legal");
        Self { chess, setup: None }
    }

    /// Whether this position uses Chess960 castling rules.
    pub fn is_chess960(&self) -> bool {
        self.setup.is_none() && self.chess.castles().mode().is_chess960()
    }

    pub fn from_fen(text: &str) -> Result<Self, Error> {
        let fen: Fen = text
            .parse()
            .map_err(|_| Error::InvalidInput("malformed FEN".into()))?;
        let mode = CastlingMode::detect(fen.as_setup());
        match fen.clone().into_position(mode) {
            Ok(chess) => Ok(Self { chess, setup: None }),
            // Authoring positions may be incomplete (no kings yet). Keep the
            // raw setup; playability is checked when a move is attempted.
            Err(_) => Ok(Self {
                chess: Chess::default(),
                setup: Some(fen.into_setup()),
            }),
        }
    }

    /// Sets or clears the piece on a board index (0 = a8, 63 = h1).
    ///
    /// Editing is permissive: it does not require the result to be a legal
    /// game position, matching the authoring contract. The edited position is
    /// re-validated when it is used to play moves.
    pub fn with_piece(&self, index: usize, piece: Option<(char, bool)>) -> Result<Self, Error> {
        let square = square(index).ok_or_else(|| Error::InvalidInput("bad square".into()))?;
        // Start from any pending edits, not the last playable position.
        let mut setup = self
            .setup
            .clone()
            .unwrap_or_else(|| self.chess.to_setup(EnPassantMode::Always));
        match piece {
            Some((letter, white)) => {
                let role = match letter.to_ascii_lowercase() {
                    'p' => shakmaty::Role::Pawn,
                    'n' => shakmaty::Role::Knight,
                    'b' => shakmaty::Role::Bishop,
                    'r' => shakmaty::Role::Rook,
                    'q' => shakmaty::Role::Queen,
                    'k' => shakmaty::Role::King,
                    _ => return Err(Error::InvalidInput(format!("unknown piece {letter}"))),
                };
                let color = if white {
                    shakmaty::Color::White
                } else {
                    shakmaty::Color::Black
                };
                setup
                    .board
                    .set_piece_at(square, shakmaty::Piece { color, role });
            }
            None => {
                setup.board.discard_piece_at(square);
            }
        }
        // Authoring positions may be incomplete (no kings yet). Keep the raw
        // setup and only require playability when a move is attempted.
        Ok(Self {
            chess: self.chess.clone(),
            setup: Some(setup),
        })
    }

    /// Flips the side to move.
    pub fn with_turn(&self, white: bool) -> Result<Self, Error> {
        let mut setup = self
            .setup
            .clone()
            .unwrap_or_else(|| self.chess.to_setup(EnPassantMode::Always));
        setup.turn = if white {
            shakmaty::Color::White
        } else {
            shakmaty::Color::Black
        };
        Ok(Self {
            chess: self.chess.clone(),
            setup: Some(setup),
        })
    }

    /// Whether it is white's turn.
    pub fn white_to_move(&self) -> bool {
        match &self.setup {
            Some(setup) => setup.turn == shakmaty::Color::White,
            None => self.chess.turn() == shakmaty::Color::White,
        }
    }

    /// Whether the position is terminal: checkmate, stalemate, or a draw.
    pub fn is_game_over(&self) -> bool {
        match self.playable() {
            Ok(chess) => chess.is_game_over(),
            Err(_) => false,
        }
    }

    /// The game result as PGN text (`1-0`, `0-1`, `1/2-1/2`), when terminal.
    pub fn outcome(&self) -> Option<String> {
        let chess = self.playable().ok()?;
        let outcome = chess.outcome();
        if outcome.is_unknown() {
            None
        } else {
            Some(outcome.to_string())
        }
    }

    /// The playable position, validating any pending edits.
    fn playable(&self) -> Result<Chess, Error> {
        match &self.setup {
            Some(setup) => Chess::from_setup(setup.clone(), CastlingMode::Standard)
                .map_err(|_| Error::InvalidInput("position is not playable".into())),
            None => Ok(self.chess.clone()),
        }
    }

    pub fn play_uci(&self, text: &str) -> Result<Self, Error> {
        let chess = self.playable()?;
        let uci: shakmaty::uci::UciMove = text
            .parse()
            .map_err(|_| Error::IllegalMove(text.to_owned()))?;
        let next = chess
            .clone()
            .play(
                uci.to_move(&chess)
                    .map_err(|_| Error::IllegalMove(text.to_owned()))?,
            )
            .map_err(|_| Error::IllegalMove(text.to_owned()))?;
        Ok(Self {
            chess: next,
            setup: None,
        })
    }

    pub fn play_san(&self, text: &str) -> Result<Self, Error> {
        let chess = self.playable()?;
        let san: San = text
            .parse()
            .map_err(|_| Error::IllegalMove(text.to_owned()))?;
        let next = chess
            .clone()
            .play(
                san.to_move(&chess)
                    .map_err(|_| Error::IllegalMove(text.to_owned()))?,
            )
            .map_err(|_| Error::IllegalMove(text.to_owned()))?;
        Ok(Self {
            chess: next,
            setup: None,
        })
    }

    /// SAN for a move entered as UCI, when it is legal.
    pub fn san_for(&self, text: &str) -> Option<String> {
        let chess = self.playable().ok()?;
        let uci: shakmaty::uci::UciMove = text.parse().ok()?;
        let mv = uci.to_move(&chess).ok()?;
        Some(shakmaty::san::SanPlus::from_move(chess, mv).to_string())
    }

    /// UCI text for a SAN move, when it is legal here.
    ///
    /// This is the inverse of [`Position::san_for`], so recorded SAN games can
    /// be replayed and compared against engine output, which is always UCI.
    pub fn uci_for(&self, text: &str) -> Option<String> {
        let chess = self.playable().ok()?;
        let san: San = text.parse().ok()?;
        let mv = san.to_move(&chess).ok()?;
        let mode = chess.castles().mode();
        Some(shakmaty::uci::UciMove::from_move(mv, mode).to_string())
    }

    /// Piece placement as 64 entries, rank 8 first, file a first.
    ///
    /// Index 0 is a8, index 63 is h1 — the order the board is drawn in.
    pub fn squares(&self) -> Vec<Option<(char, bool)>> {
        let mut out = Vec::with_capacity(64);
        let board = self
            .setup
            .as_ref()
            .map(|setup| setup.board.clone())
            .unwrap_or_else(|| self.chess.board().clone());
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
        let Ok(chess) = self.playable() else {
            return false;
        };
        chess
            .legal_moves()
            .iter()
            .any(|mv| mv.from() == Some(from) && mv.to() == to)
    }

    /// Whether moving `from` to `to` is a pawn promotion.
    pub fn is_promotion(&self, from: usize, to: usize) -> bool {
        let (Some(from), Some(to)) = (square(from), square(to)) else {
            return false;
        };
        let Ok(chess) = self.playable() else {
            return false;
        };
        chess.legal_moves().iter().any(|mv| {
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
        let Ok(chess) = self.playable() else {
            return Vec::new();
        };
        chess
            .legal_moves()
            .iter()
            .filter(|mv| mv.from() == Some(from))
            .filter_map(|mv| index_of(mv.to()))
            .collect()
    }
}

/// Writes castling rights as Shredder-FEN rook-file letters.
fn shredder_castling(chess: &Chess) -> String {
    use shakmaty::Position as _;

    let mut out = String::new();
    let rights = chess.castles().castling_rights();
    for color in [shakmaty::Color::White, shakmaty::Color::Black] {
        for rook in (rights & color.backrank()).into_iter().rev() {
            let file = rook.file().char();
            out.push(if color == shakmaty::Color::White {
                file.to_ascii_uppercase()
            } else {
                file
            });
        }
    }
    if out.is_empty() { "-".to_owned() } else { out }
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
