//! Variant restart and new-game acceptance seeds (GM-04).
//!
//! Regression: Restart and New must keep the board and the selected variant
//! in agreement.

use rusty_castle::application::Session;
use shakmaty::variant::Variant;

#[test]
fn gm04_restart_keeps_the_variant() {
    let mut session = Session::default();
    session.new_variant_game(Variant::Atomic);
    session.play_variant_move("e2e4").expect("move");
    session.restart();

    let variant = session.variant().expect("variant survives restart");
    assert_eq!(variant.variant, Variant::Atomic);
}

#[test]
fn gm04_restart_returns_to_the_variant_start() {
    let mut session = Session::default();
    session.new_variant_game(Variant::Atomic);
    let start = session.variant().expect("variant").fen();
    session.play_variant_move("e2e4").expect("move");
    session.restart();

    let after = session.variant().expect("variant").fen();
    assert_eq!(after, start, "restart must return to the variant start");
}

#[test]
fn gm04_restart_clears_variant_moves() {
    let mut session = Session::default();
    session.new_variant_game(Variant::Crazyhouse);
    session.play_variant_move("e2e4").expect("move");
    session.restart();

    let variant = session.variant().expect("variant");
    let squares = variant.squares();
    // e2 must hold a pawn again after restart.
    assert_eq!(squares[52], Some(('p', true)));
}

#[test]
fn gm04_new_game_clears_the_variant() {
    let mut session = Session::default();
    session.new_variant_game(Variant::Atomic);
    session.play_variant_move("e2e4").expect("move");
    session.new_game();

    assert!(session.variant().is_none(), "New returns to standard chess");
    assert_eq!(
        session.accepted_position().fen(),
        Session::default().accepted_position().fen()
    );
}

#[test]
fn gm04_restart_in_every_variant_keeps_its_identity() {
    for profile in rusty_castle::domain::variants::PROFILES {
        let mut session = Session::default();
        session.new_profile_game(*profile, 0);
        session.restart();

        if profile.chess960 {
            assert!(
                session.is_chess960(),
                "Chess960 lost its identity on restart"
            );
            continue;
        }
        match session.variant() {
            Some(variant) => assert_eq!(
                variant.variant, profile.variant,
                "{} lost its variant on restart",
                profile.name
            ),
            None => assert_eq!(
                profile.variant,
                Variant::Chess,
                "{} lost its variant on restart",
                profile.name
            ),
        }
    }
}

#[test]
fn gm04_restart_after_variant_moves_allows_play_again() {
    let mut session = Session::default();
    session.new_variant_game(Variant::Antichess);
    session.play_variant_move("e2e4").expect("move");
    session.restart();
    session
        .play_variant_move("d2d4")
        .expect("can play after restart");
}
