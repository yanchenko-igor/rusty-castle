//! Game review: the engine's verdict on every move of a game.
//!
//! Analysing one position answers "what is best here". Review answers the
//! question a player actually asks: "how good was the move I played". Each ply
//! is evaluated from the side that made the move, and the move is graded by how
//! much it gave away compared with the engine's own suggestion.
//!
//! The grades follow the categories players know from chess.com, so a reviewed
//! game reads the same way as a game analysed on that site.

use super::Session;
use crate::application::analysis::Score;

/// How good a move was, using the familiar review categories.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MoveQuality {
    /// The only move that keeps the position.
    Forced,
    /// The engine's first choice.
    Best,
    /// A very strong alternative, nearly as good as the best move.
    Excellent,
    /// Sound, but gives away a little.
    Good,
    /// A dubious move that gives away a noticeable amount.
    Inaccuracy,
    /// A clear error that changes the assessment.
    Mistake,
    /// A losing error.
    Blunder,
}

impl MoveQuality {
    /// The short mark shown next to a move.
    pub fn symbol(self) -> &'static str {
        match self {
            Self::Best => "★",
            Self::Excellent => "!",
            Self::Good => "✓",
            Self::Forced => "→",
            Self::Inaccuracy => "?!",
            Self::Mistake => "?",
            Self::Blunder => "??",
        }
    }

    /// The category name, for tooltips and summaries.
    pub fn name(self) -> &'static str {
        match self {
            Self::Best => "best",
            Self::Excellent => "excellent",
            Self::Good => "good",
            Self::Forced => "forced",
            Self::Inaccuracy => "inaccuracy",
            Self::Mistake => "mistake",
            Self::Blunder => "blunder",
        }
    }

    /// The category name with a leading capital, for tables.
    pub fn title(self) -> &'static str {
        match self {
            Self::Best => "Best",
            Self::Excellent => "Excellent",
            Self::Good => "Good",
            Self::Forced => "Forced",
            Self::Inaccuracy => "Inaccuracy",
            Self::Mistake => "Mistake",
            Self::Blunder => "Blunder",
        }
    }

    /// The colour of the badge drawn on the board, as chess.com does.
    ///
    /// Returns red, green and blue in the 0..=1 range Cairo expects.
    pub fn color(self) -> (f64, f64, f64) {
        match self {
            Self::Best => (0.35, 0.70, 0.42),
            Self::Excellent => (0.31, 0.65, 0.53),
            Self::Good => (0.58, 0.65, 0.43),
            Self::Forced => (0.55, 0.58, 0.62),
            Self::Inaccuracy => (0.95, 0.76, 0.29),
            Self::Mistake => (0.91, 0.58, 0.24),
            Self::Blunder => (0.84, 0.33, 0.29),
        }
    }

    /// Whether the grade warns the player about a move.
    pub fn is_problem(self) -> bool {
        matches!(self, Self::Inaccuracy | Self::Mistake | Self::Blunder)
    }
}

/// The review categories in table order.
pub const CATEGORIES: [MoveQuality; 7] = [
    MoveQuality::Best,
    MoveQuality::Excellent,
    MoveQuality::Good,
    MoveQuality::Forced,
    MoveQuality::Inaccuracy,
    MoveQuality::Mistake,
    MoveQuality::Blunder,
];

/// How many moves of each grade one side played.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SideSummary {
    pub best: usize,
    pub excellent: usize,
    pub good: usize,
    pub forced: usize,
    pub inaccuracy: usize,
    pub mistake: usize,
    pub blunder: usize,
}

impl SideSummary {
    /// The count for one grade.
    pub fn count(&self, quality: MoveQuality) -> usize {
        match quality {
            MoveQuality::Best => self.best,
            MoveQuality::Excellent => self.excellent,
            MoveQuality::Good => self.good,
            MoveQuality::Forced => self.forced,
            MoveQuality::Inaccuracy => self.inaccuracy,
            MoveQuality::Mistake => self.mistake,
            MoveQuality::Blunder => self.blunder,
        }
    }

    /// The number of moves graded for this side.
    pub fn total(&self) -> usize {
        self.best
            + self.excellent
            + self.good
            + self.forced
            + self.inaccuracy
            + self.mistake
            + self.blunder
    }

    fn add(&mut self, quality: MoveQuality) {
        match quality {
            MoveQuality::Best => self.best += 1,
            MoveQuality::Excellent => self.excellent += 1,
            MoveQuality::Good => self.good += 1,
            MoveQuality::Forced => self.forced += 1,
            MoveQuality::Inaccuracy => self.inaccuracy += 1,
            MoveQuality::Mistake => self.mistake += 1,
            MoveQuality::Blunder => self.blunder += 1,
        }
    }
}

/// The verdict on one ply.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Verdict {
    /// The ply, counting from 1 for the first move.
    pub ply: usize,
    /// The move as played, in UCI.
    pub played: String,
    /// The engine's preference in the position before the move, in UCI.
    pub best: Option<String>,
    /// Centipawns for the mover before the move.
    pub before: i32,
    /// Centipawns for the mover after the move, when it was measured.
    pub after: Option<i32>,
    /// The grade.
    pub quality: MoveQuality,
    /// Centipawns given away.
    pub loss: i32,
}

