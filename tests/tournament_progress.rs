//! Incremental tournament progress acceptance seeds (EN-05).
//!
//! Regression: pressing Run repeatedly must advance the tournament one game at
//! a time, not restart it.

use rusty_castle::application::tournament::{Format, GameResult, Progress, Tournament};

fn tournament() -> Tournament {
    Tournament::new(
        "T",
        vec!["A".to_owned(), "B".to_owned(), "C".to_owned()],
        Format::RoundRobin,
    )
    .expect("valid")
}

/// The next unplayed pairing, as the UI computes it.
fn next_pairing(tournament: &Tournament, progress: &Progress) -> Option<usize> {
    tournament
        .schedule()
        .iter()
        .position(|pairing| !progress.is_completed(pairing))
}

#[test]
fn en05_progress_advances_one_game_at_a_time() {
    let tournament = tournament();
    let schedule = tournament.schedule();
    let mut progress = Progress::new();

    // First press: game 0.
    let index = next_pairing(&tournament, &progress).expect("first game");
    assert_eq!(index, 0);
    progress
        .record(schedule[index].clone(), GameResult::Draw)
        .expect("record");

    // Second press: game 1, not game 0 again.
    let index = next_pairing(&tournament, &progress).expect("second game");
    assert_eq!(index, 1);
    progress
        .record(schedule[index].clone(), GameResult::Draw)
        .expect("record");

    // Third press: game 2.
    let index = next_pairing(&tournament, &progress).expect("third game");
    assert_eq!(index, 2);
    progress
        .record(schedule[index].clone(), GameResult::Draw)
        .expect("record");

    // Fourth press: nothing left.
    assert_eq!(next_pairing(&tournament, &progress), None);
}

#[test]
fn en05_progress_is_not_reset_between_games() {
    let tournament = tournament();
    let schedule = tournament.schedule();
    let mut progress = Progress::new();

    progress
        .record(schedule[0].clone(), GameResult::WhiteWin)
        .expect("record");

    // A second game must not discard the first result.
    progress
        .record(schedule[1].clone(), GameResult::Draw)
        .expect("record");

    assert_eq!(progress.completed().len(), 2);
}

#[test]
fn en05_standings_update_after_each_game() {
    let tournament = tournament();
    let schedule = tournament.schedule();
    let mut progress = Progress::new();

    progress
        .record(schedule[0].clone(), GameResult::WhiteWin)
        .expect("record");
    let after_one = progress.standings(&tournament.participants);
    let leader = after_one[0].participant.clone();
    assert_eq!(after_one[0].points, 1.0);

    progress
        .record(schedule[1].clone(), GameResult::Draw)
        .expect("record");
    let after_two = progress.standings(&tournament.participants);
    assert_eq!(after_two.len(), 3);
    // The leader still has at least one point.
    let leader_standing = after_two
        .iter()
        .find(|standing| standing.participant == leader)
        .expect("leader present");
    assert!(leader_standing.points >= 1.0);
}

#[test]
fn en05_a_new_tournament_starts_with_no_results() {
    let tournament = tournament();
    let progress = Progress::new();
    assert_eq!(progress.completed().len(), 0);
    assert_eq!(next_pairing(&tournament, &progress), Some(0));
}

#[test]
fn en05_remaining_count_decreases() {
    let tournament = tournament();
    let schedule = tournament.schedule();
    let mut progress = Progress::new();

    let remaining = |progress: &Progress| {
        schedule
            .iter()
            .filter(|pairing| !progress.is_completed(pairing))
            .count()
    };

    assert_eq!(remaining(&progress), 3);
    progress
        .record(schedule[0].clone(), GameResult::Draw)
        .expect("record");
    assert_eq!(remaining(&progress), 2);
    progress
        .record(schedule[1].clone(), GameResult::Draw)
        .expect("record");
    assert_eq!(remaining(&progress), 1);
}
