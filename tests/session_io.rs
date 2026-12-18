//! Session import/export acceptance seeds.

use rusty_castle::adapters::pgn::{Game, parse_pgn, write_pgn};
use rusty_castle::application::Session;

const GAME: &str = r#"[Event "Test"]
[White "Alpha"]
[Black "Beta"]
[Result "1-0"]

1. e4 e5 2. Nf3 Nc6 1-0
"#;

#[test]
fn fn01_loading_a_game_populates_history() {
    let games = parse_pgn(GAME).expect("valid game");
    let mut session = Session::default();
    session.load_game(&games[0]).expect("load");
    assert_eq!(session.history().len(), 4);
    assert_eq!(session.history()[0].san, "e4");
    assert_eq!(session.inspected_index(), None);
}

#[test]
fn fn01_loaded_game_can_be_navigated() {
    let games = parse_pgn(GAME).expect("valid game");
    let mut session = Session::default();
    session.load_game(&games[0]).expect("load");
    session.to_start().expect("start");
    assert_eq!(
        session.inspected_position().fen(),
        Session::default().accepted_position().fen()
    );
    session.to_end().expect("end");
    assert_eq!(session.inspected_index(), None);
}

#[test]
fn fn01_export_round_trips_through_pgn() {
    let games = parse_pgn(GAME).expect("valid game");
    let mut session = Session::default();
    session.load_game(&games[0]).expect("load");

    let exported = session.to_game();
    let text = write_pgn(&[exported]);
    let reparsed = parse_pgn(&text).expect("reparse");
    assert_eq!(reparsed[0].moves, games[0].moves);
}

#[test]
fn fn01_export_preserves_nonstandard_start() {
    let pgn = r#"[FEN "7k/8/8/8/8/8/8/K7 w - - 0 1"]
[SetUp "1"]

1. Kb2 1/2-1/2
"#;
    let games = parse_pgn(pgn).expect("valid game");
    let mut session = Session::default();
    session.load_game(&games[0]).expect("load");

    let exported = session.to_game();
    assert_eq!(exported.tag("FEN"), Some("7k/8/8/8/8/8/8/K7 w - - 0 1"));
    assert_eq!(exported.tag("SetUp"), Some("1"));
}

#[test]
fn fn03_loading_a_malformed_game_preserves_state() {
    let mut session = Session::default();
    session.play_coordinate_move("e2e4").expect("legal move");
    let before = session.accepted_position().clone();

    let broken = Game {
        tags: vec![],
        moves: vec!["Qh8".to_owned()],
        result: None,
    };
    assert!(session.load_game(&broken).is_err());
    assert_eq!(session.accepted_position(), &before);
    assert_eq!(session.history().len(), 1);
}
