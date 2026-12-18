//! SQLite persistence for the game history.
//!
//! Games, their moves and their reviews live in tables rather than in a custom
//! text format, so new data can be added with a schema change instead of a new
//! encoding. PGN remains the import/export format for files.

use std::path::{Path, PathBuf};

use rusqlite::{Connection, OptionalExtension, params};

use crate::{
    Error,
    application::{
        analysis::Score,
        clock::{ClockSnapshot, RecordedClock, TimeControl},
        history::{GameHistory, HistoryEntry},
        review::Review,
        reviewer::line_from_san,
    },
};

/// The schema version written to `PRAGMA user_version`.
const SCHEMA_VERSION: i64 = 2;

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS games (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    source TEXT NOT NULL,
    white TEXT NOT NULL,
    black TEXT NOT NULL,
    result TEXT NOT NULL,
    start_fen TEXT,
    time_control TEXT,
    created_at INTEGER NOT NULL DEFAULT (strftime('%s', 'now'))
);

CREATE TABLE IF NOT EXISTS game_moves (
    game_id INTEGER NOT NULL REFERENCES games(id) ON DELETE CASCADE,
    ply INTEGER NOT NULL,
    san TEXT NOT NULL,
    uci TEXT,
    white_ms INTEGER,
    black_ms INTEGER,
    PRIMARY KEY (game_id, ply)
) WITHOUT ROWID;

CREATE TABLE IF NOT EXISTS reviews (
    game_id INTEGER PRIMARY KEY REFERENCES games(id) ON DELETE CASCADE,
    engine TEXT,
    depth INTEGER,
    format_version INTEGER NOT NULL DEFAULT 1,
    created_at INTEGER NOT NULL DEFAULT (strftime('%s', 'now'))
);

CREATE TABLE IF NOT EXISTS review_positions (
    game_id INTEGER NOT NULL REFERENCES games(id) ON DELETE CASCADE,
    ply INTEGER NOT NULL,
    kind TEXT,
    value INTEGER,
    best_move TEXT,
    PRIMARY KEY (game_id, ply)
) WITHOUT ROWID;
";

/// A local database of finished games, their moves and their reviews.
pub struct HistoryStore {
    conn: Connection,
}

