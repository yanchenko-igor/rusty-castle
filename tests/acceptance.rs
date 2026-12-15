//! Acceptance seeds, intentionally RED until behavior is implemented.
use rs_board::{
    Error,
    adapters::{
        engines::{Protocol, initialization_commands},
        notation,
    },
    application::Session,
};

#[test]
fn gm01_legal_move_updates_position() {
    let mut session = Session::default();
    session.play_coordinate_move("e2e4").expect("legal move");
    assert_eq!(
        session.accepted_position().fen(),
        "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq e3 0 1"
    );
}

#[test]
fn gm02_history_inspection_preserves_live_position() {
    let mut session = Session::default();
    let initial = session.accepted_position().clone();
    session.play_coordinate_move("e2e4").expect("legal move");
    let live = session.accepted_position().clone();
    session.inspect_ply(0).expect("inspect start");
    assert_eq!(session.inspected_position().fen(), initial.fen());
    assert_eq!(session.accepted_position(), &live);
}

#[test]
fn fn01_nonstandard_fen_retains_start() {
    let fen = "7k/8/8/8/8/8/8/K7 w - - 0 1";
    assert_eq!(notation::parse_fen(fen).expect("valid start").fen(), fen);
}

#[test]
fn fn03_rejected_import_reports_error_and_preserves_game() {
    let mut session = Session::default();
    let before = session.accepted_position().clone();
    let result = session.import_fen("not a position");
    assert_eq!(session.accepted_position(), &before);
    assert!(
        matches!(result, Err(Error::InvalidInput(_))),
        "expected invalid input, got {result:?}"
    );
}

#[test]
fn en02_native_uci_initialization() {
    assert_eq!(
        initialization_commands(Protocol::Uci).expect("UCI initialization"),
        ["uci"]
    );
}

#[test]
fn en01_cecp_feature_negotiation() {
    assert_eq!(
        initialization_commands(Protocol::Cecp).expect("CECP initialization"),
        ["xboard", "protover 2"]
    );
}
