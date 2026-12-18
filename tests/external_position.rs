//! External position display acceptance seeds (EN-05).
//!
//! Regression: a tournament game must be visible on the board, not played
//! invisibly in the background.

use rusty_castle::application::Session;
use rusty_castle::domain::Position;

#[test]
fn en05_external_position_replaces_the_board() {
    let mut session = Session::default();
    let position = Position::from_fen("7k/8/8/8/8/8/8/K7 w - - 0 1").expect("fen");
    session.show_external_position(position.clone());
    assert_eq!(session.accepted_position().fen(), position.fen());
}

#[test]
fn en05_external_position_keeps_previous_history() {
    let mut session = Session::default();
    session.play_coordinate_move("e2e4").expect("move");
    assert_eq!(session.history().len(), 1);

    // A position update must not wipe the move list: the move panel has to
    // keep matching the board.
    session.show_external_position(Position::default());
    assert_eq!(session.history().len(), 1);
}

#[test]
fn en05_external_position_clears_variations_and_variants() {
    let mut session = Session::default();
    session.new_variant_game(shakmaty::variant::Variant::Atomic);
    assert!(session.variant().is_some());

    session.show_external_position(Position::default());
    assert!(session.variant().is_none());
    assert!(!session.has_variation());
}

#[test]
fn en05_external_position_is_what_the_board_renders() {
    let mut session = Session::default();
    let position = Position::from_fen("7k/8/8/8/8/8/8/K7 w - - 0 1").expect("fen");
    session.show_external_position(position);

    let squares = session.inspected_position().squares();
    let occupied = squares.iter().filter(|square| square.is_some()).count();
    assert_eq!(occupied, 2, "only the two kings remain");
}

#[test]
fn en05_external_position_can_be_replaced_repeatedly() {
    let mut session = Session::default();
    for fen in [
        "7k/8/8/8/8/8/8/K7 w - - 0 1",
        "7k/8/8/8/8/8/1K6/8 b - - 1 1",
        "7k/8/8/8/8/8/2K5/8 w - - 2 2",
    ] {
        let position = Position::from_fen(fen).expect("fen");
        session.show_external_position(position.clone());
        assert_eq!(session.accepted_position().fen(), position.fen());
    }
}
