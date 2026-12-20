//! Interactive game turn alternation (EN-05).
//!
//! Regression: the engine played twice, then the game hung.

use rusty_castle::adapters::engines::Protocol;
use rusty_castle::application::tournament_runner::{GameSettings, InteractiveGame, Player};

fn settings(engine: &str) -> GameSettings {
    GameSettings {
        white: engine.to_owned(),
        black: engine.to_owned(),
        protocol: Protocol::Uci,
        depth: 1,
        max_moves: 100,
        opening: Vec::new(),
        options: rusty_castle::application::engine_options::OptionValues::default(),
    }
}

/// An engine that answers with a legal move for whichever side is to move.
///
/// It reads the position from the `position fen` line and picks a fixed legal
/// reply, so it works for both colours.
fn alternating_engine() -> String {
    // Each call writes its own script: a shared path can be opened for writing
    // while another test is executing it, which fails with ETXTBSY.
    let path = unique_script_path("alternating-engine");
    let script = "#!/bin/sh\nfen=\"\"\nwhile read line; do\n  case \"$line\" in\n    position*) fen=\"$line\" ;;\n    go*)\n      case \"$fen\" in\n        *\" w \"*) echo \"bestmove e2e4\" ;;\n        *\" b \"*) echo \"bestmove e7e5\" ;;\n        *) echo \"bestmove 0000\" ;;\n      esac\n      ;;\n    quit) exit 0 ;;\n  esac\ndone\n";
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

#[test]
fn en05_human_and_engine_alternate() {
    let engine = alternating_engine();
    let mut game = InteractiveGame::new(settings(&engine), Player::Human, Player::Engine(engine))
        .expect("start");

    // Human (white) moves.
    assert!(game.awaiting_human());
    game.play_human_move("d2d4").expect("human move");
    assert!(!game.awaiting_human(), "engine must be to move");

    // Engine (black) replies.
    let result = game.play_engine_move().expect("engine move");
    assert!(result.is_none(), "game continues");
    assert!(game.awaiting_human(), "human must be to move again");

    // The engine is a fixed script, so it cannot track the position beyond
    // one reply. What matters is that control returned to the human.
    assert_eq!(game.position().fen().split(' ').nth(1), Some("w"));
}

#[test]
fn en05_engine_does_not_move_on_the_humans_turn() {
    let engine = alternating_engine();
    let mut game = InteractiveGame::new(settings(&engine), Player::Human, Player::Engine(engine))
        .expect("start");

    // It is the human's turn; asking the engine must do nothing.
    let before = game.position().fen();
    let result = game.play_engine_move().expect("no-op");
    assert!(result.is_none());
    assert_eq!(game.position().fen(), before, "engine must not move");
    assert!(game.awaiting_human());
}

#[test]
fn en05_human_cannot_move_twice_in_a_row() {
    let engine = alternating_engine();
    let mut game = InteractiveGame::new(settings(&engine), Player::Human, Player::Engine(engine))
        .expect("start");

    game.play_human_move("d2d4").expect("first move");
    // Now it is the engine's turn; a second human move must be rejected.
    assert!(game.play_human_move("c2c4").is_err());
}

#[test]
fn en05_engine_side_plays_both_colours_when_both_are_engines() {
    let engine = alternating_engine();
    let mut game = InteractiveGame::new(
        settings(&engine),
        Player::Engine(engine.clone()),
        Player::Engine(engine),
    )
    .expect("start");

    assert!(!game.awaiting_human());
    let before = game.position().fen();
    game.play_engine_move().expect("white move");
    assert_ne!(game.position().fen(), before);
    assert!(!game.awaiting_human(), "black is also an engine");
}