/// A reviewed game: one verdict per ply, keyed by ply.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Review {
    verdicts: Vec<Verdict>,
    /// Scores per position, 0 being the start position.
    scores: Vec<Option<Score>>,
    /// The engine's preferred move per position, 0 being the start position.
    bests: Vec<Option<String>>,
}

/// Centipawn loss within which a different move counts as equally best.
const EQUAL_LIMIT: i32 = 20;
/// Centipawn loss that makes a move an inaccuracy.
const INACCURACY_LIMIT: i32 = 50;
/// Centipawn loss that makes a move a mistake.
const MISTAKE_LIMIT: i32 = 100;
/// Centipawn loss that makes a move a blunder.
const BLUNDER_LIMIT: i32 = 300;

/// The destination square of a UCI move, as a board index (0 = a8, 63 = h1).
///
/// A promotion is written `e7e8q`; only the destination square matters for
/// placing a badge.
pub fn destination_index(uci: &str) -> Option<usize> {
    let bytes = uci.as_bytes();
    if bytes.len() < 4 {
        return None;
    }
    let file = bytes[2].checked_sub(b'a')?;
    let rank = bytes[3].checked_sub(b'1')?;
    if file > 7 || rank > 7 {
        return None;
    }
    Some((7 - rank) as usize * 8 + file as usize)
}

/// The grade badge to draw for the position the session is showing.
///
/// The live end of the game counts as the ply of its last move, so the final
/// move keeps its badge when the user steps forward to the end; the start
/// position has no badge.
pub fn badge_for(session: &Session, review: &Review) -> Option<(usize, MoveQuality)> {
    let ply = session.inspected_index().unwrap_or(session.history().len());
    let verdict = review.get(ply)?;
    let square = destination_index(&verdict.played)?;
    Some((square, verdict.quality))
}

impl Review {
    pub fn new() -> Self {
        Self::default()
    }

    /// Builds a review from per-position scores, doing the grading.
    ///
    /// `moves` are `(san, uci)` in playing order; `scores` and `bests` are
    /// indexed like the positions they describe, so `scores[i]` evaluates the
    /// position before move `i` and `scores[i + 1]` the one after it.
    pub fn from_scores(
        moves: &[(String, String)],
        scores: &[Option<Score>],
        bests: &[Option<String>],
    ) -> Self {
        let mut review = Self {
            verdicts: Vec::new(),
            scores: scores.to_vec(),
            bests: bests.to_vec(),
        };
        for (index, (_, uci)) in moves.iter().enumerate() {
            let ply = index + 1;
            let Some(before) = scores.get(index).copied().flatten() else {
                continue;
            };
            let best_before = bests.get(index).cloned().flatten();
            // The score after the move is seen from the other side, so the
            // mover's own result is the negated value.
            let after = scores
                .get(index + 1)
                .copied()
                .flatten()
                .map(|score| -score.centipawns());
            let (quality, loss) = judge(uci, best_before.as_deref(), before, after);
            review.verdicts.push(Verdict {
                ply,
                played: uci.clone(),
                best: best_before,
                before: before.centipawns(),
                after,
                quality,
                loss,
            });
        }
        review
    }

    pub fn verdicts(&self) -> &[Verdict] {
        &self.verdicts
    }

    /// The per-position scores, 0 being the start position.
    ///
    /// Exposed so a store can persist the engine data without duplicating the
    /// grading rules.
    pub fn scores(&self) -> &[Option<Score>] {
        &self.scores
    }

    /// The engine's preferred move per position, 0 being the start position.
    pub fn bests(&self) -> &[Option<String>] {
        &self.bests
    }

    pub fn is_empty(&self) -> bool {
        self.verdicts.is_empty()
    }

    pub fn reset(&mut self) {
        self.verdicts.clear();
        self.scores.clear();
        self.bests.clear();
    }

    /// Encodes the engine data for storage in a PGN tag.
    ///
    /// Only the per-position scores and best moves are stored; the grades are
    /// recomputed from them on the way back in, so the grading rules stay in
    /// one place. The value contains no quotes, which keeps it a valid PGN tag.
    pub fn to_pgn_tag(&self) -> String {
        let scores = self
            .scores
            .iter()
            .map(|score| match score {
                None => "-".to_owned(),
                Some(Score::Centipawns(value)) => format!("c{value}"),
                Some(Score::Mate(value)) => format!("m{value}"),
            })
            .collect::<Vec<_>>()
            .join(",");
        let bests = self
            .bests
            .iter()
            // A malformed engine token must not write a quote, comma or pipe
            // into the tag and corrupt the PGN file.
            .map(|best| {
                best.as_deref()
                    .filter(|best| best.chars().all(|c| c.is_ascii_alphanumeric()))
                    .unwrap_or("-")
            })
            .collect::<Vec<_>>()
            .join(",");
        format!("v1|{scores}|{bests}")
    }

