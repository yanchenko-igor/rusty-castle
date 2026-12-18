//! Deep searches are cut short rather than failing (EN-05).
//!
//! A UCI engine answers `stop` with `bestmove` for the partial search, so a
//! move that would take too long still yields a legal move.

use rusty_castle::adapters::engines::Protocol;
use rusty_castle::application::engine_session::EngineSession;
use rusty_castle::domain::Position;

fn find_engine() -> Option<String> {
    for candidate in [
        "/usr/sbin/stockfish",
        "/usr/bin/stockfish",
        "/usr/local/bin/stockfish",
    ] {
        if std::path::Path::new(candidate).exists() {
            return Some(candidate.to_owned());
        }
    }
    None
}

#[test]
fn en05_stop_search_yields_a_legal_move() {
    let Some(engine) = find_engine() else {
        eprintln!("skipping: no engine installed");
        return;
    };
    let mut session = EngineSession::launch(&engine, &[], Protocol::Uci).expect("launch");

    // Ask for an effectively unbounded search, then stop it immediately.
    session
        .request_move_at_depth(&Position::default(), 99)
        .expect("request");
    std::thread::sleep(std::time::Duration::from_millis(300));
    session.stop_search().expect("stop");

    // The engine must answer with a move despite the search being cut short.
    let mut found = None;
    for _ in 0..200 {
        if let Some(result) = session.poll_move() {
            found = Some(result);
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }

    let mv = found
        .expect("engine answers after stop")
        .expect("legal move");
    assert!(
        Position::default().play_uci(&mv).is_ok(),
        "the move must be legal: {mv}"
    );

    session.shutdown().expect("shutdown");
}

#[test]
fn en05_stop_search_is_harmless_when_idle() {
    let Some(engine) = find_engine() else {
        eprintln!("skipping: no engine installed");
        return;
    };
    let mut session = EngineSession::launch(&engine, &[], Protocol::Uci).expect("launch");
    // Sending stop with no search running must not error.
    session.stop_search().expect("stop is harmless");
    session.shutdown().expect("shutdown");
}
