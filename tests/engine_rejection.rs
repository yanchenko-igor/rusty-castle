//! Engine rejection and interruption acceptance seeds (EN-03).

use rusty_castle::adapters::engines::Protocol;
use rusty_castle::application::engine_session::EngineSession;
use rusty_castle::domain::Position;

fn scripted(script: &'static str) -> (&'static str, Vec<&'static str>) {
    ("sh", vec!["-c", script])
}

fn poll_until(session: &EngineSession) -> Option<Result<String, rusty_castle::Error>> {
    for _ in 0..200 {
        if let Some(result) = session.poll_move() {
            return Some(result);
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    None
}

#[test]
fn en03_cecp_illegal_move_is_reported_as_rejection() {
    let (program, args) = scripted(
        "while read line; do case \"$line\" in \
         go*) echo 'Illegal move: e2e4';; \
         quit) exit 0;; \
         esac; done",
    );
    let mut session = EngineSession::launch(program, &args, Protocol::Cecp).expect("launch");
    session.request_move(&Position::default()).expect("request");

    let result = poll_until(&session).expect("engine response");
    match result {
        Err(rusty_castle::Error::IllegalMove(mv)) => assert_eq!(mv, "e2e4"),
        other => panic!("expected rejection, got {other:?}"),
    }
    session.shutdown().expect("shutdown");
}

#[test]
fn en03_engine_exit_is_reported() {
    let (program, args) = scripted("exit 0");
    let mut session = EngineSession::launch(program, &args, Protocol::Uci).expect("launch");
    session.request_move(&Position::default()).expect("request");

    let result = poll_until(&session).expect("engine response");
    assert!(result.is_err(), "expected an error, got {result:?}");
}

#[test]
fn en03_engine_reports_inactive_after_exit() {
    let (program, args) = scripted("exit 0");
    let mut session = EngineSession::launch(program, &args, Protocol::Uci).expect("launch");
    // Give the process a moment to exit.
    std::thread::sleep(std::time::Duration::from_millis(100));
    assert!(!session.is_active(), "engine should be inactive");
}

#[test]
fn en03_engine_reports_active_while_running() {
    let (program, args) =
        scripted("while read line; do case \"$line\" in quit) exit 0;; esac; done");
    let mut session = EngineSession::launch(program, &args, Protocol::Uci).expect("launch");
    assert!(session.is_active(), "engine should be active");
    session.shutdown().expect("shutdown");
}

#[test]
fn en03_uci_does_not_treat_illegal_move_text_as_rejection() {
    // UCI has no rejection message; the line must be ignored, not parsed.
    let (program, args) = scripted(
        "while read line; do case \"$line\" in \
         go*) echo 'Illegal move: e2e4'; echo 'bestmove e7e5';; \
         quit) exit 0;; \
         esac; done",
    );
    let mut session = EngineSession::launch(program, &args, Protocol::Uci).expect("launch");
    session.request_move(&Position::default()).expect("request");

    let result = poll_until(&session).expect("engine response");
    assert_eq!(result.expect("bestmove"), "e7e5");
    session.shutdown().expect("shutdown");
}
