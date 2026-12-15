//! Engine analysis: score, depth, and principal variations.
//!
//! Parses UCI `info` lines and CECP thinking output into a structured form.
//! Analysis is always bound to the position it was requested for.

use std::time::Duration;

use crate::Error;

/// One principal variation reported by an engine.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Variation {
    pub multipv: usize,
    pub depth: u32,
    pub score: Score,
    pub moves: Vec<String>,
}

/// An engine evaluation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Score {
    /// Centipawns from the side to move's perspective.
    Centipawns(i32),
    /// A forced mate in this many moves (negative means being mated).
    Mate(i32),
}

impl Score {
    /// Converts to centipawns for comparison, saturating mate scores.
    pub fn centipawns(self) -> i32 {
        match self {
            Self::Centipawns(value) => value,
            Self::Mate(moves) if moves > 0 => 30_000 - moves,
            Self::Mate(moves) => -30_000 - moves,
        }
    }
}

/// Accumulated analysis for one position.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Analysis {
    pub depth: u32,
    pub variations: Vec<Variation>,
    pub nodes: Option<u64>,
    pub time: Option<Duration>,
}

impl Analysis {
    /// The best line, if any.
    pub fn best(&self) -> Option<&Variation> {
        self.variations.first()
    }

    /// Whether any evaluation has been recorded.
    pub fn is_empty(&self) -> bool {
        self.variations.is_empty()
    }
}

/// Parses one UCI `info` line, returning a variation when it carries a score.
pub fn parse_uci_info(line: &str) -> Option<Variation> {
    parse_uci_info_full(line).map(|(variation, _, _)| variation)
}

/// Parses a UCI `info` line into a variation plus node and time counters.
pub fn parse_uci_info_full(line: &str) -> Option<(Variation, Option<u64>, Option<Duration>)> {
    let rest = line.strip_prefix("info ")?;
    let mut depth = 0u32;
    let mut multipv = 1usize;
    let mut score = None;
    let mut moves = Vec::new();
    let mut nodes: Option<u64> = None;
    let mut time: Option<Duration> = None;

    let mut tokens = rest.split_whitespace().peekable();
    while let Some(token) = tokens.next() {
        match token {
            "depth" => {
                if let Some(value) = tokens.next().and_then(|value| value.parse().ok()) {
                    depth = value;
                }
            }
            "multipv" => {
                if let Some(value) = tokens.next().and_then(|value| value.parse().ok()) {
                    multipv = value;
                }
            }
            "nodes" => {
                nodes = tokens.next().and_then(|value| value.parse().ok());
            }
            "time" => {
                time = tokens
                    .next()
                    .and_then(|value| value.parse::<u64>().ok())
                    .map(Duration::from_millis);
            }
            "score" => {
                let kind = tokens.next()?;
                let value: i32 = tokens.next()?.parse().ok()?;
                score = Some(match kind {
                    "cp" => Score::Centipawns(value),
                    "mate" => Score::Mate(value),
                    _ => return None,
                });
            }
            "pv" => {
                moves = tokens.by_ref().map(str::to_owned).collect();
                break;
            }
            _ => {}
        }
    }

    let score = score?;
    Some((
        Variation {
            multipv,
            depth,
            score,
            moves,
        },
        nodes,
        time,
    ))
}

/// Parses a CECP thinking line such as `3 12 45 120 e2e4 e7e5`.
pub fn parse_cecp_thinking(line: &str) -> Option<Variation> {
    let mut tokens = line.split_whitespace();
    let depth: u32 = tokens.next()?.parse().ok()?;
    let _time: u64 = tokens.next()?.parse().ok()?;
    let score: i32 = tokens.next()?.parse().ok()?;
    let _nodes: u64 = tokens.next()?.parse().ok()?;
    let moves: Vec<String> = tokens.map(str::to_owned).collect();
    if moves.is_empty() {
        return None;
    }
    Some(Variation {
        multipv: 1,
        depth,
        score: Score::Centipawns(score),
        moves,
    })
}

/// Merges a variation into an analysis, keeping the deepest line per index.
pub fn merge(analysis: &mut Analysis, variation: Variation) {
    analysis.depth = analysis.depth.max(variation.depth);
    let index = variation.multipv.saturating_sub(1);
    if index < analysis.variations.len() {
        if variation.depth >= analysis.variations[index].depth {
            analysis.variations[index] = variation;
        }
    } else {
        while analysis.variations.len() < index {
            analysis.variations.push(Variation {
                multipv: analysis.variations.len() + 1,
                depth: 0,
                score: Score::Centipawns(0),
                moves: Vec::new(),
            });
        }
        analysis.variations.push(variation);
    }
    analysis
        .variations
        .sort_by_key(|variation| variation.multipv);
}

/// Formats a score for display.
pub fn format_score(score: Score) -> String {
    match score {
        Score::Centipawns(value) => format!("{:+.2}", value as f64 / 100.0),
        Score::Mate(moves) if moves > 0 => format!("M{moves}"),
        Score::Mate(moves) => format!("-M{}", moves.abs()),
    }
}

/// Rejects analysis requested for a position other than the current one.
pub fn ensure_bound(expected_fen: &str, actual_fen: &str) -> Result<(), Error> {
    if expected_fen == actual_fen {
        Ok(())
    } else {
        Err(Error::InvalidInput(
            "analysis belongs to a different position".into(),
        ))
    }
}
