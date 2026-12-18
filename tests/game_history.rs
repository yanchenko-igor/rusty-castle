//! Game history acceptance seeds (FN-02).
//!
//! History covers every game played, not only tournaments.

use rusty_castle::application::history::{GameHistory, HistoryEntry};

fn entry(white: &str, black: &str, moves: &[&str]) -> HistoryEntry {
    HistoryEntry {
        source: "Local game".to_owned(),
        white: white.to_owned(),
        black: black.to_owned(),
        result: "1-0".to_owned(),
        moves: moves.iter().map(|mv| (*mv).to_owned()).collect(),
        start_fen: None,
        clock: None,
        review: None,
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
    use rusty_castle::adapters::history_store::HistoryStore;

    let mut store = HistoryStore::open_in_memory().expect("store");
    let mut history = GameHistory::new();
    history.record(entry("A", "B", &["e4"])).expect("record");
    store.save(&history).expect("save");

    let loaded = store.load().expect("load");
    assert_eq!(loaded.len(), 1);
    assert_eq!(loaded.get(0).expect("game").moves, ["e4"]);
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

#[test]
fn fn02_a_review_is_saved_with_the_game() {
    use rusty_castle::application::analysis::Score;
    use rusty_castle::application::review::Review;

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
    let review = Review::from_scores(&moves, &scores, &bests);

    let mut game = entry("A", "B", &["e4", "e5"]);
    game.review = Some(review.clone());
    let mut history = GameHistory::new();
    history.record(game).expect("record");

    let text = history.to_pgn();
    assert!(text.contains("X-Review"), "{text}");
    let reparsed = GameHistory::from_pgn(&text).expect("parse");
    assert_eq!(reparsed.get(0).expect("game").review, Some(review));
}

#[test]
fn fn02_attach_review_only_to_the_matching_game() {
    use rusty_castle::application::review::Review;

    let mut history = GameHistory::new();
    history
        .record(entry("A", "B", &["e4", "e5"]))
        .expect("record");
    history.record(entry("C", "D", &["d4"])).expect("record");

    let moves = vec!["d4".to_owned()];
    let review = Review::default();
    assert!(history.attach_review(1, &moves, None, review.clone()));
    assert_eq!(history.get(1).expect("game").review, Some(review));

    // A review of different moves must not be stored on this entry.
    let other = vec!["e4".to_owned()];
    assert!(!history.attach_review(0, &other, None, Review::default()));
    assert!(history.get(0).expect("game").review.is_none());
    assert!(!history.attach_review(9, &moves, None, Review::default()));
}

#[test]
fn fn02_a_long_review_survives_the_pgn_round_trip() {
    use rusty_castle::application::analysis::Score;
    use rusty_castle::application::review::Review;
    use rusty_castle::application::reviewer::line_from_san;

    // 98 plies of legal shuffling, the length of the game that exposed the
    // row-mapping bug.
    let mut sans = Vec::new();
    for _ in 0..24 {
        sans.extend(["Nf3", "Nf6", "Ng1", "Ng8"].map(str::to_owned));
    }
    sans.extend(["Nf3", "Nf6"].map(str::to_owned));
    assert_eq!(sans.len(), 98);

    let line = line_from_san(None, &sans).expect("line");
    let scores: Vec<Option<Score>> = (0..=sans.len())
        .map(|ply| Some(Score::Centipawns(ply as i32 - 50)))
        .collect();
    let bests = vec![None; scores.len()];
    let review = Review::from_scores(&line.moves, &scores, &bests);

    let mut game = entry("Long", "Game", &[]);
    game.moves = sans.clone();
    game.review = Some(review.clone());
    let mut history = GameHistory::new();
    history.record(game).expect("record");

    let text = history.to_pgn();
    let reparsed = GameHistory::from_pgn(&text).expect("parse");
    let restored = reparsed.get(0).expect("game");
    assert_eq!(restored.moves, sans);
    assert_eq!(restored.review, Some(review));
}

#[test]
fn fn02_attach_review_accepts_an_equivalent_chess960_start_fen() {
    use rusty_castle::application::review::Review;

    // The same Chess960 position written with Shredder castling letters and
    // normalized X-FEN. Reloading a game normalizes the FEN, so attaching the
    // review must compare positions rather than spelling.
    let shredder = "rqnnkbbr/pppppppp/8/8/8/8/PPPPPPPP/RQNNKBBR w HAha - 0 1";
    let xfen = "rqnnkbbr/pppppppp/8/8/8/8/PPPPPPPP/RQNNKBBR w KQkq - 0 1";

    let mut game = entry("A", "B", &["e4"]);
    game.start_fen = Some(shredder.to_owned());
    let mut history = GameHistory::new();
    history.record(game).expect("record");

    assert!(history.attach_review(0, &["e4".to_owned()], Some(xfen), Review::default()));
    assert!(history.get(0).expect("game").review.is_some());
}
