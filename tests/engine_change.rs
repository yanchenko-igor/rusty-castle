//! Engine upgrade versus replacement acceptance seeds (EN-05).

use rusty_castle::application::engine_change::{Change, EngineRef, apply_change};
use rusty_castle::application::tournament::{Format, GameResult, Progress, Tournament};

fn names(list: &[&str]) -> Vec<String> {
    list.iter().map(|name| (*name).to_owned()).collect()
}

fn engine(version: &str) -> EngineRef {
    EngineRef {
        name: "Engine".to_owned(),
        version: version.to_owned(),
    }
}

fn setup() -> (Tournament, Progress) {
    let tournament =
        Tournament::new("T", names(&["A", "B", "C"]), Format::RoundRobin).expect("valid");
    let mut progress = Progress::new();
    for pairing in tournament.schedule() {
        progress.record(pairing, GameResult::Draw).expect("record");
    }
    (tournament, progress)
}

#[test]
fn en05_upgrade_keeps_earlier_results() {
    let (tournament, mut progress) = setup();
    let schedule = tournament.schedule();
    let before = progress.completed().len();

    let replayed = apply_change(
        &Change::Upgrade {
            participant: "A".to_owned(),
            to: engine("2.0"),
        },
        &schedule,
        &mut progress,
    )
    .expect("upgrade");

    assert!(replayed.is_empty(), "upgrade replays nothing");
    assert_eq!(progress.completed().len(), before, "results stand");
}

#[test]
fn en05_replacement_invalidates_earlier_games() {
    let (tournament, mut progress) = setup();
    let schedule = tournament.schedule();

    let replayed = apply_change(
        &Change::Replace {
            participant: "A".to_owned(),
            to: engine("2.0"),
        },
        &schedule,
        &mut progress,
    )
    .expect("replace");

    assert_eq!(
        replayed.len(),
        2,
        "A plays two games in a three-player round robin"
    );
    for pairing in &replayed {
        assert!(
            !progress.is_completed(pairing),
            "replaced game should be rescheduled: {pairing:?}"
        );
    }
}

#[test]
fn en05_replacement_leaves_other_games_intact() {
    let (tournament, mut progress) = setup();
    let schedule = tournament.schedule();

    apply_change(
        &Change::Replace {
            participant: "A".to_owned(),
            to: engine("2.0"),
        },
        &schedule,
        &mut progress,
    )
    .expect("replace");

    // B vs C does not involve A and must survive.
    let bc = schedule
        .iter()
        .find(|pairing| {
            (pairing.white == "B" && pairing.black == "C")
                || (pairing.white == "C" && pairing.black == "B")
        })
        .expect("B vs C exists");
    assert!(progress.is_completed(bc), "unrelated game must stand");
}

#[test]
fn en05_replacement_of_unknown_participant_is_rejected() {
    let (tournament, mut progress) = setup();
    let result = apply_change(
        &Change::Replace {
            participant: "Missing".to_owned(),
            to: engine("2.0"),
        },
        &tournament.schedule(),
        &mut progress,
    );
    assert!(result.is_err());
}

#[test]
fn en05_replaced_games_can_be_replayed() {
    let (tournament, mut progress) = setup();
    let schedule = tournament.schedule();

    let replayed = apply_change(
        &Change::Replace {
            participant: "A".to_owned(),
            to: engine("2.0"),
        },
        &schedule,
        &mut progress,
    )
    .expect("replace");

    for pairing in replayed {
        progress
            .record(pairing, GameResult::WhiteWin)
            .expect("replay");
    }
    assert_eq!(progress.completed().len(), 3, "all games recorded again");
}

#[test]
fn en05_upgrade_does_not_change_standings() {
    let (tournament, mut progress) = setup();
    let before = progress.standings(&tournament.participants);

    apply_change(
        &Change::Upgrade {
            participant: "A".to_owned(),
            to: engine("2.0"),
        },
        &tournament.schedule(),
        &mut progress,
    )
    .expect("upgrade");

    let after = progress.standings(&tournament.participants);
    assert_eq!(before, after);
}

#[test]
fn en05_replacement_changes_standings() {
    let (tournament, mut progress) = setup();
    let schedule = tournament.schedule();

    apply_change(
        &Change::Replace {
            participant: "A".to_owned(),
            to: engine("2.0"),
        },
        &schedule,
        &mut progress,
    )
    .expect("replace");

    let standings = progress.standings(&tournament.participants);
    let a = standings
        .iter()
        .find(|standing| standing.participant == "A")
        .expect("A present");
    assert_eq!(a.played, 0, "A's games were invalidated");
}
