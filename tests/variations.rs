//! Variation and Revert acceptance seeds (GM-02).

use rusty_castle::application::Session;

fn session_with_line() -> Session {
    let mut session = Session::default();
    session.play_coordinate_move("e2e4").expect("e4");
    session.play_coordinate_move("e7e5").expect("e5");
    session
}

#[test]
fn gm02_playing_from_history_starts_a_variation() {
    let mut session = session_with_line();
    session.inspect_ply(1).expect("inspect after e4");
    session.play_variation_move("c7c5").expect("sicilian");
    assert!(session.has_variation());
    assert_eq!(session.variation_base(), Some(1));
    assert_eq!(session.variation_moves().len(), 1);
    assert_eq!(session.variation_moves()[0].san, "c5");
}

#[test]
fn gm02_variation_does_not_change_the_main_line() {
    let mut session = session_with_line();
    let main_before: Vec<String> = session
        .history()
        .iter()
        .map(|record| record.san.clone())
        .collect();

    session.inspect_ply(1).expect("inspect");
    session.play_variation_move("c7c5").expect("variation");

    let main_after: Vec<String> = session
        .history()
        .iter()
        .map(|record| record.san.clone())
        .collect();
    assert_eq!(main_before, main_after);
}

#[test]
fn gm02_revert_restores_the_main_line() {
    let mut session = session_with_line();
    session.inspect_ply(1).expect("inspect");
    session.play_variation_move("c7c5").expect("variation");
    assert!(session.has_variation());

    session.revert_variation().expect("revert");
    assert!(!session.has_variation());
    assert!(session.variation_moves().is_empty());
    assert_eq!(session.history().len(), 2, "main line intact");
}

#[test]
fn gm02_revert_without_variation_is_rejected() {
    let mut session = session_with_line();
    assert!(session.revert_variation().is_err());
}

#[test]
fn gm02_playing_at_the_live_end_extends_the_main_line() {
    let mut session = session_with_line();
    session
        .play_variation_move("g1f3")
        .expect("extends main line");
    assert!(!session.has_variation());
    assert_eq!(session.history().len(), 3);
    assert_eq!(session.history()[2].san, "Nf3");
}

#[test]
fn gm02_variation_move_must_be_legal() {
    let mut session = session_with_line();
    session.inspect_ply(1).expect("inspect");
    // After 1.e4 it is black to move; a white pawn move is illegal.
    assert!(session.play_variation_move("d2d4").is_err());
    assert!(!session.has_variation());
}

#[test]
fn gm02_loading_a_game_clears_any_variation() {
    let mut session = session_with_line();
    session.inspect_ply(1).expect("inspect");
    session.play_variation_move("c7c5").expect("variation");

    let game = rusty_castle::adapters::pgn::Game {
        tags: vec![],
        moves: vec!["d4".to_owned()],
        result: None,
    };
    session.load_game(&game).expect("load");
    assert!(!session.has_variation());
}
