//! Game history acceptance seeds (FN-02).
//!
//! History covers every game played, not only tournaments.

use rs_board::application::history::{GameHistory, HistoryEntry};

fn entry(white: &str, black: &str, moves: &[&str]) -> HistoryEntry {
    HistoryEntry {
        source: "Local game".to_owned(),
        white: white.to_owned(),
        black: black.to_owned(),
        result: "1-0".to_owned(),
        moves: moves.iter().map(|mv| (*mv).to_owned()).collect(),
        start_fen: None,
    }
}

#[test]
fn fn02_history_starts_empty() {
    let history = GameHistory::new();
    assert!(history.is_empty());
    assert_eq!(history.len(), 0);
}

#[test]
fn fn02_a_finished_game_is_recorded() {
    let mut history = GameHistory::new();
    history
        .record(entry("A", "B", &["e4", "e5"]))
        .expect("record");
    assert_eq!(history.len(), 1);
    assert_eq!(history.get(0).expect("entry").white, "A");
}

#[test]
fn fn02_a_game_with_no_moves_is_not_recorded() {
    let mut history = GameHistory::new();
    assert!(history.record(entry("A", "B", &[])).is_err());
    assert!(history.is_empty());
}

#[test]
fn fn02_history_keeps_every_game() {
    let mut history = GameHistory::new();
    for index in 0..5 {
        history
            .record(entry(&format!("W{index}"), "B", &["e4"]))
            .expect("record");
    }
    assert_eq!(history.len(), 5);
}

#[test]
fn fn02_history_round_trips_through_pgn() {
    let mut history = GameHistory::new();
    history
        .record(entry("A", "B", &["e4", "e5"]))
        .expect("record");
    history.record(entry("C", "D", &["d4"])).expect("record");

    let text = history.to_pgn();
    let reparsed = GameHistory::from_pgn(&text).expect("parse");
    assert_eq!(reparsed.len(), 2);
    assert_eq!(reparsed.get(0).expect("first").moves, ["e4", "e5"]);
    assert_eq!(reparsed.get(1).expect("second").moves, ["d4"]);
}

#[test]
fn fn02_nonstandard_start_survives_a_round_trip() {
    let mut history = GameHistory::new();
    let mut game = entry("A", "B", &["Kb2"]);
    game.start_fen = Some("7k/8/8/8/8/8/8/K7 w - - 0 1".to_owned());
    history.record(game).expect("record");

    let reparsed = GameHistory::from_pgn(&history.to_pgn()).expect("parse");
    assert_eq!(
        reparsed.get(0).expect("entry").start_fen.as_deref(),
        Some("7k/8/8/8/8/8/8/K7 w - - 0 1")
    );
}

#[test]
fn fn02_history_saves_and_loads() {
    let dir = std::env::temp_dir().join("rs-board-history-test");
    let path = dir.join("history.pgn");
    let _ = std::fs::remove_dir_all(&dir);

    let mut history = GameHistory::new();
    history.record(entry("A", "B", &["e4"])).expect("record");
    history.save(&path).expect("save");

    let loaded = GameHistory::load(&path).expect("load");
    assert_eq!(loaded.len(), 1);

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn fn02_missing_history_file_is_empty() {
    let path = std::env::temp_dir().join("rs-board-no-such-history.pgn");
    let _ = std::fs::remove_file(&path);
    let history = GameHistory::load(&path).expect("load");
    assert!(history.is_empty());
}

#[test]
fn fn02_entry_label_is_readable() {
    let game = entry("Alpha", "Beta", &["e4", "e5", "Nf3"]);
    let label = game.label();
    assert!(label.contains("Alpha"));
    assert!(label.contains("Beta"));
    assert!(label.contains("3 moves"));
}

#[test]
fn fn02_clear_empties_the_history() {
    let mut history = GameHistory::new();
    history.record(entry("A", "B", &["e4"])).expect("record");
    history.clear();
    assert!(history.is_empty());
}

#[test]
fn fn02_newest_first_rows_match_the_game_they_show() {
    let mut history = GameHistory::new();
    history
        .record(entry("Short", "B", &["e4"; 6]))
        .expect("record short");
    history
        .record(entry("Long", "B", &["e4"; 98]))
        .expect("record long");

    // The analyze panel lists the newest game at the top, and the row must map
    // back to that same game rather than to the oldest one.
    assert_eq!(history.newest_first().next().expect("newest").white, "Long");
    assert_eq!(history.get_newest_first(0).expect("row 0").moves.len(), 98);
    assert_eq!(history.get_newest_first(1).expect("row 1").moves.len(), 6);
    assert!(history.get_newest_first(2).is_none());
    // Storage order is untouched.
    assert_eq!(history.get(0).expect("oldest").white, "Short");
}
