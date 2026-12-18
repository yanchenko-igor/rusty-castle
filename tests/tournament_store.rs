//! Tournament persistence and recovery acceptance seeds (EN-05).

use rusty_castle::adapters::tournament_store::SavedTournament;
use rusty_castle::application::tournament::{Format, GameResult, Pairing, Tournament};

fn names(list: &[&str]) -> Vec<String> {
    list.iter().map(|name| (*name).to_owned()).collect()
}

fn tournament() -> Tournament {
    Tournament::new("Club", names(&["A", "B", "C"]), Format::RoundRobin).expect("valid")
}

#[test]
fn en05_round_trips_through_text() {
    let mut saved = SavedTournament::new(tournament());
    let pairing = saved.tournament.schedule()[0].clone();
    saved.record(pairing, GameResult::WhiteWin).expect("record");

    let text = saved.to_text();
    let reparsed = SavedTournament::from_text(&text).expect("parse");
    assert_eq!(reparsed.tournament.name, "Club");
    assert_eq!(reparsed.tournament.participants, names(&["A", "B", "C"]));
    assert_eq!(reparsed.progress.completed().len(), 1);
}

#[test]
fn en05_reopening_restores_completed_results() {
    let mut saved = SavedTournament::new(tournament());
    let schedule = saved.tournament.schedule();
    saved
        .record(schedule[0].clone(), GameResult::WhiteWin)
        .expect("record");
    saved
        .record(schedule[1].clone(), GameResult::Draw)
        .expect("record");

    let reparsed = SavedTournament::from_text(&saved.to_text()).expect("parse");
    assert_eq!(reparsed.progress.completed().len(), 2);
    assert!(reparsed.progress.is_completed(&schedule[0]));
    assert!(reparsed.progress.is_completed(&schedule[1]));
    assert!(!reparsed.progress.is_completed(&schedule[2]));
}

#[test]
fn en05_next_pairing_skips_completed_games() {
    let mut saved = SavedTournament::new(tournament());
    let schedule = saved.tournament.schedule();
    assert_eq!(saved.next_pairing(), Some(schedule[0].clone()));

    saved
        .record(schedule[0].clone(), GameResult::Draw)
        .expect("record");
    assert_eq!(saved.next_pairing(), Some(schedule[1].clone()));
}

#[test]
fn en05_next_pairing_is_none_when_finished() {
    let mut saved = SavedTournament::new(tournament());
    for pairing in saved.tournament.schedule() {
        saved.record(pairing, GameResult::Draw).expect("record");
    }
    assert_eq!(saved.next_pairing(), None);
}

#[test]
fn en05_cycle_parameters_survive_a_round_trip() {
    let tournament =
        Tournament::new("Cycle", names(&["A", "B"]), Format::Cycle { rounds: 3 }).expect("valid");
    let saved = SavedTournament::new(tournament);
    let reparsed = SavedTournament::from_text(&saved.to_text()).expect("parse");
    assert_eq!(reparsed.tournament.format, Format::Cycle { rounds: 3 });
}

#[test]
fn en05_gauntlet_parameters_survive_a_round_trip() {
    let tournament = Tournament::new(
        "Gauntlet",
        names(&["A", "B", "Boss"]),
        Format::Gauntlet {
            opponents: names(&["Boss"]),
        },
    )
    .expect("valid");
    let saved = SavedTournament::new(tournament);
    let reparsed = SavedTournament::from_text(&saved.to_text()).expect("parse");
    assert_eq!(
        reparsed.tournament.format,
        Format::Gauntlet {
            opponents: names(&["Boss"])
        }
    );
}

#[test]
fn en05_openings_survive_a_round_trip() {
    let mut tournament = tournament();
    tournament.openings = vec!["e2e4 e7e5".to_owned(), "d2d4".to_owned()];
    let saved = SavedTournament::new(tournament);
    let reparsed = SavedTournament::from_text(&saved.to_text()).expect("parse");
    assert_eq!(reparsed.tournament.openings, ["e2e4 e7e5", "d2d4"]);
}

#[test]
fn en05_save_then_load_preserves_progress() {
    let dir = std::env::temp_dir().join("rusty-castle-tournament-test");
    let path = dir.join("tournament.txt");
    let _ = std::fs::remove_dir_all(&dir);

    let mut saved = SavedTournament::new(tournament());
    let pairing = saved.tournament.schedule()[0].clone();
    saved
        .record(pairing.clone(), GameResult::BlackWin)
        .expect("record");
    saved.save(&path).expect("save");

    let loaded = SavedTournament::load(&path).expect("load");
    assert!(loaded.progress.is_completed(&pairing));
    assert_eq!(loaded.progress.completed().len(), 1);

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn en05_malformed_file_is_rejected() {
    assert!(SavedTournament::from_text("garbage").is_err());
    assert!(SavedTournament::from_text("name=X\nparticipants=A,B\n").is_err());
}

#[test]
fn en05_duplicate_results_in_a_file_are_rejected() {
    let text = "version=1\nname=T\nparticipants=A,B\nformat=roundrobin\nopenings=\n\
                game=1|A|B|1-0|\ngame=1|A|B|0-1|\n";
    assert!(SavedTournament::from_text(text).is_err());
}

#[test]
fn en05_special_characters_survive_escaping() {
    let tournament = Tournament::new(
        "Name, with = odd | chars",
        names(&["A,1", "B=2"]),
        Format::RoundRobin,
    )
    .expect("valid");
    let saved = SavedTournament::new(tournament);
    let reparsed = SavedTournament::from_text(&saved.to_text()).expect("parse");
    assert_eq!(reparsed.tournament.name, "Name, with = odd | chars");
    assert_eq!(reparsed.tournament.participants, names(&["A,1", "B=2"]));
}

#[test]
fn en05_standings_survive_a_round_trip() {
    let mut saved = SavedTournament::new(tournament());
    let schedule = saved.tournament.schedule();
    saved
        .record(schedule[0].clone(), GameResult::WhiteWin)
        .expect("record");

    let reparsed = SavedTournament::from_text(&saved.to_text()).expect("parse");
    let standings = reparsed
        .progress
        .standings(&reparsed.tournament.participants);
    assert_eq!(standings[0].points, 1.0);
}

#[test]
fn en05_recording_a_duplicate_through_the_store_is_rejected() {
    let mut saved = SavedTournament::new(tournament());
    let pairing: Pairing = saved.tournament.schedule()[0].clone();
    saved
        .record(pairing.clone(), GameResult::Draw)
        .expect("first");
    assert!(saved.record(pairing, GameResult::WhiteWin).is_err());
}
