//! Engine session acceptance seeds.

use rusty_castle::adapters::engines::Protocol;
use rusty_castle::application::engine_session::EngineSession;
use rusty_castle::domain::Position;

fn scripted_uci() -> (&'static str, Vec<&'static str>) {
    (
        "sh",
        vec![
            "-c",
            "while read line; do case \"$line\" in \
             uci) echo 'uciok';; \
             isready) echo 'readyok';; \
             go*) echo 'bestmove e7e5';; \
             quit) exit 0;; \
             esac; done",
        ],
    )
}

#[test]
fn en01_engine_session_returns_a_move() {
    let (program, args) = scripted_uci();
    let mut session = EngineSession::launch(program, &args, Protocol::Uci).expect("launch");
    session
        .request_move(&Position::default())
        .expect("request move");

    let mut found = None;
    for _ in 0..200 {
        if let Some(result) = session.poll_move() {
            found = Some(result);
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert_eq!(found.expect("engine move").expect("ok"), "e7e5");
    session.shutdown().expect("shutdown");
}

#[test]
fn en01_engine_session_reports_protocol() {
    let (program, args) = scripted_uci();
    let session = EngineSession::launch(program, &args, Protocol::Uci).expect("launch");
    assert_eq!(session.protocol(), Protocol::Uci);
    assert!(session.engine_plays_black());
    session.shutdown().expect("shutdown");
}

#[test]
fn en03_engine_session_launch_failure_is_reported() {
    let result = EngineSession::launch("/nonexistent/engine", &[], Protocol::Uci);
    assert!(result.is_err());
}
