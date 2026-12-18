//! Tournament scheduling and standings acceptance seeds (EN-05).

use rusty_castle::application::tournament::{Format, GameResult, Pairing, Progress, Tournament};

fn names(list: &[&str]) -> Vec<String> {
    list.iter().map(|name| (*name).to_owned()).collect()
}

#[test]
fn en05_round_robin_pairs_everyone_once() {
    let tournament =
        Tournament::new("Test", names(&["A", "B", "C"]), Format::RoundRobin).expect("valid");
    let schedule = tournament.schedule();
    assert_eq!(schedule.len(), 3, "three players means three games");

    // Colours alternate, so compare unordered pairs.
    let mut pairs: Vec<Vec<String>> = schedule
        .iter()
        .map(|pairing| {
            let mut pair = vec![pairing.white.clone(), pairing.black.clone()];
            pair.sort();
            pair
        })
        .collect();
    pairs.sort();
    assert_eq!(
        pairs,
        vec![
            vec!["A".to_owned(), "B".to_owned()],
            vec!["A".to_owned(), "C".to_owned()],
            vec!["B".to_owned(), "C".to_owned()],
        ]
    );
}

#[test]
fn en05_round_robin_has_no_duplicate_pairings() {
    let tournament =
        Tournament::new("Test", names(&["A", "B", "C", "D"]), Format::RoundRobin).expect("valid");
    let schedule = tournament.schedule();
    let mut seen = std::collections::HashSet::new();
    for pairing in &schedule {
        let key = (pairing.white.clone(), pairing.black.clone());
        assert!(seen.insert(key), "duplicate pairing: {pairing:?}");
    }
    assert_eq!(schedule.len(), 6, "four players means six games");
}

#[test]
fn en05_cycle_repeats_the_round_robin() {
    let tournament =
        Tournament::new("Test", names(&["A", "B"]), Format::Cycle { rounds: 3 }).expect("valid");
    let schedule = tournament.schedule();
    assert_eq!(schedule.len(), 3, "one game per cycle");
}

#[test]
fn en05_cycle_alternates_colours() {
    let tournament =
        Tournament::new("Test", names(&["A", "B"]), Format::Cycle { rounds: 2 }).expect("valid");
    let schedule = tournament.schedule();
    assert_eq!(schedule[0].white, "A");
    assert_eq!(schedule[1].white, "B", "colours alternate across cycles");
}

#[test]
fn en05_gauntlet_pairs_each_challenger_with_every_opponent() {
    let tournament = Tournament::new(
        "Test",
        names(&["Challenger1", "Challenger2", "Boss"]),
        Format::Gauntlet {
            opponents: names(&["Boss"]),
        },
    )
    .expect("valid");
    let schedule = tournament.schedule();
    assert_eq!(schedule.len(), 2);
    assert!(schedule.iter().all(|pairing| pairing.black == "Boss"));
}

#[test]
fn en05_gauntlet_opponents_do_not_play_each_other() {
    let tournament = Tournament::new(
        "Test",
        names(&["A", "B", "Boss1", "Boss2"]),
        Format::Gauntlet {
            opponents: names(&["Boss1", "Boss2"]),
        },
    )
    .expect("valid");
    let schedule = tournament.schedule();
    assert_eq!(schedule.len(), 4, "two challengers times two opponents");
    for pairing in &schedule {
        assert!(
            !(pairing.white.starts_with("Boss") && pairing.black.starts_with("Boss")),
            "opponents must not play each other: {pairing:?}"
        );
    }
}

#[test]
fn en05_tournament_needs_two_participants() {
    assert!(Tournament::new("Test", names(&["A"]), Format::RoundRobin).is_err());
}

#[test]
fn en05_duplicate_participants_are_rejected() {
    assert!(Tournament::new("Test", names(&["A", "A"]), Format::RoundRobin).is_err());
}

