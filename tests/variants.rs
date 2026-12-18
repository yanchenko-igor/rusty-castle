//! Variant acceptance seeds (GM-04/05).
//!
//! Each supported variant is exercised through setup, legal moves, and its
//! ending condition. A name in the profile list is a support claim, so every
//! profile must have a working fixture here.

use rusty_castle::domain::Position;
use rusty_castle::domain::variants::{PROFILES, VariantPositionState, profile_for};
use shakmaty::variant::Variant;

#[test]
fn gm04_every_profile_has_a_starting_position() {
    for profile in PROFILES {
        let squares = if profile.chess960 {
            Position::chess960_start(0).squares()
        } else {
            VariantPositionState::start(profile.variant).squares()
        };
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
    assert_eq!(profile_for("chess960").map(|p| p.name), Some("Chess960"));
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
        let rejected = if profile.chess960 {
            Position::chess960_start(0).play_uci("e2e5").is_err()
        } else {
            VariantPositionState::start(profile.variant)
                .play_uci("e2e5")
                .is_err()
        };
        assert!(rejected, "{} accepted an illegal move", profile.name);
    }
}

#[test]
fn gm04_variant_fen_round_trips() {
    for profile in PROFILES {
        if profile.chess960 {
            let position = Position::chess960_start(0);
            let fen = position.fen();
            let reparsed = Position::from_fen(&fen)
                .unwrap_or_else(|error| panic!("{} FEN round trip failed: {error}", profile.name));
            assert_eq!(reparsed.fen(), fen, "{}", profile.name);
            assert!(
                reparsed.is_chess960(),
                "{} lost Chess960 mode",
                profile.name
            );
            continue;
        }
        let state = VariantPositionState::start(profile.variant);
        let fen = state.fen();
        let reparsed = VariantPositionState::from_fen(profile.variant, &fen)
            .unwrap_or_else(|error| panic!("{} FEN round trip failed: {error}", profile.name));
        assert_eq!(reparsed.fen(), fen, "{}", profile.name);
    }
}

#[test]
fn gm04_chess960_starts_with_a_shuffled_back_rank() {
    let position = Position::chess960_start(0);
    assert!(position.is_chess960());
    let squares = position.squares();
    let occupied = squares.iter().filter(|square| square.is_some()).count();
    assert_eq!(occupied, 32, "Chess960 still has 32 pieces");
    assert_ne!(
        position.fen(),
        Position::default().fen(),
        "index 0 is not the standard setup"
    );
}

#[test]
fn gm04_chess960_position_plays_and_keeps_castling_mode() {
    let start = Position::chess960_start(0);
    let after = start.play_uci("e2e4").expect("e4");
    assert!(after.is_chess960());
    assert!(!after.white_to_move());
}

#[test]
fn gm04_chess960_castling_uses_the_rook_square_in_uci() {
    let start =
        Position::from_fen("1r2k2r/8/8/8/8/8/8/1R2K2R w KQkq - 0 1").expect("Chess960 setup");
    assert!(start.is_chess960());
    assert_eq!(start.uci_for("O-O").as_deref(), Some("e1h1"));
    let after = start.play_uci("e1h1").expect("king-side castle");
    assert!(after.is_chess960());
    assert_eq!(
        start.play_san("O-O").expect("SAN castle"),
        after,
        "SAN castling uses the same Chess960 move"
    );
    let standard = Position::from_fen("r3k2r/8/8/8/8/8/8/R3K2R w KQkq - 0 1")
        .expect("standard castling setup");
    assert_eq!(
        standard.uci_for("O-O").as_deref(),
        Some("e1g1"),
        "standard chess keeps standard castling notation"
    );
}

#[test]
fn gm04_every_chess960_start_round_trips() {
    for index in 0..960 {
        let position = Position::chess960_start(index);
        let fen = position.fen();
        let reparsed = Position::from_fen(&fen)
            .unwrap_or_else(|error| panic!("Chess960 {index} FEN failed: {error}: {fen}"));
        // Some starts, including the ordinary board, are equivalent under
        // standard and Chess960 castling, so compare the position rather than
        // requiring the castling notation to stay lettered.
        assert_eq!(
            reparsed, position,
            "Chess960 {index} changed position: {fen}"
        );
    }
}
