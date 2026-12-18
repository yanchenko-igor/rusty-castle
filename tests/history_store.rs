//! SQLite history persistence.

use std::time::Duration;

use rusty_castle::adapters::history_store::HistoryStore;
use rusty_castle::application::analysis::Score;
use rusty_castle::application::clock::{ClockSnapshot, RecordedClock, TimeControl};
use rusty_castle::application::history::{GameHistory, HistoryEntry};
use rusty_castle::application::review::{MoveQuality, Review};

fn entry(white: &str, moves: &[&str]) -> HistoryEntry {
    HistoryEntry {
        source: "Local game".to_owned(),
        white: white.to_owned(),
        black: "Black".to_owned(),
        result: "1-0".to_owned(),
        moves: moves.iter().map(|mv| (*mv).to_owned()).collect(),
        start_fen: None,
        clock: None,
        review: None,
    }
}

/// Two plies with a mate score after them, so both score kinds round-trip.
fn reviewed_game() -> HistoryEntry {
    let moves = vec![
        ("e4".to_owned(), "e2e4".to_owned()),
        ("e5".to_owned(), "e7e5".to_owned()),
    ];
    let scores = [
        Some(Score::Centipawns(20)),
        Some(Score::Centipawns(-20)),
        Some(Score::Mate(2)),
    ];
    let bests = [Some("e2e4".to_owned()), Some("e7e5".to_owned()), None];
    let mut game = entry("Reviewed", &["e4", "e5"]);
    game.review = Some(Review::from_scores(&moves, &scores, &bests));
    game
}

