//! Restart and new-game acceptance seeds (GM-02).

use std::time::Duration;

use rusty_castle::application::Session;
use rusty_castle::application::clock::TimeControl;

fn played_session() -> Session {
    let mut session = Session::default();
    session.play_coordinate_move("e2e4").expect("e4");
    session.play_coordinate_move("e7e5").expect("e5");
    session
}

#[test]
fn gm02_restart_clears_moves_but_keeps_the_start() {
    let mut session = played_session();
    let start = Session::default().accepted_position().fen();
    session.restart();
    assert!(session.history().is_empty());
    assert_eq!(session.inspected_index(), None);
    assert_eq!(session.accepted_position().fen(), start);
}

#[test]
fn gm02_restart_keeps_an_edited_start_position() {
    let mut session = Session::default();
    session
        .import_fen("7k/8/8/8/8/8/8/K5R1 w - - 0 1")
        .expect("fen");
    session.play_coordinate_move("a1b2").expect("move");
    session.restart();
    assert!(session.history().is_empty());
    assert_eq!(
        session.accepted_position().fen(),
        "7k/8/8/8/8/8/8/K5R1 w - - 0 1"
    );
}

#[test]
fn gm02_restart_clears_the_clock() {
    let mut session = played_session();
    session.start_clock(TimeControl::Incremental {
        base: Duration::from_secs(300),
        increment: Duration::ZERO,
    });
    session.restart();
    assert!(session.clock().is_none());
}

#[test]
fn gm02_restart_clears_variations() {
    let mut session = played_session();
    session.inspect_ply(1).expect("inspect");
    session.play_variation_move("c7c5").expect("variation");
    assert!(session.has_variation());
    session.restart();
    assert!(!session.has_variation());
}

#[test]
fn gm02_new_game_returns_to_the_standard_start() {
    let mut session = Session::default();
    session
        .import_fen("7k/8/8/8/8/8/8/K5R1 w - - 0 1")
        .expect("fen");
    session.play_coordinate_move("a1b2").expect("move");
    session.new_game();
    assert!(session.history().is_empty());
    assert_eq!(
        session.accepted_position().fen(),
        Session::default().accepted_position().fen()
    );
}

#[test]
fn gm02_new_game_clears_the_clock() {
    let mut session = played_session();
    session.start_clock(TimeControl::Incremental {
        base: Duration::from_secs(300),
        increment: Duration::ZERO,
    });
    session.new_game();
    assert!(session.clock().is_none());
}

#[test]
fn gm02_restart_allows_playing_again() {
    let mut session = played_session();
    session.restart();
    session.play_coordinate_move("d2d4").expect("d4");
    assert_eq!(session.history().len(), 1);
    assert_eq!(session.history()[0].san, "d4");
}

#[test]
fn gm02_restart_after_checkmate_clears_the_result() {
    let mut session = Session::default();
    for mv in ["f2f3", "e7e5", "g2g4", "d8h4"] {
        session.play_coordinate_move(mv).expect("legal");
    }
    assert!(session.is_game_over());
    session.restart();
    assert!(!session.is_game_over());
    assert_eq!(session.outcome(), None);
}
