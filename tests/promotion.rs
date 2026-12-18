//! Promotion and legal-move query acceptance seeds.

use rusty_castle::application::Session;
use rusty_castle::domain::Position;

/// White pawn on b7, black king on h8, white king on a1.
const PROMOTION_FEN: &str = "7k/1P6/8/8/8/8/8/K7 w - - 0 1";

#[test]
fn gm01_promotion_is_detected() {
    let position = Position::from_fen(PROMOTION_FEN).expect("valid fen");
    // Board order: b7 is index 9, b8 is index 1.
    assert!(position.is_promotion(9, 1));
    assert!(!position.is_promotion(9, 8), "b7->a7 is not a promotion");
}

#[test]
fn gm01_underpromotion_to_knight_is_legal() {
    let mut session = Session::default();
    session.import_fen(PROMOTION_FEN).expect("import");
    session
        .play_coordinate_move("b7b8n")
        .expect("underpromotion");
    let fen = session.accepted_position().fen();
    assert!(fen.contains('N'), "expected a knight on b8: {fen}");
    assert_eq!(session.history()[0].san, "b8=N");
}

#[test]
fn gm01_promotion_to_queen_is_legal() {
    let mut session = Session::default();
    session.import_fen(PROMOTION_FEN).expect("import");
    session.play_coordinate_move("b7b8q").expect("promotion");
    assert_eq!(session.history()[0].san, "b8=Q+");
}

#[test]
fn gm01_promotion_without_piece_is_rejected() {
    let mut session = Session::default();
    session.import_fen(PROMOTION_FEN).expect("import");
    assert!(session.play_coordinate_move("b7b8").is_err());
}

#[test]
fn gm01_legal_targets_lists_pawn_moves() {
    let position = Position::default();
    // e2 is index 52; it can reach e3 (44) and e4 (36).
    let targets = position.legal_targets(52);
    assert!(targets.contains(&44), "e3 missing: {targets:?}");
    assert!(targets.contains(&36), "e4 missing: {targets:?}");
}

#[test]
fn gm01_legal_targets_empty_for_empty_square() {
    let position = Position::default();
    // e4 is empty at the start.
    assert!(position.legal_targets(36).is_empty());
}

#[test]
fn gm01_is_legal_move_rejects_impossible_moves() {
    let position = Position::default();
    assert!(position.is_legal_move(52, 36), "e2e4 should be legal");
    assert!(!position.is_legal_move(52, 28), "e2e5 should be illegal");
    assert!(!position.is_legal_move(36, 52), "empty square cannot move");
}

#[test]
fn gm01_legal_targets_respect_pins() {
    // White king e1, white rook e2, black rook e8: the rook is pinned.
    let fen = "4r2k/8/8/8/8/8/4R3/4K3 w - - 0 1";
    let position = Position::from_fen(fen).expect("valid fen");
    // e2 is index 52. It may move along the e-file only.
    let targets = position.legal_targets(52);
    assert!(!targets.is_empty());
    for target in targets {
        assert_eq!(target % 8, 4, "pinned rook left the e-file: {target}");
    }
}
