//! Tournament runner acceptance seeds (EN-05).
//!
//! Uses scripted shell engines so games are deterministic and need no real
//! chess engine.

use rusty_castle::adapters::engines::Protocol;
use rusty_castle::application::tournament::{Format, GameResult, Progress, Tournament};
use rusty_castle::application::tournament_runner::{GameSettings, play_game, run_tournament};

/// An engine that plays a fixed sequence of moves, one per `go`.
///
/// Writes a small shell script to a temp file so the command has no quoting
/// problems when split on whitespace. The sequence lets a scripted game
/// progress through several legal moves.
fn sequence_engine(moves: &[&str]) -> String {
    let list = moves.join(" ");
    // Each call writes its own script: a shared path can be opened for writing
    // while another test is executing it, which fails with ETXTBSY.
    let path = unique_script_path("sequence-engine");
    let script = format!(
        "#!/bin/sh\nmoves=\"{list}\"\nidx=0\nwhile read line; do\n  case \"$line\" in\n    go*)\n      set -- $moves\n      idx=$((idx+1))\n      eval \"mv=\\${{$idx}}\"\n      if [ -n \"$mv\" ]; then echo \"bestmove $mv\"; else echo \"bestmove 0000\"; fi\n      ;;\n    quit) exit 0 ;;\n  esac\ndone\n",
        list = list
    );
    std::fs::write(&path, script).expect("write engine script");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = std::fs::metadata(&path).expect("metadata").permissions();
        perms.set_mode(0o755);
        std::fs::set_permissions(&path, perms).expect("chmod");
    }
    path.to_string_lossy().into_owned()
}

/// A fresh temp path for a scripted engine, unique per call.
fn unique_script_path(tag: &str) -> std::path::PathBuf {
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let id = NEXT.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!(
        "rusty-castle-{}-{}-{}.sh",
        tag,
        std::process::id(),
        id
    ))
}

fn settings(white: &str, black: &str) -> GameSettings {
    GameSettings {
        white: white.to_owned(),
        black: black.to_owned(),
        protocol: Protocol::Uci,
        depth: 1,
        max_moves: 6,
        opening: Vec::new(),
        options: rusty_castle::application::engine_options::OptionValues::default(),
    }
}

#[test]
fn en05_a_game_reaches_a_result() {
    // Both engines play e2e4/e7e5 style moves; the cap ends the game.
    let result = play_game(&settings(
        &sequence_engine(&["e2e4", "e7e5", "g1f3", "b8c6"]),
        &sequence_engine(&["e7e5", "e2e4", "b8c6", "g1f3"]),
    ))
    .expect("game completes");
    // The result is one of the three legal outcomes.
    assert!(matches!(
        result,
        GameResult::WhiteWin | GameResult::BlackWin | GameResult::Draw
    ));
}

#[test]
fn en05_missing_engine_fails_the_game() {
    let result = play_game(&settings(
        "/nonexistent/engine",
        &sequence_engine(&["e7e5", "e2e4", "b8c6", "g1f3"]),
    ));
    assert!(result.is_err());
}

#[test]
fn en05_empty_engine_command_is_rejected() {
    let result = play_game(&settings(
        "",
        &sequence_engine(&["e7e5", "e2e4", "b8c6", "g1f3"]),
    ));
    assert!(result.is_err());
}

#[test]
fn en05_runner_records_every_scheduled_game() {
    let tournament = Tournament::new(
        "T",
        vec!["A".to_owned(), "B".to_owned()],
        Format::RoundRobin,
    )
    .expect("valid");
    let schedule = tournament.schedule();
    let mut progress = Progress::new();

    let engine = sequence_engine(&["e2e4", "e7e5", "g1f3", "b8c6"]);
    let mut seen = Vec::new();
    run_tournament(
        &settings(&engine, &engine),
        &mut progress,
        &schedule,
        |pairing, _result| seen.push(pairing.clone()),
    )
    .expect("tournament runs");

    assert_eq!(seen.len(), schedule.len());
    assert_eq!(progress.completed().len(), schedule.len());
}

#[test]
fn en05_runner_skips_completed_games() {
    let tournament = Tournament::new(
        "T",
        vec!["A".to_owned(), "B".to_owned()],
        Format::RoundRobin,
    )
    .expect("valid");
    let schedule = tournament.schedule();
    let mut progress = Progress::new();
    progress
        .record(schedule[0].clone(), GameResult::Draw)
        .expect("pre-record");

    let engine = sequence_engine(&["e2e4", "e7e5", "g1f3", "b8c6"]);
    let mut played = 0;
    run_tournament(
        &settings(&engine, &engine),
        &mut progress,
        &schedule,
        |_, _| played += 1,
    )
    .expect("tournament runs");

    assert_eq!(played, 0, "the only game was already completed");
}

#[test]
fn en05_runner_reports_each_result() {
    let tournament = Tournament::new(
        "T",
        vec!["A".to_owned(), "B".to_owned(), "C".to_owned()],
        Format::RoundRobin,
    )
    .expect("valid");
    let schedule = tournament.schedule();
    let mut progress = Progress::new();

    let engine = sequence_engine(&["e2e4", "e7e5", "g1f3", "b8c6"]);
    let mut results = Vec::new();
    run_tournament(
        &settings(&engine, &engine),
        &mut progress,
        &schedule,
        |_, result| results.push(result),
    )
    .expect("tournament runs");

    assert_eq!(results.len(), 3);
}

#[test]
fn en05_standings_are_available_after_a_run() {
    let tournament = Tournament::new(
        "T",
        vec!["A".to_owned(), "B".to_owned()],
        Format::RoundRobin,
    )
    .expect("valid");
    let schedule = tournament.schedule();
    let mut progress = Progress::new();

    let engine = sequence_engine(&["e2e4", "e7e5", "g1f3", "b8c6"]);
    run_tournament(
        &settings(&engine, &engine),
        &mut progress,
        &schedule,
        |_, _| {},
    )
    .expect("tournament runs");

    let standings = progress.standings(&tournament.participants);
    assert_eq!(standings.len(), 2);
    let total: f64 = standings.iter().map(|standing| standing.points).sum();
    assert_eq!(total, 1.0, "one game awards one point in total");
}

#[test]
fn en05_opening_moves_are_part_of_the_recorded_history() {
    use rusty_castle::application::reviewer::line_from_san;
    use rusty_castle::application::tournament_runner::{InteractiveGame, Player};

    let white = sequence_engine(&["g1f3", "f1c4"]);
    let black = sequence_engine(&["b8c6", "g8f6"]);
    let mut game_settings = settings(&white, &black);
    game_settings.opening = vec!["e2e4".to_owned(), "e7e5".to_owned()];
    game_settings.max_moves = 4;
    let mut game = InteractiveGame::new(
        game_settings,
        Player::Engine(white.clone()),
        Player::Engine(black.clone()),
    )
    .expect("game");

    // The opening is part of the game, not hidden context.
    assert_eq!(game.history(), ["e4", "e5"]);
    game.play_engine_move().expect("white move");
    game.play_engine_move().expect("black move");
    assert_eq!(game.history(), ["e4", "e5", "Nf3", "Nc6"]);

    // The recorded game replays in full from the standard starting position.
    let line = line_from_san(None, game.history()).expect("replay");
    assert_eq!(line.moves.len(), 4);
    game.shutdown();
}