#[test]
fn en05_gauntlet_opponent_must_be_a_participant() {
    let result = Tournament::new(
        "Test",
        names(&["A", "B"]),
        Format::Gauntlet {
            opponents: names(&["Missing"]),
        },
    );
    assert!(result.is_err());
}

#[test]
fn en05_zero_cycle_rounds_are_rejected() {
    let result = Tournament::new("Test", names(&["A", "B"]), Format::Cycle { rounds: 0 });
    assert!(result.is_err());
}

#[test]
fn en05_standings_award_points() {
    let participants = names(&["A", "B"]);
    let mut progress = Progress::new();
    progress
        .record(
            Pairing {
                round: 1,
                white: "A".to_owned(),
                black: "B".to_owned(),
            },
            GameResult::WhiteWin,
        )
        .expect("record");

    let standings = progress.standings(&participants);
    assert_eq!(standings[0].participant, "A");
    assert_eq!(standings[0].points, 1.0);
    assert_eq!(standings[0].wins, 1);
    assert_eq!(standings[1].points, 0.0);
    assert_eq!(standings[1].losses, 1);
}

#[test]
fn en05_draw_awards_half_a_point_each() {
    let participants = names(&["A", "B"]);
    let mut progress = Progress::new();
    progress
        .record(
            Pairing {
                round: 1,
                white: "A".to_owned(),
                black: "B".to_owned(),
            },
            GameResult::Draw,
        )
        .expect("record");

    let standings = progress.standings(&participants);
    assert_eq!(standings[0].points, 0.5);
    assert_eq!(standings[1].points, 0.5);
    assert_eq!(standings[0].draws, 1);
}

#[test]
fn en05_standings_sort_by_points_then_wins() {
    let participants = names(&["A", "B", "C"]);
    let mut progress = Progress::new();
    // A beats B, B beats C, A beats C.
    for (white, black) in [("A", "B"), ("B", "C"), ("A", "C")] {
        progress
            .record(
                Pairing {
                    round: 1,
                    white: white.to_owned(),
                    black: black.to_owned(),
                },
                GameResult::WhiteWin,
            )
            .expect("record");
    }
    let standings = progress.standings(&participants);
    assert_eq!(standings[0].participant, "A");
    assert_eq!(standings[0].points, 2.0);
    assert_eq!(standings[1].participant, "B");
    assert_eq!(standings[2].participant, "C");
}

#[test]
fn en05_duplicate_result_is_rejected() {
    let mut progress = Progress::new();
    let pairing = Pairing {
        round: 1,
        white: "A".to_owned(),
        black: "B".to_owned(),
    };
    progress
        .record(pairing.clone(), GameResult::Draw)
        .expect("first");
    assert!(progress.record(pairing, GameResult::WhiteWin).is_err());
}

#[test]
fn en05_completed_pairing_is_reported() {
    let mut progress = Progress::new();
    let pairing = Pairing {
        round: 1,
        white: "A".to_owned(),
        black: "B".to_owned(),
    };
    assert!(!progress.is_completed(&pairing));
    progress
        .record(pairing.clone(), GameResult::Draw)
        .expect("record");
    assert!(progress.is_completed(&pairing));
}

#[test]
fn en05_pgn_results_parse() {
    assert_eq!(GameResult::from_pgn("1-0"), Some(GameResult::WhiteWin));
    assert_eq!(GameResult::from_pgn("0-1"), Some(GameResult::BlackWin));
    assert_eq!(GameResult::from_pgn("1/2-1/2"), Some(GameResult::Draw));
    assert_eq!(GameResult::from_pgn("*"), None);
}

#[test]
fn en05_tournament_parameters_are_preserved() {
    let tournament = Tournament::new("Club", names(&["A", "B", "C"]), Format::Cycle { rounds: 2 })
        .expect("valid");
    assert_eq!(tournament.name, "Club");
    assert_eq!(tournament.participants.len(), 3);
    assert_eq!(tournament.format, Format::Cycle { rounds: 2 });
}
