//! External game history acceptance seeds (EN-05).
//!
//! Regression: the move list was empty during a tournament game because every
//! position update cleared the history.

use rusty_castle::application::Session;
use rusty_castle::domain::Position;

#[test]
fn en05_external_position_keeps_history() {
    let mut session = Session::default();
    session.start_external_game(Position::default());
    session.record_external_move("e4", Position::default());
    session.record_external_move("e5", Position::default());

    // A later position update must not wipe the move list.
    session.show_external_position(Position::default());
    assert_eq!(session.history().len(), 2);
}

#[test]
fn en05_start_external_game_clears_previous_history() {
    let mut session = Session::default();
    session.play_coordinate_move("e2e4").expect("move");
    assert_eq!(session.history().len(), 1);

    session.start_external_game(Position::default());
    assert!(session.history().is_empty());
}

#[test]
fn en05_replace_external_history_sets_the_move_list() {
    let mut session = Session::default();
    session.start_external_game(Position::default());
    let moves = vec!["e4".to_owned(), "e5".to_owned(), "Nf3".to_owned()];
    session.replace_external_history(&moves, Position::default());

    assert_eq!(session.history().len(), 3);
    assert_eq!(session.history()[0].san, "e4");
    assert_eq!(session.history()[2].san, "Nf3");
}

#[test]
fn en05_replace_external_history_is_idempotent() {
    let mut session = Session::default();
    session.start_external_game(Position::default());
    let moves = vec!["e4".to_owned(), "e5".to_owned()];

    session.replace_external_history(&moves, Position::default());
    session.replace_external_history(&moves, Position::default());
    assert_eq!(session.history().len(), 2, "history must not duplicate");
}

#[test]
fn en05_external_history_survives_repeated_position_updates() {
    let mut session = Session::default();
    session.start_external_game(Position::default());
    let moves = vec!["e4".to_owned(), "e5".to_owned()];

    for _ in 0..5 {
        session.replace_external_history(&moves, Position::default());
        session.show_external_position(Position::default());
    }
    assert_eq!(session.history().len(), 2);
}
