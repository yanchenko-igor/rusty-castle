//! Position editing acceptance seeds (GM-02).

use rusty_castle::application::Session;
use rusty_castle::domain::Position;

#[test]
fn gm02_clearing_a_square_removes_the_piece() {
    let mut session = Session::default();
    // e2 is index 52 in board order (a8 = 0).
    session.edit_square(52, None).expect("clear e2");
    let squares = session.accepted_position().squares();
    assert!(squares[52].is_none(), "e2 should be empty");
}

#[test]
fn gm02_placing_a_piece_sets_it() {
    let mut session = Session::default();
    session
        .edit_square(36, Some(('q', true)))
        .expect("place queen");
    let squares = session.accepted_position().squares();
    assert_eq!(squares[36], Some(('q', true)));
}

#[test]
fn gm02_editing_clears_history() {
    let mut session = Session::default();
    session.play_coordinate_move("e2e4").expect("e4");
    assert_eq!(session.history().len(), 1);

    session.edit_square(52, None).expect("edit");
    assert!(session.history().is_empty());
    assert_eq!(session.inspected_index(), None);
}

#[test]
fn gm02_edited_position_becomes_the_start() {
    let mut session = Session::default();
    session.edit_square(52, None).expect("clear e2");
    let game = session.to_game();
    assert_eq!(game.tag("SetUp"), Some("1"), "edited start needs SetUp");
    assert!(game.tag("FEN").is_some());
}

#[test]
fn gm02_unknown_piece_letter_is_rejected() {
    let mut session = Session::default();
    assert!(session.edit_square(36, Some(('x', true))).is_err());
}

#[test]
fn gm02_out_of_range_square_is_rejected() {
    let mut session = Session::default();
    assert!(session.edit_square(64, None).is_err());
}

#[test]
fn gm02_setting_turn_flips_side_to_move() {
    let mut session = Session::default();
    assert!(session.white_to_move());
    session.set_turn(false).expect("black to move");
    assert!(!session.white_to_move());
    assert!(session.history().is_empty());
}

#[test]
fn gm02_editing_does_not_require_a_legal_game() {
    // A board with only kings is a valid setup even if unreachable.
    let mut session = Session::default();
    for index in 0..64 {
        session.edit_square(index, None).expect("clear");
    }
    session
        .edit_square(4, Some(('k', true)))
        .expect("white king");
    session
        .edit_square(60, Some(('k', false)))
        .expect("black king");
    let squares = session.accepted_position().squares();
    assert_eq!(squares.iter().filter(|square| square.is_some()).count(), 2);
}

#[test]
fn gm02_edited_position_can_play_moves() {
    let mut session = Session::default();
    session.edit_square(52, None).expect("clear e2");
    // With e2 empty, e2e4 is illegal.
    assert!(session.play_coordinate_move("e2e4").is_err());
}

#[test]
fn gm02_position_round_trips_through_fen_after_edit() {
    let mut session = Session::default();
    session.edit_square(36, Some(('q', true))).expect("place");
    let fen = session.accepted_position().fen();
    let reparsed = Position::from_fen(&fen).expect("valid fen");
    assert_eq!(reparsed.fen(), fen);
}
