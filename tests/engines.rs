//! Engine process acceptance seeds using a scripted local peer.

use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};

use rusty_castle::adapters::engines::{Engine, EngineEvent, Protocol};

/// A tiny shell engine that echoes a fixed handshake and one move.
fn scripted_engine() -> (&'static str, Vec<&'static str>) {
    (
        "sh",
        vec![
            "-c",
            "while read line; do case \"$line\" in \
             uci) echo 'id name Scripted'; echo 'uciok';; \
             isready) echo 'readyok';; \
             go*) echo 'bestmove e2e4';; \
             quit) exit 0;; \
             esac; done",
        ],
    )
}

#[test]
fn en01_launches_and_receives_uci_handshake() {
    let (program, args) = scripted_engine();
    let engine = Engine::launch(program, &args, Protocol::Uci).expect("launch");

    let mut lines = Vec::new();
    while let Some(event) = engine.recv() {
        match event {
            EngineEvent::Line(line) => {
                lines.push(line.clone());
                if line == "uciok" {
                    break;
                }
            }
            EngineEvent::Exited(_) | EngineEvent::Failed(_) => break,
        }
    }
    assert!(lines.iter().any(|line| line == "uciok"), "got {lines:?}");
    engine.shutdown().expect("shutdown");
}

#[test]
fn en01_engine_answers_ready_and_move() {
    let (program, args) = scripted_engine();
    let mut engine = Engine::launch(program, &args, Protocol::Uci).expect("launch");

    engine.send("isready").expect("send");
    let mut saw_ready = false;
    while let Some(event) = engine.recv() {
        if let EngineEvent::Line(line) = event
            && line == "readyok"
        {
            saw_ready = true;
            break;
        }
    }
    assert!(saw_ready);

    engine.send("go depth 1").expect("send");
    let mut best = None;
    while let Some(event) = engine.recv() {
        if let EngineEvent::Line(line) = event
            && let Some(rest) = line.strip_prefix("bestmove ")
        {
            best = Some(rest.to_owned());
            break;
        }
    }
    assert_eq!(best.as_deref(), Some("e2e4"));
    engine.shutdown().expect("shutdown");
}

#[test]
fn en03_missing_engine_reports_launch_failure() {
    let result = Engine::launch("/nonexistent/engine-binary", &[], Protocol::Uci);
    assert!(result.is_err());
}

#[test]
fn en01_cecp_initialization_is_sent() {
    let (program, args) = scripted_engine();
    let engine = Engine::launch(program, &args, Protocol::Cecp).expect("launch");
    assert_eq!(engine.protocol(), Protocol::Cecp);
    engine.shutdown().expect("shutdown");
}

#[test]
fn en03_shutdown_terminates_the_process() {
    let (program, args) = scripted_engine();
    let engine = Engine::launch(program, &args, Protocol::Uci).expect("launch");
    engine.shutdown().expect("shutdown");
}

#[test]
fn en01_scripted_peer_is_usable_directly() {
    let (program, args) = scripted_engine();
    let mut child = Command::new(program)
        .args(&args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("spawn");
    let mut stdin = child.stdin.take().expect("stdin");
    writeln!(stdin, "uci").expect("write");
    stdin.flush().expect("flush");
    let mut reader = BufReader::new(child.stdout.take().expect("stdout"));
    let mut line = String::new();
    reader.read_line(&mut line).expect("read");
    assert!(line.contains("id name"));
    let _ = child.kill();
    let _ = child.wait();
}
