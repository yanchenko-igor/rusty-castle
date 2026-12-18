//! Game history: every game played, kept for review.
//!
//! This is not tournament-specific. A game is recorded when it ends, whether
//! it was played locally, against an engine, or inside a tournament. The live
//! data is persisted by [`crate::adapters::history_store`]; PGN remains the
//! import/export format for files.

use crate::{
    Error,
    adapters::pgn::{Game, parse_pgn, write_pgn},
    application::clock::RecordedClock,
    application::review::Review,
    domain::Position,
};

/// The PGN tag that carries a game's review.
///
/// The value is written by [`Review::to_pgn_tag`]. It is safe inside a tag:
/// only letters, digits, commas, dashes and pipes.
const REVIEW_TAG: &str = "X-Review";

/// One finished game in the history.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HistoryEntry {
    /// Where the game came from: `local`, `engine`, or a tournament name.
    pub source: String,
    /// The players, when known.
    pub white: String,
    pub black: String,
    /// The result as PGN text.
    pub result: String,
    /// The moves, as SAN.
    pub moves: Vec<String>,
    /// The starting position, when it was not the standard one.
    pub start_fen: Option<String>,
    /// The clock times after each move, when the game had a clock.
    pub clock: Option<RecordedClock>,
    /// The engine's verdict on the game, when it has been reviewed.
    ///
    /// Stored with the game so reopening it does not need another engine run.
    pub review: Option<Review>,
}

impl HistoryEntry {
    /// A short label for a list row.
    pub fn label(&self) -> String {
        format!(
            "{} - {}: {} ({} moves)",
            self.white,
            self.black,
            self.result,
            self.moves.len()
        )
    }

    /// Converts to a PGN game.
    pub fn to_game(&self) -> Game {
        let mut tags = vec![
            ("Event".to_owned(), self.source.clone()),
            ("White".to_owned(), self.white.clone()),
            ("Black".to_owned(), self.black.clone()),
            ("Result".to_owned(), self.result.clone()),
        ];
        if let Some(fen) = &self.start_fen {
            tags.push(("SetUp".to_owned(), "1".to_owned()));
            tags.push(("FEN".to_owned(), fen.clone()));
        }
        if let Some(review) = &self.review {
            tags.push((REVIEW_TAG.to_owned(), review.to_pgn_tag()));
        }
        Game {
            tags,
            moves: self.moves.clone(),
            result: Some(self.result.clone()),
        }
    }

    /// Builds an entry from a PGN game.
    pub fn from_game(game: &Game) -> Self {
        let start_fen = game.tag("FEN").map(str::to_owned);
        // A review is only useful when it belongs to the moves being loaded.
        let review = game.tag(REVIEW_TAG).and_then(|tag| {
            let line =
                crate::application::reviewer::line_from_san(start_fen.as_deref(), &game.moves)
                    .ok()?;
            Review::from_pgn_tag(tag, &line.moves)
        });
        Self {
            source: game.tag("Event").unwrap_or("game").to_owned(),
            white: game.tag("White").unwrap_or("?").to_owned(),
            black: game.tag("Black").unwrap_or("?").to_owned(),
            result: game
                .result
                .clone()
                .or_else(|| game.tag("Result").map(str::to_owned))
                .unwrap_or_else(|| "*".to_owned()),
            moves: game.moves.clone(),
            start_fen,
            clock: None,
            review,
        }
    }
}

/// Whether two start FENs describe the same position.
///
/// A Chess960 position can be written with Shredder castling letters and then
/// normalize to X-FEN (or vice versa) when reloaded. Comparing the positions
/// instead of the strings keeps saved reviews attached to their games.
fn same_start(a: Option<&str>, b: Option<&str>) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(a), Some(b)) if a == b => true,
        (Some(a), Some(b)) => match (Position::from_fen(a), Position::from_fen(b)) {
            (Ok(a), Ok(b)) => a == b,
            _ => false,
        },
        _ => false,
    }
}

/// Every game played, newest last.
#[derive(Clone, Debug, Default)]
pub struct GameHistory {
    entries: Vec<HistoryEntry>,
}

impl GameHistory {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn entries(&self) -> &[HistoryEntry] {
        &self.entries
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn get(&self, index: usize) -> Option<&HistoryEntry> {
        self.entries.get(index)
    }

    /// The entries in the order the analyze panel lists them: newest first.
    pub fn newest_first(&self) -> impl DoubleEndedIterator<Item = &HistoryEntry> {
        self.entries.iter().rev()
    }

    /// The storage index of the entry at a row of the newest-first list.
    pub fn index_newest_first(&self, row: usize) -> Option<usize> {
        self.entries.len().checked_sub(row + 1)
    }

    /// The entry shown at a row of the newest-first list.
    ///
    /// The list shows the newest game at the top, so its row index runs against
    /// the storage order. This keeps the two in step.
    pub fn get_newest_first(&self, row: usize) -> Option<&HistoryEntry> {
        self.index_newest_first(row)
            .and_then(|index| self.entries.get(index))
    }

    /// Stores a review on the entry at `index`.
    ///
    /// The review is accepted only when the stored game is still the game that
    /// was reviewed: same moves and same start position.
    pub fn attach_review(
        &mut self,
        index: usize,
        moves: &[String],
        start_fen: Option<&str>,
        review: Review,
    ) -> bool {
        let Some(entry) = self.entries.get_mut(index) else {
            return false;
        };
        if entry.moves.as_slice() != moves || !same_start(entry.start_fen.as_deref(), start_fen) {
            return false;
        }
        entry.review = Some(review);
        true
    }

    /// Records a finished game.
    ///
    /// A game with no moves is not recorded: there is nothing to review.
    pub fn record(&mut self, entry: HistoryEntry) -> Result<(), Error> {
        if entry.moves.is_empty() {
            return Err(Error::InvalidInput(
                "a game with no moves is not recorded".into(),
            ));
        }
        self.entries.push(entry);
        Ok(())
    }

    /// Removes every entry.
    pub fn clear(&mut self) {
        self.entries.clear();
    }

    /// Serializes the whole history as one PGN collection.
    pub fn to_pgn(&self) -> String {
        let games: Vec<Game> = self.entries.iter().map(HistoryEntry::to_game).collect();
        write_pgn(&games)
    }

    /// Parses a PGN collection into a history.
    pub fn from_pgn(text: &str) -> Result<Self, Error> {
        let games = parse_pgn(text)?;
        Ok(Self {
            entries: games.iter().map(HistoryEntry::from_game).collect(),
        })
    }
}
