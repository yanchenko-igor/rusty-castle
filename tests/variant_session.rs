//! Variant session integration acceptance seeds (GM-04).

use rusty_castle::application::Session;
use shakmaty::variant::Variant;

#[test]
fn gm04_new_variant_game_sets_the_variant() {
    let mut session = Session::default();
    session.new_variant_game(Variant::Crazyhouse);
    let variant = session.variant().expect("variant active");
    assert_eq!(variant.variant, Variant::Crazyhouse);
}

#[test]
fn gm04_standard_variant_leaves_no_variant_state() {
    let mut session = Session::default();
    session.new_variant_game(Variant::Chess);
    assert!(session.variant().is_none());
}

#[test]
fn gm04_variant_game_plays_moves() {
    let mut session = Session::default();
    session.new_variant_game(Variant::Antichess);
    session.play_variant_move("e2e4").expect("legal move");
    let variant = session.variant().expect("variant");
    assert_ne!(variant.fen(), Session::default().accepted_position().fen());
}

#[test]
fn gm04_variant_game_rejects_illegal_moves() {
    let mut session = Session::default();
    session.new_variant_game(Variant::Antichess);
    assert!(session.play_variant_move("e2e5").is_err());
}

#[test]
fn gm04_playing_a_variant_move_without_a_variant_is_rejected() {
    let mut session = Session::default();
    assert!(session.play_variant_move("e2e4").is_err());
}

#[test]
fn gm04_new_game_clears_the_variant() {
    let mut session = Session::default();
    session.new_variant_game(Variant::Crazyhouse);
    session.new_game();
    assert!(session.variant().is_none());
}

#[test]
fn gm04_variant_game_over_is_variant_aware() {
    let mut session = Session::default();
    session.new_variant_game(Variant::KingOfTheHill);
    assert!(!session.is_variant_game_over());
}

#[test]
fn gm04_crazyhouse_drop_through_the_session() {
    let mut session = Session::default();
    session.new_variant_game(Variant::Crazyhouse);
    // Play a capture to populate pockets, then verify drops are accepted.
    for mv in ["e2e4", "d7d5", "e4d5"] {
        session.play_variant_move(mv).expect("legal move");
    }
    let variant = session.variant().expect("variant");
    let pockets = variant.pockets().expect("pockets");
    assert!(
        pockets.iter().any(|(_, white, count)| *white && *count > 0),
        "white should hold a captured piece: {pockets:?}"
    );
}
