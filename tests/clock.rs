//! Clock acceptance seeds (GM-03). Time is injected, never read from the wall.

use std::time::Duration;

use rusty_castle::application::clock::{Clock, Side, TimeControl};

fn incremental(base_secs: u64, inc_secs: u64) -> TimeControl {
    TimeControl::Incremental {
        base: Duration::from_secs(base_secs),
        increment: Duration::from_secs(inc_secs),
    }
}

#[test]
fn gm03_clock_starts_with_base_time_for_both_sides() {
    let clock = Clock::new(incremental(300, 2), true);
    assert_eq!(clock.remaining(Side::White), Duration::from_secs(300));
    assert_eq!(clock.remaining(Side::Black), Duration::from_secs(300));
    assert_eq!(clock.turn(), Side::White);
    assert!(!clock.is_running());
}

#[test]
fn gm03_tick_does_nothing_while_paused() {
    let mut clock = Clock::new(incremental(300, 0), true);
    clock.tick(Duration::from_secs(10)).expect("paused");
    assert_eq!(clock.remaining(Side::White), Duration::from_secs(300));
}

#[test]
fn gm03_tick_deducts_from_the_side_to_move() {
    let mut clock = Clock::new(incremental(300, 0), true);
    clock.start();
    clock.tick(Duration::from_secs(10)).expect("tick");
    assert_eq!(clock.remaining(Side::White), Duration::from_secs(290));
    assert_eq!(clock.remaining(Side::Black), Duration::from_secs(300));
}

#[test]
fn gm03_increment_is_added_after_a_move() {
    let mut clock = Clock::new(incremental(300, 2), true);
    clock.start();
    clock.tick(Duration::from_secs(10)).expect("tick");
    clock.complete_move();
    // 300 - 10 + 2
    assert_eq!(clock.remaining(Side::White), Duration::from_secs(292));
    assert_eq!(clock.turn(), Side::Black);
}

#[test]
fn gm03_increment_applies_to_the_mover_not_the_opponent() {
    let mut clock = Clock::new(incremental(300, 2), true);
    clock.start();
    clock.tick(Duration::from_secs(5)).expect("tick");
    clock.complete_move();
    assert_eq!(clock.remaining(Side::Black), Duration::from_secs(300));
}

#[test]
fn gm03_per_move_control_resets_the_allowance() {
    let mut clock = Clock::new(TimeControl::PerMove(Duration::from_secs(30)), true);
    clock.start();
    clock.tick(Duration::from_secs(12)).expect("tick");
    assert_eq!(clock.remaining(Side::White), Duration::from_secs(18));
    clock.complete_move();
    assert_eq!(clock.remaining(Side::White), Duration::from_secs(30));
    assert_eq!(clock.turn(), Side::Black);
}

#[test]
fn gm03_timeout_is_reported() {
    let mut clock = Clock::new(incremental(5, 0), true);
    clock.start();
    let result = clock.tick(Duration::from_secs(6));
    assert!(result.is_err(), "expected timeout");
    assert_eq!(clock.remaining(Side::White), Duration::ZERO);
    assert!(!clock.is_running(), "clock stops on timeout");
}

#[test]
fn gm03_exact_time_remaining_is_a_timeout() {
    let mut clock = Clock::new(incremental(5, 0), true);
    clock.start();
    assert!(clock.tick(Duration::from_secs(5)).is_err());
}

#[test]
fn gm03_pause_preserves_remaining_time() {
    let mut clock = Clock::new(incremental(300, 0), true);
    clock.start();
    clock.tick(Duration::from_secs(10)).expect("tick");
    clock.pause();
    clock.tick(Duration::from_secs(10)).expect("paused");
    assert_eq!(clock.remaining(Side::White), Duration::from_secs(290));
}

#[test]
fn gm03_black_can_move_first() {
    let clock = Clock::new(incremental(300, 0), false);
    assert_eq!(clock.turn(), Side::Black);
}

#[test]
fn gm03_side_other_alternates() {
    assert_eq!(Side::White.other(), Side::Black);
    assert_eq!(Side::Black.other(), Side::White);
}

#[test]
fn gm03_time_controls_have_readable_labels() {
    assert_eq!(TimeControl::incremental(300, 0).label(), "5 min");
    assert_eq!(TimeControl::incremental(180, 2).label(), "3 + 2");
    assert_eq!(TimeControl::incremental(900, 10).label(), "15 + 10");
    assert_eq!(TimeControl::per_move(86_400).label(), "1 day");
    assert_eq!(TimeControl::per_move(3 * 86_400).label(), "3 days");
}

#[test]
fn gm03_time_controls_report_their_starting_time() {
    assert_eq!(
        TimeControl::incremental(300, 2).starting_time(),
        Duration::from_secs(300)
    );
    assert_eq!(
        TimeControl::per_move(60).starting_time(),
        Duration::from_secs(60)
    );
}

#[test]
fn gm03_time_controls_round_trip_through_keys() {
    let controls = [
        TimeControl::incremental(300, 0),
        TimeControl::incremental(180, 2),
        TimeControl::per_move(86_400),
    ];
    for control in controls {
        assert_eq!(TimeControl::from_key(&control.to_key()), Some(control));
    }
    assert_eq!(TimeControl::from_key("permove"), None);
    assert_eq!(TimeControl::from_key("incremental:1"), None);
    assert_eq!(TimeControl::from_key("wat:1"), None);
}