fn temp_path(name: &str) -> std::path::PathBuf {
    let dir =
        std::env::temp_dir().join(format!("rusty-castle-store-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir.join("history.sqlite3")
}

#[test]
fn a_new_database_starts_empty() {
    let path = temp_path("empty");
    let store = HistoryStore::open(&path).expect("open");
    assert!(store.load().expect("load").is_empty());
    assert!(path.exists());
    let _ = std::fs::remove_dir_all(path.parent().expect("parent"));
}

#[test]
fn games_moves_and_reviews_survive_a_reopen() {
    let path = temp_path("reopen");
    let mut history = GameHistory::new();
    history
        .record(entry("Plain", &["d4", "d5"]))
        .expect("record");
    history.record(reviewed_game()).expect("record");

    {
        let mut store = HistoryStore::open(&path).expect("open");
        store.save(&history).expect("save");
    }

    let store = HistoryStore::open(&path).expect("reopen");
    let loaded = store.load().expect("load");
    assert_eq!(loaded.len(), 2);
    assert_eq!(
        loaded.get(0).expect("plain"),
        &entry("Plain", &["d4", "d5"])
    );
    let reviewed = loaded.get(1).expect("reviewed");
    assert_eq!(reviewed.moves, ["e4", "e5"]);
    let review = reviewed.review.as_ref().expect("saved review");
    assert_eq!(review.quality(1), Some(MoveQuality::Best));
    assert_eq!(review.scores().len(), 3);
    assert_eq!(review.evaluation(2), Some(30_000 - 2));

    let _ = std::fs::remove_dir_all(path.parent().expect("parent"));
}

#[test]
fn saving_replaces_the_previous_contents() {
    let path = temp_path("replace");
    let mut store = HistoryStore::open(&path).expect("open");

    let mut first = GameHistory::new();
    first.record(reviewed_game()).expect("record");
    store.save(&first).expect("save first");

    let mut second = GameHistory::new();
    second.record(entry("Second", &["d4"])).expect("record");
    store.save(&second).expect("save second");

    let loaded = store.load().expect("load");
    assert_eq!(loaded.len(), 1);
    assert_eq!(loaded.get(0).expect("game").white, "Second");

    // The old game's rows were removed with it, reviews included.
    let conn = rusqlite::Connection::open(&path).expect("raw connection");
    let reviews: i64 = conn
        .query_row("SELECT count(*) FROM reviews", [], |row| row.get(0))
        .expect("count");
    assert_eq!(reviews, 0);
    let _ = std::fs::remove_dir_all(path.parent().expect("parent"));
}

#[test]
fn a_long_review_is_stored_and_restored() {
    use rusty_castle::application::reviewer::line_from_san;

    let mut sans = Vec::new();
    for _ in 0..24 {
        sans.extend(["Nf3", "Nf6", "Ng1", "Ng8"].map(str::to_owned));
    }
    sans.extend(["Nf3", "Nf6"].map(str::to_owned));
    let line = line_from_san(None, &sans).expect("line");
    let scores: Vec<Option<Score>> = (0..=sans.len())
        .map(|ply| Some(Score::Centipawns(ply as i32 - 50)))
        .collect();
    let bests = vec![None; scores.len()];
    let review = Review::from_scores(&line.moves, &scores, &bests);

    let mut game = entry("Long", &[]);
    game.moves = sans;
    game.review = Some(review.clone());

    let path = temp_path("long");
    let mut store = HistoryStore::open(&path).expect("open");
    let mut history = GameHistory::new();
    history.record(game).expect("record");
    store.save(&history).expect("save");

    let loaded = store.load().expect("load");
    assert_eq!(loaded.get(0).expect("game").review, Some(review));
    let _ = std::fs::remove_dir_all(path.parent().expect("parent"));
}

#[test]
fn the_schema_exposes_moves_and_review_positions() {
    let path = temp_path("schema");
    let mut store = HistoryStore::open(&path).expect("open");
    let mut history = GameHistory::new();
    history.record(reviewed_game()).expect("record");
    store.save(&history).expect("save");

    let conn = rusqlite::Connection::open(&path).expect("raw connection");
    let uci: String = conn
        .query_row("SELECT uci FROM game_moves WHERE ply = 1", [], |row| {
            row.get(0)
        })
        .expect("move row");
    assert_eq!(uci, "e2e4");
    let kinds: Vec<Option<String>> = conn
        .prepare("SELECT kind FROM review_positions ORDER BY ply")
        .expect("prepare")
        .query_map([], |row| row.get(0))
        .expect("query")
        .collect::<Result<_, _>>()
        .expect("rows");
    assert_eq!(
        kinds,
        [
            Some("cp".to_owned()),
            Some("cp".to_owned()),
            Some("mate".to_owned())
        ]
    );
    let _ = std::fs::remove_dir_all(path.parent().expect("parent"));
}

#[test]
fn pruning_removes_games_that_cannot_be_replayed() {
    let mut store = HistoryStore::open_in_memory().expect("store");
    let mut history = GameHistory::new();
    history
        .record(entry("Valid", &["e4", "e5"]))
        .expect("record valid");
    history
        .record(entry("Broken", &["e5", "e4"]))
        .expect("record broken");
    store.save(&history).expect("save");

    let removed = store.prune_unreplayable().expect("prune");
    assert_eq!(removed.len(), 1, "{removed:?}");
    assert!(removed[0].contains("Broken"), "{removed:?}");

    let loaded = store.load().expect("load");
    assert_eq!(loaded.len(), 1);
    assert_eq!(loaded.get(0).expect("game").white, "Valid");
}

#[test]
fn pruning_removes_the_review_with_the_game() {
    let path = temp_path("prune-review");
    let mut store = HistoryStore::open(&path).expect("open");
    let mut history = GameHistory::new();
    history
        .record(entry("Valid", &["e4", "e5"]))
        .expect("record valid");
    let mut broken = entry("Broken", &["e5", "e4"]);
    broken.review = Some(Review::default());
    history.record(broken).expect("record broken");
    store.save(&history).expect("save");

    assert_eq!(store.prune_unreplayable().expect("prune").len(), 1);

    let conn = rusqlite::Connection::open(&path).expect("raw connection");
    let games: i64 = conn
        .query_row("SELECT count(*) FROM games", [], |row| row.get(0))
        .expect("games");
    let reviews: i64 = conn
        .query_row("SELECT count(*) FROM reviews", [], |row| row.get(0))
        .expect("reviews");
    assert_eq!(games, 1);
    assert_eq!(reviews, 0);
    let _ = std::fs::remove_dir_all(path.parent().expect("parent"));
}

#[test]
fn clock_times_survive_a_reopen() {
    let path = temp_path("clock");
    let mut game = entry("Clocked", &["e4", "e5"]);
    game.clock = Some(RecordedClock {
        control: TimeControl::incremental(300, 2),
        after: vec![
            ClockSnapshot {
                white: Duration::from_secs(298),
                black: Duration::from_secs(300),
            },
            ClockSnapshot {
                white: Duration::from_secs(298),
                black: Duration::from_secs(299),
            },
        ],
    });
    let mut history = GameHistory::new();
    history.record(game.clone()).expect("record");
    let mut store = HistoryStore::open(&path).expect("open");
    store.save(&history).expect("save");

    let loaded = HistoryStore::open(&path)
        .expect("reopen")
        .load()
        .expect("load");
    assert_eq!(loaded.get(0).expect("game").clock, game.clock);
    let _ = std::fs::remove_dir_all(path.parent().expect("parent"));
}

#[test]
fn a_version_one_database_is_upgraded_without_losing_games() {
    let path = temp_path("migrate");
    std::fs::create_dir_all(path.parent().expect("parent")).expect("mkdir");
    let conn = rusqlite::Connection::open(&path).expect("raw connection");
    conn.execute_batch(
        "CREATE TABLE games (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            source TEXT NOT NULL,
            white TEXT NOT NULL,
            black TEXT NOT NULL,
            result TEXT NOT NULL,
            start_fen TEXT,
            created_at INTEGER NOT NULL DEFAULT (strftime('%s', 'now'))
         );
         CREATE TABLE game_moves (
            game_id INTEGER NOT NULL REFERENCES games(id) ON DELETE CASCADE,
            ply INTEGER NOT NULL,
            san TEXT NOT NULL,
            uci TEXT,
            PRIMARY KEY (game_id, ply)
         ) WITHOUT ROWID;
         CREATE TABLE reviews (
            game_id INTEGER PRIMARY KEY REFERENCES games(id) ON DELETE CASCADE,
            engine TEXT,
            depth INTEGER,
            format_version INTEGER NOT NULL DEFAULT 1,
            created_at INTEGER NOT NULL DEFAULT (strftime('%s', 'now'))
         );
         CREATE TABLE review_positions (
            game_id INTEGER NOT NULL REFERENCES games(id) ON DELETE CASCADE,
            ply INTEGER NOT NULL,
            kind TEXT,
            value INTEGER,
            best_move TEXT,
            PRIMARY KEY (game_id, ply)
         ) WITHOUT ROWID;
         PRAGMA user_version = 1;
         INSERT INTO games (source, white, black, result) VALUES ('Local', 'Old', 'Game', '1-0');
         INSERT INTO game_moves (game_id, ply, san, uci) VALUES (1, 1, 'e4', 'e2e4');",
    )
    .expect("legacy schema");

    let store = HistoryStore::open(&path).expect("upgrade");
    let loaded = store.load().expect("load");
    assert_eq!(loaded.len(), 1);
    assert_eq!(loaded.get(0).expect("game").white, "Old");
    assert_eq!(loaded.get(0).expect("game").moves, ["e4"]);
    assert!(loaded.get(0).expect("game").clock.is_none());
    let _ = std::fs::remove_dir_all(path.parent().expect("parent"));
}
