//! Session clock integration acceptance seeds (GM-03).

use std::time::Duration;

use rusty_castle::application::Session;
use rusty_castle::application::clock::{Side, TimeControl};

fn incremental(base: u64, inc: u64) -> TimeControl {
    TimeControl::Incremental {
        base: Duration::from_secs(base),
        increment: Duration::from_secs(inc),
    }
}

#[test]
fn gm03_session_clock_starts_on_the_side_to_move() {
    let mut session = Session::default();
    session.start_clock(incremental(300, 0));
    let clock = session.clock().expect("clock");
    assert_eq!(clock.turn(), Side::White);
    assert_eq!(clock.remaining(Side::White), Duration::from_secs(300));
}

#[test]
fn gm03_playing_a_move_switches_the_clock() {
    let mut session = Session::default();
    session.start_clock(incremental(300, 0));
    session.play_coordinate_move("e2e4").expect("e4");
    let clock = session.clock().expect("clock");
    assert_eq!(clock.turn(), Side::Black);
}

#[test]
fn gm03_increment_applies_through_the_session() {
    let mut session = Session::default();
    session.start_clock(incremental(300, 2));
    session.play_coordinate_move("e2e4").expect("e4");
    let clock = session.clock().expect("clock");
    // No time was ticked, so white keeps 300 plus the 2s increment.
    assert_eq!(clock.remaining(Side::White), Duration::from_secs(302));
}

#[test]
fn gm03_stopping_the_clock_pauses_it() {
    let mut session = Session::default();
    session.start_clock(incremental(300, 0));
    session.clock_mut().expect("clock").start();
    session.stop_clock();
    assert!(!session.clock().expect("clock").is_running());
}

#[test]
fn gm03_no_clock_means_no_clock_operations() {
    let session = Session::default();
    assert!(session.clock().is_none());
}

#[test]
fn gm03_clock_follows_black_to_move_start() {
    let mut session = Session::default();
    session.set_turn(false).expect("black to move");
    session.start_clock(incremental(300, 0));
    assert_eq!(session.clock().expect("clock").turn(), Side::Black);
}
