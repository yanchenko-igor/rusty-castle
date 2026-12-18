//! Game-over detection and clock stopping (GM-03).

use std::time::Duration;

use rusty_castle::application::Session;
use rusty_castle::application::clock::TimeControl;

fn incremental(base: u64) -> TimeControl {
    TimeControl::Incremental {
        base: Duration::from_secs(base),
        increment: Duration::ZERO,
    }
}

/// Fool's mate: 1. f3 e5 2. g4 Qh4#.
fn fools_mate() -> Session {
    let mut session = Session::default();
    for mv in ["f2f3", "e7e5", "g2g4", "d8h4"] {
        session.play_coordinate_move(mv).expect("legal move");
    }
    session
}

#[test]
fn gm03_checkmate_is_detected() {
    let session = fools_mate();
    assert!(session.is_game_over());
    assert_eq!(session.outcome().as_deref(), Some("0-1"));
}

#[test]
fn gm03_start_position_is_not_game_over() {
    let session = Session::default();
    assert!(!session.is_game_over());
    assert_eq!(session.outcome(), None);
}

#[test]
fn gm03_clock_stops_on_checkmate() {
    let mut session = Session::default();
    session.start_clock(incremental(300));
    session.clock_mut().expect("clock").start();

    for mv in ["f2f3", "e7e5", "g2g4", "d8h4"] {
        session.play_coordinate_move(mv).expect("legal move");
    }

    let clock = session.clock().expect("clock");
    assert!(!clock.is_running(), "clock must stop after checkmate");
}

#[test]
fn gm03_clock_keeps_running_before_game_over() {
    let mut session = Session::default();
    session.start_clock(incremental(300));
    session.clock_mut().expect("clock").start();
    session.play_coordinate_move("e2e4").expect("e4");
    assert!(session.clock().expect("clock").is_running());
}

#[test]
fn gm03_stalemate_is_game_over() {
    // Black king a8, white king c7, white queen b6: black is stalemated.
    let mut session = Session::default();
    session
        .import_fen("k7/2K5/1Q6/8/8/8/8/8 b - - 0 1")
        .expect("valid fen");
    assert!(session.is_game_over());
    assert_eq!(session.outcome().as_deref(), Some("1/2-1/2"));
}

#[test]
fn gm03_insufficient_material_is_a_draw() {
    let mut session = Session::default();
    session
        .import_fen("7k/8/8/8/8/8/8/K7 w - - 0 1")
        .expect("valid fen");
    assert!(session.is_game_over());
    assert_eq!(session.outcome().as_deref(), Some("1/2-1/2"));
}
