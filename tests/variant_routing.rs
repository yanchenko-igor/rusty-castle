//! Variant move routing acceptance seeds (GM-04).
//!
//! Regression: after a white move in a variant, black must be able to move.

use rusty_castle::application::Session;
use shakmaty::variant::Variant;

#[test]
fn gm04_black_can_move_after_white_in_atomic() {
    let mut session = Session::default();
    session.new_variant_game(Variant::Atomic);
    session.play_variant_move("e2e4").expect("white move");
    session
        .play_variant_move("e7e5")
        .expect("black must be able to move");
}

#[test]
fn gm04_black_can_move_after_white_in_every_variant() {
    for profile in rusty_castle::domain::variants::PROFILES {
        let mut session = Session::default();
        session.new_variant_game(profile.variant);

        // Derive a legal move from the position rather than assuming one.
        let white = first_legal_move(&session)
            .unwrap_or_else(|| panic!("{} has no legal opening move", profile.name));
        if session.variant().is_some() {
            session
                .play_variant_move(&white)
                .unwrap_or_else(|error| panic!("{} white move failed: {error}", profile.name));
        } else {
            session
                .play_coordinate_move(&white)
                .unwrap_or_else(|error| panic!("{} white move failed: {error}", profile.name));
        }

        let black = first_legal_move(&session)
            .unwrap_or_else(|| panic!("{} black has no legal move", profile.name));
        if session.variant().is_some() {
            session
                .play_variant_move(&black)
                .unwrap_or_else(|error| panic!("{} black move failed: {error}", profile.name));
        } else {
            session
                .play_coordinate_move(&black)
                .unwrap_or_else(|error| panic!("{} black move failed: {error}", profile.name));
        }
    }
}

/// Finds any legal move in the session's current position, as UCI text.
fn first_legal_move(session: &Session) -> Option<String> {
    let squares = match session.variant() {
        Some(variant) => variant.squares(),
        None => session.inspected_position().squares(),
    };
    for (from, piece) in squares.iter().enumerate() {
        if piece.is_none() {
            continue;
        }
        if let Some(to) = session.legal_targets(from).first().copied() {
            let text = format!("{}{}", square_name(from), square_name(to));
            // Promotions need a piece suffix; try the queen.
            if session.is_promotion(from, to) {
                return Some(format!("{text}q"));
            }
            return Some(text);
        }
    }
    None
}

fn square_name(index: usize) -> String {
    let file = (b'a' + (index % 8) as u8) as char;
    let rank = (b'8' - (index / 8) as u8) as char;
    format!("{file}{rank}")
}

#[test]
fn gm04_variant_turn_alternates() {
    let mut session = Session::default();
    session.new_variant_game(Variant::Atomic);
    let start = session.variant().expect("variant").fen();
    session.play_variant_move("e2e4").expect("white");
    let after_white = session.variant().expect("variant").fen();
    assert_ne!(start, after_white);
    session.play_variant_move("e7e5").expect("black");
    let after_black = session.variant().expect("variant").fen();
    assert_ne!(after_white, after_black);
}

#[test]
fn gm04_variant_position_is_the_rendered_position() {
    // The board must show the variant position, not the standard start.
    let mut session = Session::default();
    session.new_variant_game(Variant::Atomic);
    session.play_variant_move("e2e4").expect("white");
    let variant = session.variant().expect("variant");
    let squares = variant.squares();
    // e2 is index 52 in board order; it must be empty after e4.
    assert!(squares[52].is_none(), "e2 should be empty after e4");
    // e4 is index 36; it must hold a white pawn.
    assert_eq!(squares[36], Some(('p', true)));
}
