//! Tournament results and review (EN-05).
//!
//! A finished tournament must expose its standings and the moves of every
//! game, so the games can be reviewed afterwards.

use rusty_castle::adapters::engines::Protocol;
use rusty_castle::application::engine_options::OptionValues;
use rusty_castle::application::tournament::{Format, Tournament};
use rusty_castle::application::tournament_run::{Outcome, TournamentRun};
use rusty_castle::application::tournament_runner::GameSettings;

fn tournament() -> Tournament {
    Tournament::new(
        "T",
        vec!["A".to_owned(), "B".to_owned()],
        Format::RoundRobin,
    )
    .expect("valid")
}

fn find_engine() -> Option<String> {
    for candidate in [
        "/usr/sbin/stockfish",
        "/usr/bin/stockfish",
        "/usr/local/bin/stockfish",
    ] {
        if std::path::Path::new(candidate).exists() {
            return Some(candidate.to_owned());
        }
    }
    None
}

fn settings(engine: &str) -> GameSettings {
    GameSettings {
        white: engine.to_owned(),
        black: engine.to_owned(),
        protocol: Protocol::Uci,
        depth: 1,
        max_moves: 6,
        opening: Vec::new(),
        options: OptionValues::default(),
    }
}

fn play_to_end(run: &mut TournamentRun) {
    for _ in 0..20 {
        match run.play_engine_move().expect("move") {
            Outcome::Finished(_) => return,
            _ => continue,
        }
    }
}

#[test]
fn en05_finished_game_keeps_its_moves() {
    let Some(engine) = find_engine() else {
        eprintln!("skipping: no engine installed");
        return;
    };
    let mut run = TournamentRun::new(tournament(), settings(&engine));
    run.start_next().expect("start");
    play_to_end(&mut run);

    let games = run.completed_games();
    assert_eq!(games.len(), 1, "one game finished");
    assert!(
        !games[0].moves.is_empty(),
        "the finished game must keep its moves"
    );
}

#[test]
fn en05_completed_games_are_replayable() {
    let Some(engine) = find_engine() else {
        eprintln!("skipping: no engine installed");
        return;
    };
    let mut run = TournamentRun::new(tournament(), settings(&engine));
    run.start_next().expect("start");
    play_to_end(&mut run);

    let game = &run.completed_games()[0];
    // Replaying the recorded moves must succeed from the standard start.
    let mut session = rusty_castle::application::Session::default();
    for san in &game.moves {
        session
            .play_san_move(san)
            .unwrap_or_else(|error| panic!("move {san} should replay: {error}"));
    }
    assert_eq!(session.history().len(), game.moves.len());
}

#[test]
fn en05_standings_are_available_after_the_tournament() {
    let Some(engine) = find_engine() else {
        eprintln!("skipping: no engine installed");
        return;
    };
    let mut run = TournamentRun::new(tournament(), settings(&engine));
    run.start_next().expect("start");
    play_to_end(&mut run);

    let standings = run.standings();
    assert_eq!(standings.len(), 2);
    let total: f64 = standings.iter().map(|standing| standing.points).sum();
    assert_eq!(total, 1.0, "one game awards one point in total");
}

#[test]
fn en05_results_survive_a_save_and_load() {
    use rusty_castle::adapters::tournament_store::SavedTournament;

    let Some(engine) = find_engine() else {
        eprintln!("skipping: no engine installed");
        return;
    };
    let mut run = TournamentRun::new(tournament(), settings(&engine));
    run.start_next().expect("start");
    play_to_end(&mut run);

    let saved = SavedTournament {
        tournament: run.tournament().clone(),
        progress: run.progress().clone(),
    };
    let reparsed = SavedTournament::from_text(&saved.to_text()).expect("parse");
    let game = &reparsed.progress.completed()[0];
    assert!(
        !game.moves.is_empty(),
        "moves must survive persistence: {game:?}"
    );
}
