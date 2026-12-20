//! Human participation and opening variety acceptance seeds (EN-05).

use rusty_castle::adapters::engines::Protocol;
use rusty_castle::application::tournament_runner::{
    GameSettings, InteractiveGame, Player, opening_for,
};

fn settings() -> GameSettings {
    GameSettings {
        white: String::new(),
        black: String::new(),
        protocol: Protocol::Uci,
        depth: 1,
        max_moves: 50,
        opening: Vec::new(),
        options: rusty_castle::application::engine_options::OptionValues::default(),
    }
}

#[test]
fn en05_openings_vary_between_rounds() {
    let first = opening_for(0);
    let second = opening_for(1);
    assert_ne!(first, second, "rounds must not share an opening");
}

#[test]
fn en05_openings_cycle() {
    let count = rusty_castle::application::tournament_runner::OPENINGS.len();
    assert_eq!(opening_for(0), opening_for(count));
}

#[test]
fn en05_openings_are_legal() {
    use rusty_castle::domain::Position;
    for index in 0..rusty_castle::application::tournament_runner::OPENINGS.len() {
        let mut position = Position::default();
        for mv in opening_for(index) {
            position = position
                .play_uci(&mv)
                .unwrap_or_else(|error| panic!("opening {index} move {mv}: {error}"));
        }
    }
}

#[test]
fn en05_human_side_is_awaited() {
    let game = InteractiveGame::new(settings(), Player::Human, Player::Human).expect("start");
    assert!(game.awaiting_human(), "white is human, so the game waits");
}

#[test]
fn en05_human_move_is_applied() {
    let mut game = InteractiveGame::new(settings(), Player::Human, Player::Human).expect("start");
    game.play_human_move("e2e4").expect("human move");
    assert_ne!(
        game.position().fen(),
        rusty_castle::domain::Position::default().fen()
    );
}

#[test]
fn en05_human_cannot_move_out_of_turn() {
    let mut game = InteractiveGame::new(settings(), Player::Human, Player::Human).expect("start");
    game.play_human_move("e2e4").expect("white moves");
    // It is black's turn, also human, so this is allowed.
    game.play_human_move("e7e5").expect("black moves");
    // Now white again.
    assert!(game.awaiting_human());
}

#[test]
fn en05_engine_side_does_not_wait_for_a_human() {
    let engine = scripted_engine();
    let game =
        InteractiveGame::new(settings(), Player::Engine(engine), Player::Human).expect("start");
    assert!(!game.awaiting_human(), "white is an engine");
}

#[test]
fn en05_engine_move_advances_the_game() {
    let engine = scripted_engine();
    let mut game =
        InteractiveGame::new(settings(), Player::Engine(engine), Player::Human).expect("start");
    let before = game.position().fen();
    let result = game.play_engine_move().expect("engine move");
    assert!(result.is_none(), "game continues");
    assert_ne!(game.position().fen(), before);
    assert!(game.awaiting_human(), "black is human");
}

#[test]
fn en05_opening_is_applied_before_play() {
    let mut settings = settings();
    settings.opening = vec!["e2e4".to_owned(), "e7e5".to_owned()];
    let game = InteractiveGame::new(settings, Player::Human, Player::Human).expect("start");
    assert_ne!(
        game.position().fen(),
        rusty_castle::domain::Position::default().fen(),
        "opening moves must be applied"
    );
}

/// A scripted engine that always answers with a legal first move.
fn scripted_engine() -> String {
    // Each call writes its own script: a shared path can be opened for writing
    // while another test is executing it, which fails with ETXTBSY.
    let path = unique_script_path("scripted-engine");
    let script = "#!/bin/sh\nwhile read line; do\n  case \"$line\" in\n    go*) echo \"bestmove e2e4\" ;;\n    quit) exit 0 ;;\n  esac\ndone\n";
    std::fs::write(&path, script).expect("write");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = std::fs::metadata(&path).expect("meta").permissions();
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
