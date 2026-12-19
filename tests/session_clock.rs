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

#[test]
fn gm03_history_records_clock_after_each_move() {
    let mut session = Session::default();
    session.start_clock(incremental(300, 0));
    session.clock_mut().expect("clock").start();
    session
        .clock_mut()
        .expect("clock")
        .tick(Duration::from_secs(5))
        .expect("tick");
    session.play_coordinate_move("e2e4").expect("e4");
    session
        .clock_mut()
        .expect("clock")
        .tick(Duration::from_secs(10))
        .expect("tick");
    session.play_coordinate_move("e7e5").expect("e5");

    let entry = session.to_history_entry("Local game").expect("entry");
    let clock = entry.clock.expect("clock recorded");
    assert_eq!(clock.control, incremental(300, 0));
    assert_eq!(
        clock.after,
        [
            rusty_castle::application::clock::ClockSnapshot {
                white: Duration::from_secs(295),
                black: Duration::from_secs(300),
            },
            rusty_castle::application::clock::ClockSnapshot {
                white: Duration::from_secs(295),
                black: Duration::from_secs(290),
            },
        ]
    );
}

#[test]
fn gm03_reviewing_a_recorded_game_shows_the_clock_at_each_ply() {
    let mut recorded = Session::default();
    recorded.start_clock(incremental(300, 0));
    recorded.clock_mut().expect("clock").start();
    recorded
        .clock_mut()
        .expect("clock")
        .tick(Duration::from_secs(5))
        .expect("tick");
    recorded.play_coordinate_move("e2e4").expect("e4");
    recorded
        .clock_mut()
        .expect("clock")
        .tick(Duration::from_secs(10))
        .expect("tick");
    recorded.play_coordinate_move("e7e5").expect("e5");
    let clock = recorded
        .to_history_entry("Local game")
        .expect("entry")
        .clock
        .expect("clock");

    let mut review = Session::default();
    review.play_san_move("e4").expect("replay e4");
    review.play_san_move("e5").expect("replay e5");
    review.set_recorded_clock(Some(clock));

    let (snapshot, turn) = review.review_clock().expect("review clock");
    assert_eq!(snapshot.white, Duration::from_secs(295));
    assert_eq!(snapshot.black, Duration::from_secs(290));
    assert_eq!(turn, Side::White);

    review.inspect_ply(0).expect("start");
    let (snapshot, turn) = review.review_clock().expect("start clock");
    assert_eq!(snapshot.white, Duration::from_secs(300));
    assert_eq!(snapshot.black, Duration::from_secs(300));
    assert_eq!(turn, Side::White);

    review.inspect_ply(1).expect("after e4");
    let (snapshot, turn) = review.review_clock().expect("first move clock");
    assert_eq!(snapshot.white, Duration::from_secs(295));
    assert_eq!(snapshot.black, Duration::from_secs(300));
    assert_eq!(turn, Side::Black);
}

#[test]
fn gm03_a_history_game_without_clock_data_is_marked_unknown() {
    let mut session = Session::default();
    session.play_san_move("e4").expect("e4");
    session.set_recorded_clock(None);
    assert!(session.is_reviewing_history());
    assert!(session.review_clock().is_none());
}

#[test]
fn gm03_a_timeout_ends_the_game_and_sets_the_result() {
    let mut session = Session::default();
    session.start_clock(incremental(1, 0));
    session.clock_mut().expect("clock").start();
    session.play_coordinate_move("e2e4").expect("e4");
    assert_eq!(
        session.clock().expect("clock").turn(),
        Side::Black,
        "after e4 it is Black's clock"
    );

    let expired = session
        .clock_mut()
        .expect("clock")
        .tick(Duration::from_secs(1));
    assert!(expired.is_err(), "Black should run out of time");
    session.timeout(Side::Black);

    assert!(session.is_game_over());
    assert_eq!(session.outcome().as_deref(), Some("1-0"));
    assert!(
        session.play_coordinate_move("e7e5").is_err(),
        "no move is accepted after the timeout"
    );
    let entry = session.to_history_entry("Local game").expect("recordable");
    assert_eq!(entry.result, "1-0");
}

#[test]
fn gm03_white_timeout_gives_black_the_win() {
    let mut session = Session::default();
    session.start_clock(incremental(1, 0));
    session.clock_mut().expect("clock").start();
    let expired = session
        .clock_mut()
        .expect("clock")
        .tick(Duration::from_secs(1));
    assert!(expired.is_err());
    session.timeout(Side::White);

    assert_eq!(session.outcome().as_deref(), Some("0-1"));
    assert!(session.is_game_over());
}

#[test]
fn gm03_sync_clock_sets_the_host_state() {
    let mut session = Session::default();
    session.start_clock(incremental(300, 0));
    session.clock_mut().expect("clock").start();
    session.sync_clock(
        Duration::from_secs(280),
        Duration::from_secs(290),
        Side::Black,
        true,
    );
    let clock = session.clock().expect("clock");
    assert_eq!(clock.remaining(Side::White), Duration::from_secs(280));
    assert_eq!(clock.remaining(Side::Black), Duration::from_secs(290));
    assert_eq!(clock.turn(), Side::Black);
    assert!(clock.is_running());
}

#[test]
fn gm03_finish_with_a_result_ends_the_game() {
    let mut session = Session::default();
    session.play_coordinate_move("e2e4").expect("e4");
    session.finish_with("0-1");
    assert!(session.is_game_over());
    assert_eq!(session.outcome().as_deref(), Some("0-1"));
    assert!(session.play_coordinate_move("e7e5").is_err());
    assert_eq!(
        session
            .to_history_entry("Online game")
            .expect("entry")
            .result,
        "0-1"
    );
}