impl HistoryStore {
    /// Opens the history database, creating the directory and schema.
    pub fn open(path: &Path) -> Result<Self, Error> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|error| Error::InvalidInput(format!("history directory: {error}")))?;
        }
        Self::from_connection(Connection::open(path).map_err(database_error)?)
    }

    /// Opens a throwaway database, for tests and as a fallback.
    pub fn open_in_memory() -> Result<Self, Error> {
        Self::from_connection(Connection::open_in_memory().map_err(database_error)?)
    }

    fn from_connection(conn: Connection) -> Result<Self, Error> {
        conn.pragma_update(None, "foreign_keys", "ON")
            .map_err(database_error)?;
        let version: i64 = conn
            .query_row("PRAGMA user_version", [], |row| row.get(0))
            .map_err(database_error)?;
        if version == 0 {
            conn.execute_batch(SCHEMA).map_err(database_error)?;
            conn.pragma_update(None, "user_version", SCHEMA_VERSION)
                .map_err(database_error)?;
        } else if version < SCHEMA_VERSION {
            // Version 1 stored moves and results, but not clocks.
            conn.execute_batch(
                "ALTER TABLE games ADD COLUMN time_control TEXT;
                 ALTER TABLE game_moves ADD COLUMN white_ms INTEGER;
                 ALTER TABLE game_moves ADD COLUMN black_ms INTEGER;",
            )
            .map_err(database_error)?;
            conn.pragma_update(None, "user_version", SCHEMA_VERSION)
                .map_err(database_error)?;
        }
        Ok(Self { conn })
    }

    /// Reads every stored game, oldest first.
    pub fn load(&self) -> Result<GameHistory, Error> {
        let mut history = GameHistory::new();
        let mut games = self
            .conn
            .prepare(
                "SELECT id, source, white, black, result, start_fen, time_control
                 FROM games ORDER BY id",
            )
            .map_err(database_error)?;
        let mut rows = games.query([]).map_err(database_error)?;
        while let Some(row) = rows.next().map_err(database_error)? {
            let id: i64 = row.get(0).map_err(database_error)?;
            let time_control: Option<String> = row.get(6).map_err(database_error)?;
            let entry = HistoryEntry {
                source: row.get(1).map_err(database_error)?,
                white: row.get(2).map_err(database_error)?,
                black: row.get(3).map_err(database_error)?,
                result: row.get(4).map_err(database_error)?,
                moves: self.moves(id)?,
                start_fen: row.get(5).map_err(database_error)?,
                clock: self.recorded_clock(id, time_control.as_deref())?,
                review: None,
            };
            if entry.moves.is_empty() {
                continue;
            }
            let review = self.review(id, entry.start_fen.as_deref(), &entry.moves)?;
            history.record(HistoryEntry { review, ..entry })?;
        }
        Ok(history)
    }

    fn moves(&self, game_id: i64) -> Result<Vec<String>, Error> {
        let mut statement = self
            .conn
            .prepare("SELECT san FROM game_moves WHERE game_id = ?1 ORDER BY ply")
            .map_err(database_error)?;
        let rows = statement
            .query_map(params![game_id], |row| row.get(0))
            .map_err(database_error)?;
        rows.collect::<Result<Vec<String>, _>>()
            .map_err(database_error)
    }

    fn recorded_clock(
        &self,
        game_id: i64,
        control: Option<&str>,
    ) -> Result<Option<RecordedClock>, Error> {
        let Some(control) = control.and_then(TimeControl::from_key) else {
            return Ok(None);
        };
        let mut statement = self
            .conn
            .prepare(
                "SELECT white_ms, black_ms FROM game_moves
                 WHERE game_id = ?1 ORDER BY ply",
            )
            .map_err(database_error)?;
        let rows = statement
            .query_map(params![game_id], |row| {
                Ok((row.get::<_, Option<i64>>(0)?, row.get::<_, Option<i64>>(1)?))
            })
            .map_err(database_error)?;
        let mut after = Vec::new();
        for row in rows {
            let (white, black) = row.map_err(database_error)?;
            let (Some(white), Some(black)) = (white, black) else {
                return Ok(None);
            };
            after.push(ClockSnapshot {
                white: std::time::Duration::from_millis(white as u64),
                black: std::time::Duration::from_millis(black as u64),
            });
        }
        Ok((!after.is_empty()).then_some(RecordedClock { control, after }))
    }

    fn review(
        &self,
        game_id: i64,
        start_fen: Option<&str>,
        moves: &[String],
    ) -> Result<Option<Review>, Error> {
        let found: Option<i64> = self
            .conn
            .query_row(
                "SELECT 1 FROM reviews WHERE game_id = ?1",
                params![game_id],
                |row| row.get(0),
            )
            .optional()
            .map_err(database_error)?;
        if found.is_none() {
            return Ok(None);
        }

        let mut statement = self
            .conn
            .prepare(
                "SELECT ply, kind, value, best_move
                 FROM review_positions WHERE game_id = ?1 ORDER BY ply",
            )
            .map_err(database_error)?;
        let mut rows = statement.query(params![game_id]).map_err(database_error)?;
        let mut positions = Vec::new();
        while let Some(row) = rows.next().map_err(database_error)? {
            let ply: i64 = row.get(0).map_err(database_error)?;
            let kind: Option<String> = row.get(1).map_err(database_error)?;
            let value: Option<i64> = row.get(2).map_err(database_error)?;
            let best: Option<String> = row.get(3).map_err(database_error)?;
            let score = match (kind.as_deref(), value) {
                (Some("cp"), Some(value)) => Some(Score::Centipawns(value as i32)),
                (Some("mate"), Some(value)) => Some(Score::Mate(value as i32)),
                _ => None,
            };
            positions.push((ply as usize, score, best));
        }
        if positions.is_empty() {
            return Ok(Some(Review::default()));
        }

        // A stored review is engine data only: rebuild the grades from it.
        let Some(line) = line_from_san(start_fen, moves).ok() else {
            return Ok(None);
        };
        let size = positions
            .iter()
            .map(|(ply, _, _)| ply + 1)
            .max()
            .unwrap_or(0);
        let mut scores = vec![None; size];
        let mut bests = vec![None; size];
        for (ply, score, best) in positions {
            if ply < size {
                scores[ply] = score;
                bests[ply] = best;
            }
        }
        Ok(Some(Review::from_scores(&line.moves, &scores, &bests)))
    }

    /// Removes games whose moves cannot be replayed from their start position.
    ///
    /// A game recorded with a missing opening (or otherwise incomplete move
    /// list) can never be reviewed, so it only clutters the history. Returns
    /// the labels of the removed games.
    pub fn prune_unreplayable(&mut self) -> Result<Vec<String>, Error> {
        let mut invalid: Vec<(i64, String)> = Vec::new();
        {
            let mut games = self
                .conn
                .prepare(
                    "SELECT id, source, white, black, result, start_fen
                     FROM games ORDER BY id",
                )
                .map_err(database_error)?;
            let mut rows = games.query([]).map_err(database_error)?;
            while let Some(row) = rows.next().map_err(database_error)? {
                let id: i64 = row.get(0).map_err(database_error)?;
                let moves = self.moves(id)?;
                let start_fen: Option<String> = row.get(5).map_err(database_error)?;
                if !moves.is_empty() && line_from_san(start_fen.as_deref(), &moves).is_ok() {
                    continue;
                }
                let source: String = row.get(1).map_err(database_error)?;
                let white: String = row.get(2).map_err(database_error)?;
                let black: String = row.get(3).map_err(database_error)?;
                let result: String = row.get(4).map_err(database_error)?;
                invalid.push((
                    id,
                    format!(
                        "{source}: {white} - {black}: {result} ({} moves)",
                        moves.len()
                    ),
                ));
            }
        }
        if invalid.is_empty() {
            return Ok(Vec::new());
        }

        let transaction = self.conn.transaction().map_err(database_error)?;
        for (id, _) in &invalid {
            transaction
                .execute("DELETE FROM games WHERE id = ?1", params![id])
                .map_err(database_error)?;
        }
        transaction.commit().map_err(database_error)?;
        Ok(invalid.into_iter().map(|(_, label)| label).collect())
    }

    /// Replaces the stored history with `history` in one transaction.
    ///
    /// The in-memory history is the source of truth, and a failed write leaves
    /// the previous database untouched.
    pub fn save(&mut self, history: &GameHistory) -> Result<(), Error> {
        let transaction = self.conn.transaction().map_err(database_error)?;
        transaction
            .execute("DELETE FROM games", [])
            .map_err(database_error)?;
        for entry in history.entries() {
            transaction
                .execute(
                    "INSERT INTO games (source, white, black, result, start_fen, time_control)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                    params![
                        &entry.source,
                        &entry.white,
                        &entry.black,
                        &entry.result,
                        &entry.start_fen,
                        entry.clock.as_ref().map(|clock| clock.control.to_key())
                    ],
                )
                .map_err(database_error)?;
            let game_id = transaction.last_insert_rowid();

            // Store the engine form of each move as well: reviews and badges
            // address moves in UCI.
            let line = line_from_san(entry.start_fen.as_deref(), &entry.moves).ok();
            for (index, san) in entry.moves.iter().enumerate() {
                let uci = line
                    .as_ref()
                    .and_then(|line| line.moves.get(index))
                    .map(|(_, uci)| uci.as_str());
                let snapshot = entry
                    .clock
                    .as_ref()
                    .and_then(|clock| clock.after.get(index));
                transaction
                    .execute(
                        "INSERT INTO game_moves (game_id, ply, san, uci, white_ms, black_ms)
                         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                        params![
                            game_id,
                            (index + 1) as i64,
                            san,
                            uci,
                            snapshot.map(|clock| clock.white.as_millis() as i64),
                            snapshot.map(|clock| clock.black.as_millis() as i64)
                        ],
                    )
                    .map_err(database_error)?;
            }

            if let Some(review) = &entry.review {
                transaction
                    .execute(
                        "INSERT INTO reviews (game_id) VALUES (?1)",
                        params![game_id],
                    )
                    .map_err(database_error)?;
                let scores = review.scores();
                let bests = review.bests();
                for ply in 0..scores.len().max(bests.len()) {
                    let (kind, value) = match scores.get(ply).copied().flatten() {
                        None => (None, None),
                        Some(Score::Centipawns(value)) => (Some("cp"), Some(value)),
                        Some(Score::Mate(value)) => (Some("mate"), Some(value)),
                    };
                    let best = bests.get(ply).cloned().flatten();
                    transaction
                        .execute(
                            "INSERT INTO review_positions (game_id, ply, kind, value, best_move)
                             VALUES (?1, ?2, ?3, ?4, ?5)",
                            params![game_id, ply as i64, kind, value, best],
                        )
                        .map_err(database_error)?;
                }
            }
        }
        transaction.commit().map_err(database_error)
    }
}

fn database_error(error: rusqlite::Error) -> Error {
    Error::InvalidInput(format!("history database: {error}"))
}

/// Default database location, honouring `XDG_DATA_HOME`.
pub fn default_path() -> PathBuf {
    let base = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/share")))
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("rusty-castle").join("history.sqlite3")
}