    /// Reads a review written by [`Review::to_pgn_tag`].
    ///
    /// `moves` are the game's moves as `(san, uci)`; the grades are rebuilt
    /// against them. A malformed tag yields `None` rather than making the whole
    /// history unreadable.
    pub fn from_pgn_tag(tag: &str, moves: &[(String, String)]) -> Option<Self> {
        let rest = tag.strip_prefix("v1|")?;
        let (scores, bests) = rest.split_once('|')?;
        let scores: Vec<Option<Score>> = if scores.is_empty() {
            Vec::new()
        } else {
            scores
                .split(',')
                .map(parse_score_tag)
                .collect::<Option<Vec<_>>>()?
        };
        let bests: Vec<Option<String>> = if bests.is_empty() {
            Vec::new()
        } else {
            bests
                .split(',')
                .map(|token| (token != "-").then(|| token.to_owned()))
                .collect()
        };
        if scores.len() != bests.len() {
            return None;
        }
        Some(Self::from_scores(moves, &scores, &bests))
    }

    /// The verdict for a ply (1 is the first move).
    pub fn get(&self, ply: usize) -> Option<&Verdict> {
        self.verdicts.iter().find(|verdict| verdict.ply == ply)
    }

    /// The grade of a ply, for an indicator next to a move.
    pub fn quality(&self, ply: usize) -> Option<MoveQuality> {
        self.get(ply).map(|verdict| verdict.quality)
    }

    /// The score after a ply, in centipawns for white.
    ///
    /// Ply 0 is the start position and ply `n` is after move `n`. Used to plot
    /// the evaluation across a whole game.
    pub fn evaluation(&self, ply: usize) -> Option<i32> {
        let score = self.scores.get(ply).copied().flatten()?;
        // Scores are for the side to move; white is to move on even plies.
        Some(if ply.is_multiple_of(2) {
            score.centipawns()
        } else {
            -score.centipawns()
        })
    }

    /// Every evaluation, ply by ply, for the graph.
    pub fn evaluations(&self) -> Vec<Option<i32>> {
        (0..self.scores.len())
            .map(|ply| self.evaluation(ply))
            .collect()
    }

    /// Counts per side, in the order `(White, Black)`.
    ///
    /// `white_moves_first` says which side owns ply 1; false is needed for a
    /// game that starts from a position with Black to move.
    pub fn sides(&self, white_moves_first: bool) -> (SideSummary, SideSummary) {
        let mut white = SideSummary::default();
        let mut black = SideSummary::default();
        for verdict in &self.verdicts {
            let white_moved = (verdict.ply % 2 == 1) == white_moves_first;
            if white_moved {
                white.add(verdict.quality);
            } else {
                black.add(verdict.quality);
            }
        }
        (white, black)
    }
}

/// Parses one score token of a stored review: `-`, `c<centipawns>` or
/// `m<mate in moves>`.
fn parse_score_tag(token: &str) -> Option<Option<Score>> {
    if token == "-" {
        return Some(None);
    }
    if let Some(value) = token.strip_prefix('c') {
        return value
            .parse()
            .ok()
            .map(|value| Some(Score::Centipawns(value)));
    }
    if let Some(value) = token.strip_prefix('m') {
        return value.parse().ok().map(|value| Some(Score::Mate(value)));
    }
    None
}

/// Grades one move from the scores around it.
///
/// The scores are [`Score`]s, so a mate is known by kind rather than by the
/// saturated centipawn value: a move that gives up a forced mate or walks into
/// one is a blunder no matter how the numbers compare.
fn judge(
    played: &str,
    best: Option<&str>,
    before: Score,
    after: Option<i32>,
) -> (MoveQuality, i32) {
    let matches_best = best == Some(played);
    let Some(after) = after else {
        // The position after the move was not measured; grade only on the
        // exact match, which is known without it.
        return if matches_best {
            (MoveQuality::Best, 0)
        } else {
            (MoveQuality::Good, 0)
        };
    };

    // Loss is measured for the mover: how much better it looked before the
    // move than after it. A move that improves the position loses nothing.
    let loss = (before.centipawns() - after).max(0);

    if matches_best {
        return (MoveQuality::Best, loss);
    }
    if matches!(before, Score::Mate(moves) if moves > 0) && !is_mate_for_mover(after) {
        // A forced win was on the board and the move let it go.
        return (MoveQuality::Blunder, loss);
    }
    if after <= -30_000 {
        // The mover is now being mated.
        return (MoveQuality::Blunder, loss);
    }
    if loss <= EQUAL_LIMIT {
        return (MoveQuality::Excellent, loss);
    }
    if loss < INACCURACY_LIMIT {
        return (MoveQuality::Good, loss);
    }
    if loss < MISTAKE_LIMIT {
        return (MoveQuality::Inaccuracy, loss);
    }
    if loss < BLUNDER_LIMIT {
        return (MoveQuality::Mistake, loss);
    }
    (MoveQuality::Blunder, loss)
}

/// Whether the mover still has a forced mate after the move.
fn is_mate_for_mover(after: i32) -> bool {
    after >= 25_000
}
