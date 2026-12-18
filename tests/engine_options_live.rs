//! Engine options read from a real engine (EN-01).
//!
//! Skips when no engine is installed.

use rusty_castle::adapters::engines::Protocol;
use rusty_castle::application::engine_session::EngineSession;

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
fn en01_handshake_identifies_a_uci_engine() {
    let Some(engine) = find_engine() else {
        eprintln!("skipping: no engine installed");
        return;
    };
    let mut session = EngineSession::launch(&engine, &[], Protocol::Uci).expect("launch");
    let handshake = session.handshake();

    assert!(
        handshake.complete,
        "the engine should answer uci with uciok"
    );
    assert!(
        handshake
            .name
            .as_deref()
            .is_some_and(|name| !name.is_empty()),
        "the engine should report an id name"
    );
    assert!(
        !handshake.options.is_empty(),
        "the handshake should include the advertised options"
    );

    session.shutdown().expect("shutdown");
}

#[test]
fn en01_reads_options_from_a_real_engine() {
    let Some(engine) = find_engine() else {
        eprintln!("skipping: no engine installed");
        return;
    };
    let mut session = EngineSession::launch(&engine, &[], Protocol::Uci).expect("launch");
    let options = session.read_options();

    assert!(!options.is_empty(), "the engine should report options");
    // Every engine worth using supports these.
    assert!(options.get("Threads").is_some(), "Threads not reported");
    assert!(options.get("Hash").is_some(), "Hash not reported");

    session.shutdown().expect("shutdown");
}

#[test]
fn en01_applies_a_saved_option_without_error() {
    let Some(engine) = find_engine() else {
        eprintln!("skipping: no engine installed");
        return;
    };
    let mut session = EngineSession::launch(&engine, &[], Protocol::Uci).expect("launch");
    let options = session.read_options();

    session.set_option("Threads", "2");
    session
        .apply_options(&options)
        .expect("applying a valid option should succeed");

    session.shutdown().expect("shutdown");
}

#[test]
fn en01_depth_is_configurable() {
    let Some(engine) = find_engine() else {
        eprintln!("skipping: no engine installed");
        return;
    };
    let mut session = EngineSession::launch(&engine, &[], Protocol::Uci).expect("launch");
    assert_eq!(session.depth(), 4, "default depth");

    session.set_depth(12);
    assert_eq!(session.depth(), 12);

    session.set_depth(0);
    assert_eq!(session.depth(), 1, "depth is clamped to at least 1");

    session.shutdown().expect("shutdown");
}
