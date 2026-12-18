//! Session history and navigation acceptance seeds.

use rusty_castle::application::Session;

#[test]
fn gm02_history_records_san_and_uci() {
    let mut session = Session::default();
    session.play_coordinate_move("e2e4").expect("legal move");
    session.play_san_move("e5").expect("legal reply");
    let history = session.history();
    assert_eq!(history.len(), 2);
    assert_eq!(history[0].san, "e4");
    assert_eq!(history[0].uci, "e2e4");
    assert_eq!(history[1].san, "e5");
    // Playing from SAN must still record the engine form of the move.
    assert_eq!(history[1].uci, "e7e5");
}

#[test]
fn gm02_inspection_does_not_change_live_game() {
    let mut session = Session::default();
    session.play_coordinate_move("e2e4").expect("legal move");
    let live = session.accepted_position().clone();
    session.inspect_ply(0).expect("inspect start");
    assert_eq!(
        session.inspected_position().fen(),
        Session::default().accepted_position().fen()
    );
    assert_eq!(session.accepted_position(), &live);
}

#[test]
fn gm02_step_navigation_walks_the_line() {
    let mut session = Session::default();
    session.play_coordinate_move("e2e4").expect("legal move");
    session.play_coordinate_move("e7e5").expect("legal move");

    session.to_start().expect("start");
    assert_eq!(session.inspected_index(), Some(0));

    session.step_forward().expect("forward");
    assert_eq!(session.inspected_index(), Some(1));

    session.step_forward().expect("forward");
    assert_eq!(session.inspected_index(), None, "end of line is live");

    session.step_back().expect("back");
    assert_eq!(session.inspected_index(), Some(1));

    session.to_end().expect("end");
    assert_eq!(session.inspected_index(), None);
}

#[test]
fn gm02_stepping_back_from_start_stays_at_start() {
    let mut session = Session::default();
    session.to_start().expect("start");
    session.step_back().expect("clamped");
    assert_eq!(session.inspected_index(), Some(0));
    assert_eq!(
        session.inspected_position().fen(),
        Session::default().accepted_position().fen()
    );
}

#[test]
fn gm02_playing_a_move_returns_to_live_view() {
    let mut session = Session::default();
    session.play_coordinate_move("e2e4").expect("legal move");
    session.inspect_ply(0).expect("inspect");
    session.play_coordinate_move("e7e5").expect("legal move");
    assert_eq!(session.inspected_index(), None);
    assert_eq!(session.history().len(), 2);
}

#[test]
fn gm02_inspecting_beyond_history_is_rejected() {
    let mut session = Session::default();
    assert!(session.inspect_ply(1).is_err());
}

#[test]
fn gm02_importing_fen_resets_history() {
    let mut session = Session::default();
    session.play_coordinate_move("e2e4").expect("legal move");
    session
        .import_fen("7k/8/8/8/8/8/8/K7 w - - 0 1")
        .expect("valid fen");
    assert!(session.history().is_empty());
    assert_eq!(session.inspected_index(), None);
}

#[test]
fn gm01_illegal_move_is_rejected_without_history_change() {
    let mut session = Session::default();
    assert!(session.play_coordinate_move("e2e5").is_err());
    assert!(session.history().is_empty());
}
