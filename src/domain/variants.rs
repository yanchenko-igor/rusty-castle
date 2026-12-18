//! Chess variants with normative rules supplied by Shakmaty.
//!
//! Only variants with a complete, tested rule implementation are offered.
//! A name in this list is a support claim backed by the engine's rules, not a
//! menu entry: setup, legal moves, endings, and notation all come from the
//! same implementation.

use shakmaty::{
    CastlingMode, EnPassantMode, Position as _,
    fen::Fen,
    variant::{Variant, VariantPosition},
};

use crate::Error;

/// A variant this application can actually play.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VariantProfile {
    pub variant: Variant,
    /// Human-readable name.
    pub name: &'static str,
    /// Whether the variant uses pockets and drops.
    pub has_pockets: bool,
    /// Whether this is Chess960, a standard board with a shuffled setup.
    pub chess960: bool,
}

/// Every variant with a complete rule implementation.
pub const PROFILES: &[VariantProfile] = &[
    VariantProfile {
        variant: Variant::Chess,
        name: "Standard",
        has_pockets: false,
        chess960: false,
    },
    VariantProfile {
        variant: Variant::Chess,
        name: "Chess960",
        has_pockets: false,
        chess960: true,
    },
    VariantProfile {
        variant: Variant::Atomic,
        name: "Atomic",
        has_pockets: false,
        chess960: false,
    },
    VariantProfile {
        variant: Variant::Antichess,
        name: "Antichess",
        has_pockets: false,
        chess960: false,
    },
    VariantProfile {
        variant: Variant::KingOfTheHill,
        name: "King of the Hill",
        has_pockets: false,
        chess960: false,
    },
    VariantProfile {
        variant: Variant::ThreeCheck,
        name: "Three-check",
        has_pockets: false,
        chess960: false,
    },
    VariantProfile {
        variant: Variant::Crazyhouse,
        name: "Crazyhouse",
        has_pockets: true,
        chess960: false,
    },
    VariantProfile {
        variant: Variant::RacingKings,
        name: "Racing Kings",
        has_pockets: false,
        chess960: false,
    },
    VariantProfile {
        variant: Variant::Horde,
        name: "Horde",
        has_pockets: false,
        chess960: false,
    },
];

/// Looks up a profile by its UCI variant name or display name.
pub fn profile_for(name: &str) -> Option<&'static VariantProfile> {
    let lower = name.to_ascii_lowercase();
    PROFILES
        .iter()
        .find(|profile| profile.name.eq_ignore_ascii_case(name) || profile.variant.uci() == lower)
}

/// A position in a specific variant.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VariantPositionState {
    pub variant: Variant,
    pub position: VariantPosition,
}

impl VariantPositionState {
    /// The starting position of a variant.
    pub fn start(variant: Variant) -> Self {
        Self {
            variant,
            position: VariantPosition::new(variant),
        }
    }

    /// Parses a FEN in the context of a variant.
    pub fn from_fen(variant: Variant, text: &str) -> Result<Self, Error> {
        let fen: Fen = text
            .parse()
            .map_err(|_| Error::InvalidInput("malformed FEN".into()))?;
        let mode = CastlingMode::detect(fen.as_setup());
        let position = VariantPosition::from_setup(variant, fen.into_setup(), mode)
            .map_err(|_| Error::InvalidInput("illegal position for this variant".into()))?;
        Ok(Self { variant, position })
    }

    pub fn fen(&self) -> String {
        Fen::from_position(&self.position, EnPassantMode::Always).to_string()
    }

    /// Plays a UCI move, including drops such as `Q@f7`.
    pub fn play_uci(&self, text: &str) -> Result<Self, Error> {
        let uci: shakmaty::uci::UciMove = text
            .parse()
            .map_err(|_| Error::IllegalMove(text.to_owned()))?;
        let mv = uci
            .to_move(&self.position)
            .map_err(|_| Error::IllegalMove(text.to_owned()))?;
        let position = self
            .position
            .clone()
            .play(mv)
            .map_err(|_| Error::IllegalMove(text.to_owned()))?;
        Ok(Self {
            variant: self.variant,
            position,
        })
    }

    /// Whether the variant's ending condition has been reached.
    pub fn is_game_over(&self) -> bool {
        self.position.is_game_over()
    }

    /// Whether the piece on `from` may move to `to` in this variant.
    pub fn is_legal_move(&self, from: usize, to: usize) -> bool {
        let (Some(from), Some(to)) = (square(from), square(to)) else {
            return false;
        };
        self.position
            .legal_moves()
            .iter()
            .any(|mv| mv.from() == Some(from) && mv.to() == to)
    }

    /// Legal destination squares for the piece on `from`.
    pub fn legal_targets(&self, from: usize) -> Vec<usize> {
        let Some(from) = square(from) else {
            return Vec::new();
        };
        self.position
            .legal_moves()
            .iter()
            .filter(|mv| mv.from() == Some(from))
            .filter_map(|mv| index_of(mv.to()))
            .collect()
    }

    /// Whether moving `from` to `to` is a promotion in this variant.
    pub fn is_promotion(&self, from: usize, to: usize) -> bool {
        let (Some(from), Some(to)) = (square(from), square(to)) else {
            return false;
        };
        self.position.legal_moves().iter().any(|mv| {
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

    /// The result, when the variant's ending condition is met.
    pub fn outcome(&self) -> Option<String> {
        let outcome = self.position.outcome();
        if outcome.is_unknown() {
            None
        } else {
            Some(outcome.to_string())
        }
    }

    /// Pieces held in hand, for variants with pockets.
    pub fn pockets(&self) -> Option<Vec<(char, bool, u8)>> {
        let pockets = self.position.pockets()?;
        let mut out = Vec::new();
        for (color, pocket) in pockets.zip_color() {
            let white = color == shakmaty::Color::White;
            for (role, count) in pocket.zip_role() {
                if count == 0 {
                    continue;
                }
                let letter = match role {
                    shakmaty::Role::Pawn => 'p',
                    shakmaty::Role::Knight => 'n',
                    shakmaty::Role::Bishop => 'b',
                    shakmaty::Role::Rook => 'r',
                    shakmaty::Role::Queen => 'q',
                    shakmaty::Role::King => 'k',
                };
                out.push((letter, white, count));
            }
        }
        Some(out)
    }

    /// Piece placement as 64 entries, rank 8 first, file a first.
    pub fn squares(&self) -> Vec<Option<(char, bool)>> {
        let board = self.position.board();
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
