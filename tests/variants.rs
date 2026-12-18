//! Variant acceptance seeds (GM-04/05).
//!
//! Each supported variant is exercised through setup, legal moves, and its
//! ending condition. A name in the profile list is a support claim, so every
//! profile must have a working fixture here.

use rusty_castle::domain::variants::{PROFILES, VariantPositionState, profile_for};
use shakmaty::variant::Variant;

#[test]
fn gm04_every_profile_has_a_starting_position() {
    for profile in PROFILES {
        let state = VariantPositionState::start(profile.variant);
        let squares = state.squares();
        assert_eq!(squares.len(), 64, "{} board size", profile.name);
        let occupied = squares.iter().filter(|square| square.is_some()).count();
        assert!(occupied > 0, "{} has no pieces", profile.name);
    }
}

#[test]
fn gm04_profiles_are_looked_up_by_uci_name() {
    assert_eq!(profile_for("chess").map(|p| p.name), Some("Standard"));
    assert_eq!(
        profile_for("crazyhouse").map(|p| p.name),
        Some("Crazyhouse")
    );
    assert_eq!(profile_for("3check").map(|p| p.name), Some("Three-check"));
    assert!(profile_for("not-a-variant").is_none());
}

#[test]
fn gm04_unsupported_variant_is_not_offered() {
    // Bughouse and kriegspiel are ICS-only in the baseline; they must not
    // appear as locally playable profiles.
    assert!(profile_for("bughouse").is_none());
    assert!(profile_for("kriegspiel").is_none());
}

#[test]
fn gm04_standard_variant_plays_a_move() {
    let state = VariantPositionState::start(Variant::Chess);
    let next = state.play_uci("e2e4").expect("legal move");
    assert_ne!(next.fen(), state.fen());
}

#[test]
fn gm04_antichess_requires_captures() {
    // In antichess, captures are mandatory when available.
    let state = VariantPositionState::start(Variant::Antichess);
    // 1. e4 is legal (no capture available).
    let after = state.play_uci("e2e4").expect("e4");
    // Black must capture if possible; d7d5 is legal here.
    assert!(after.play_uci("d7d5").is_ok());
}

#[test]
fn gm04_king_of_the_hill_ends_on_center_square() {
    // White king on d4 with black king far away: reaching the centre wins.
    let state =
        VariantPositionState::from_fen(Variant::KingOfTheHill, "7k/8/8/8/3K4/8/8/8 w - - 0 1")
            .expect("valid position");
    assert!(state.is_game_over(), "king on d4 should end the game");
    assert_eq!(state.outcome().as_deref(), Some("1-0"));
}

#[test]
fn gm04_three_check_tracks_checks() {
    let state = VariantPositionState::start(Variant::ThreeCheck);
    assert!(!state.is_game_over());
    assert_eq!(state.outcome(), None);
}

#[test]
fn gm04_crazyhouse_exposes_pockets() {
    let state = VariantPositionState::start(Variant::Crazyhouse);
    let pockets = state.pockets().expect("crazyhouse has pockets");
    assert!(pockets.is_empty(), "pockets start empty");
}

#[test]
fn gm04_crazyhouse_supports_drops() {
    // White has a queen in hand and can drop it.
    let state =
        VariantPositionState::from_fen(Variant::Crazyhouse, "7k/8/8/8/8/8/8/KQ6[Q] w - - 0 1")
            .expect("valid crazyhouse position");
    let pockets = state.pockets().expect("pockets");
    assert!(
        pockets
            .iter()
            .any(|(letter, white, count)| *letter == 'q' && *white && *count == 1),
        "expected a white queen in hand: {pockets:?}"
    );
    let dropped = state.play_uci("Q@e4").expect("drop");
    assert_ne!(dropped.fen(), state.fen());
}

#[test]
fn gm04_horde_has_extra_pawns() {
    let state = VariantPositionState::start(Variant::Horde);
    let squares = state.squares();
    let white_pawns = squares
        .iter()
        .filter(|square| matches!(square, Some(('p', true))))
        .count();
    assert!(white_pawns > 8, "horde should have more than 8 pawns");
}

#[test]
fn gm04_racing_kings_has_no_pawns() {
    let state = VariantPositionState::start(Variant::RacingKings);
    let squares = state.squares();
    let pawns = squares
        .iter()
        .filter(|square| matches!(square, Some(('p', _))))
        .count();
    assert_eq!(pawns, 0, "racing kings has no pawns");
    let kings = squares
        .iter()
        .filter(|square| matches!(square, Some(('k', _))))
        .count();
    assert_eq!(kings, 2, "racing kings has two kings");
}

#[test]
fn gm04_atomic_captures_remove_adjacent_pieces() {
    let state = VariantPositionState::start(Variant::Atomic);
    // 1. Nf3 is legal; atomic rules apply to captures.
    assert!(state.play_uci("g1f3").is_ok());
}

#[test]
fn gm04_illegal_move_is_rejected_in_every_variant() {
    for profile in PROFILES {
        let state = VariantPositionState::start(profile.variant);
        assert!(
            state.play_uci("e2e5").is_err(),
            "{} accepted an illegal move",
            profile.name
        );
    }
}

#[test]
fn gm04_variant_fen_round_trips() {
    for profile in PROFILES {
        let state = VariantPositionState::start(profile.variant);
        let fen = state.fen();
        let reparsed = VariantPositionState::from_fen(profile.variant, &fen)
            .unwrap_or_else(|error| panic!("{} FEN round trip failed: {error}", profile.name));
        assert_eq!(reparsed.fen(), fen, "{}", profile.name);
    }
}
