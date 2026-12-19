//! Engine moves update the move list and record finished games (GM-02).
//!
//! Regression: an engine's move only redrew the board, so the move list stayed
//! stale, checkmate was not shown, and the game never reached the history.

use rusty_castle::application::Session;

#[test]
fn gm02_checkmate_move_is_recorded_with_a_mate_suffix() {
    let mut session = Session::default();
    for mv in ["f2f3", "e7e5", "g2g4", "d8h4"] {
        session.play_coordinate_move(mv).expect("legal move");
    }
    let last = session.history().last().expect("last move");
    assert_eq!(last.san, "Qh4#", "checkmate must carry the mate suffix");
}

#[test]
fn gm02_checkmate_ends_the_game() {
    let mut session = Session::default();
    for mv in ["f2f3", "e7e5", "g2g4", "d8h4"] {
        session.play_coordinate_move(mv).expect("legal move");
    }
    assert!(session.is_game_over());
    assert_eq!(session.outcome().as_deref(), Some("0-1"));
}

#[test]
fn gm02_finished_game_becomes_a_history_entry() {
    let mut session = Session::default();
    for mv in ["f2f3", "e7e5", "g2g4", "d8h4"] {
        session.play_coordinate_move(mv).expect("legal move");
    }
    let entry = session
        .to_history_entry("Local game")
        .expect("a finished game has an entry");
    assert_eq!(entry.result, "0-1");
    assert_eq!(entry.moves.len(), 4);
    assert_eq!(entry.moves.last().map(String::as_str), Some("Qh4#"));
}

#[test]
fn gm02_unfinished_game_has_no_history_entry() {
    let session = Session::default();
    assert!(session.to_history_entry("Local game").is_none());
}

#[test]
fn gm02_history_entry_keeps_a_nonstandard_start() {
    let mut session = Session::default();
    session
        .import_fen("7k/8/8/8/8/8/8/K5R1 w - - 0 1")
        .expect("fen");
    session.play_coordinate_move("a1b2").expect("move");
    let entry = session.to_history_entry("Local game").expect("entry");
    assert_eq!(
        entry.start_fen.as_deref(),
        Some("7k/8/8/8/8/8/8/K5R1 w - - 0 1")
    );
}
