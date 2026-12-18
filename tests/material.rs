//! Captured pieces and material balance.

use rusty_castle::application::Session;
use rusty_castle::application::material::{Captured, captured, piece_value};

fn play(session: &mut Session, moves: &[&str]) {
    for mv in moves {
        session.play_coordinate_move(mv).expect(mv);
    }
}

#[test]
fn the_start_position_has_no_captures() {
    let session = Session::default();
    assert_eq!(captured(&session), Captured::default());
}

#[test]
fn a_capture_is_credited_to_the_side_that_took_the_piece() {
    let mut session = Session::default();
    play(&mut session, &["e2e4", "d7d5", "e4d5"]);
    let captures = captured(&session);
    assert_eq!(captures.white, ['p']);
    assert!(captures.black.is_empty());
    assert_eq!(captures.white_lead(), Some(1));
    assert_eq!(captures.black_lead(), None);
}

#[test]
fn both_sides_captures_cancel_in_the_material_lead() {
    let mut session = Session::default();
    play(&mut session, &["e2e4", "d7d5", "e4d5", "d8d5"]);
    let captures = captured(&session);
    assert_eq!(captures.white, ['p']);
    assert_eq!(captures.black, ['p']);
    assert_eq!(captures.lead, 0);
}

#[test]
fn captured_pieces_are_ordered_by_value() {
    let mut session = Session::default();
    // White takes the queen first, then a pawn: the display still lists the
    // pawn before the queen.
    session
        .import_fen("4k3/8/8/8/8/2q1p3/1P1P4/4K3 w - - 0 1")
        .expect("fen");
    play(&mut session, &["b2c3", "e8d8", "d2e3"]);
    let captures = captured(&session);
    assert_eq!(captures.white, ['p', 'q']);
    assert_eq!(captures.white_lead(), Some(10));
}

#[test]
fn a_promotion_counts_in_the_material_lead_without_a_capture() {
    let mut session = Session::default();
    session
        .import_fen("8/P7/8/8/8/8/7p/K6k w - - 0 1")
        .expect("fen");
    play(&mut session, &["a7a8q"]);
    let captures = captured(&session);
    assert!(captures.white.is_empty());
    assert!(captures.black.is_empty());
    // Pawn (1) became a queen (9): +8 relative to the start.
    assert_eq!(captures.white_lead(), Some(8));
}

#[test]
fn captures_follow_the_inspected_ply() {
    let mut session = Session::default();
    play(&mut session, &["e2e4", "d7d5", "e4d5"]);
    assert_eq!(captured(&session).white, ['p']);

    session.inspect_ply(1).expect("inspect");
    assert!(captured(&session).white.is_empty());
    assert_eq!(captured(&session).lead, 0);

    session.inspect_ply(2).expect("inspect");
    assert!(captured(&session).white.is_empty());
    assert_eq!(captured(&session).lead, 0);

    session.inspect_ply(3).expect("inspect");
    assert_eq!(captured(&session).white, ['p']);
    assert_eq!(captured(&session).white_lead(), Some(1));
}

#[test]
fn piece_values_match_standard_material() {
    assert_eq!(piece_value('p'), 1);
    assert_eq!(piece_value('n'), 3);
    assert_eq!(piece_value('b'), 3);
    assert_eq!(piece_value('r'), 5);
    assert_eq!(piece_value('q'), 9);
    assert_eq!(piece_value('k'), 0);
}

#[test]
fn streamed_games_recover_captures_from_san() {
    use rusty_castle::domain::Position;

    let mut position = Position::default();
    for san in ["e4", "d5", "exd5"] {
        position = position.play_san(san).expect(san);
    }
    let mut session = Session::default();
    session.start_external_game(Position::default());
    session.replace_external_history(
        &["e4".to_owned(), "d5".to_owned(), "exd5".to_owned()],
        position,
    );

    let captures = captured(&session);
    assert_eq!(captures.white, ['p']);
    assert_eq!(captures.white_lead(), Some(1));
}

#[test]
fn streamed_games_recover_captures_for_both_sides() {
    use rusty_castle::domain::Position;

    let sans = ["e4", "d5", "exd5", "Qxd5", "Nc3", "Qd8"];
    let mut position = Position::default();
    for san in sans {
        position = position.play_san(san).expect(san);
    }
    let mut session = Session::default();
    session.start_external_game(Position::default());
    session.replace_external_history(
        &sans.iter().map(|san| (*san).to_owned()).collect::<Vec<_>>(),
        position,
    );

    let captures = captured(&session);
    assert_eq!(captures.white, ['p'], "White took a black pawn");
    assert_eq!(captures.black, ['p'], "Black took a white pawn");
    assert_eq!(captures.lead, 0);
}

#[test]
fn streamed_tournament_games_with_openings_keep_both_sides_captures() {
    use rusty_castle::domain::Position;

    // 1.e4 e5 2.Nf3 Nc6 3.Bc4 Nf6 4.Ng5 d5 5.exd5 Nxd5
    let opening = ["e4", "e5"];
    let all = [
        "e4", "e5", "Nf3", "Nc6", "Bc4", "Nf6", "Ng5", "d5", "exd5", "Nxd5",
    ];
    let mut post_opening = Position::default();
    for san in opening {
        post_opening = post_opening.play_san(san).expect(san);
    }
    let mut final_position = Position::default();
    for san in all {
        final_position = final_position.play_san(san).expect(san);
    }

    let mut session = Session::default();
    session.start_external_game(post_opening);
    session.replace_external_history(
        &all.iter().map(|san| (*san).to_owned()).collect::<Vec<_>>(),
        final_position,
    );

    let captures = captured(&session);
    assert_eq!(captures.white, ['p'], "White took a black pawn");
    assert_eq!(captures.black, ['p'], "Black took a white pawn");
    assert_eq!(captures.lead, 0);
}
