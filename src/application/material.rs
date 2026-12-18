//! Captured pieces and material balance for the position on the board.
//!
//! Captures are reconstructed from the stored positions: a piece that vanishes
//! between two consecutive positions was taken. Working from positions rather
//! than from SAN means en passant and promotions need no special cases.

use std::collections::BTreeMap;

use super::Session;
use crate::domain::Position;

/// What each side has captured in the position being shown.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Captured {
    /// Black pieces taken by White, ordered from least to most valuable.
    pub white: Vec<char>,
    /// White pieces taken by Black, ordered from least to most valuable.
    pub black: Vec<char>,
    /// Material lead in pawns: positive favours White, negative Black.
    ///
    /// This comes from the board values relative to the starting position, so
    /// a promotion counts even when no piece was captured.
    pub lead: i32,
}

impl Captured {
    /// White's lead, when White is ahead.
    pub fn white_lead(&self) -> Option<i32> {
        (self.lead > 0).then_some(self.lead)
    }

    /// Black's lead, when Black is ahead.
    pub fn black_lead(&self) -> Option<i32> {
        (self.lead < 0).then_some(-self.lead)
    }
}

/// The point value of a piece letter. Kings are not counted.
pub fn piece_value(letter: char) -> i32 {
    match letter {
        'p' => 1,
        'n' | 'b' => 3,
        'r' => 5,
        'q' => 9,
        _ => 0,
    }
}

/// The captures and material lead for the position the session is showing.
pub fn captured(session: &Session) -> Captured {
    let ply = session.inspected_index().unwrap_or(session.history().len());
    let positions = capture_positions(session, ply);

    let mut white = Vec::new();
    let mut black = Vec::new();
    for pair in positions.windows(2) {
        let (before, after) = (&pair[0], &pair[1]);
        let white_moved = before.white_to_move();
        // Only the opponent can lose pieces on a move; the mover's own count
        // changes only through promotion, never through capture.
        let victim_white = !white_moved;
        let before_counts = piece_counts(&before.squares(), victim_white);
        let after_counts = piece_counts(&after.squares(), victim_white);
        for (letter, before_count) in before_counts {
            let lost =
                before_count.saturating_sub(after_counts.get(&letter).copied().unwrap_or_default());
            for _ in 0..lost {
                if white_moved {
                    white.push(letter);
                } else {
                    black.push(letter);
                }
            }
        }
    }
    sort_captured(&mut white);
    sort_captured(&mut black);

    let lead = match (positions.first(), positions.last()) {
        (Some(start), Some(current)) => {
            let (start_white, start_black) = board_values(start);
            let (now_white, now_black) = board_values(current);
            (now_white - start_white) - (now_black - start_black)
        }
        _ => 0,
    };

    Captured { white, black, lead }
}

/// The positions up to `ply`, recovering them from SAN when the session holds
/// external/tournament history whose records all point at the final position.
fn capture_positions(session: &Session, ply: usize) -> Vec<Position> {
    let stored: Vec<Position> = (0..=ply)
        .filter_map(|index| session.position_at(index).cloned())
        .collect();
    if stored.len() <= 1 {
        return stored;
    }
    // External/tournament streaming records every ply with the final position
    // while position 0 keeps the real start. A normal game never repeats a
    // position after a legal move, so this shape means the records are stale.
    let final_position = stored.last().expect("not empty");
    if !stored[1..]
        .iter()
        .all(|position| position == final_position)
    {
        return stored;
    }

    let sans: Vec<&str> = session
        .history()
        .iter()
        .take(ply)
        .map(|record| record.san.as_str())
        .collect();
    let mut starts = vec![Position::default()];
    if let Some(fen) = session.start_fen()
        && let Ok(position) = Position::from_fen(&fen)
    {
        starts.push(position);
    }
    for start in starts {
        let mut current = start;
        let mut positions = vec![current.clone()];
        let mut replayed = true;
        for san in &sans {
            match current.play_san(san) {
                Ok(next) => {
                    current = next;
                    positions.push(current.clone());
                }
                Err(_) => {
                    replayed = false;
                    break;
                }
            }
        }
        if replayed {
            return positions;
        }
    }
    stored
}

fn piece_counts(squares: &[Option<(char, bool)>], white: bool) -> BTreeMap<char, usize> {
    let mut counts = BTreeMap::new();
    for (letter, is_white) in squares.iter().flatten() {
        if *is_white == white {
            *counts.entry(*letter).or_insert(0) += 1;
        }
    }
    counts
}

fn board_values(position: &Position) -> (i32, i32) {
    let mut white = 0;
    let mut black = 0;
    for (letter, is_white) in position.squares().iter().flatten() {
        let value = piece_value(*letter);
        if *is_white {
            white += value;
        } else {
            black += value;
        }
    }
    (white, black)
}

fn sort_captured(pieces: &mut [char]) {
    pieces.sort_by_key(|letter| (piece_value(*letter), *letter));
}
