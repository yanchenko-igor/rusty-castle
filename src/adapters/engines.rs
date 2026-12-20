//! Engine process lifecycle and protocol state machines.
//!
//! UCI and CECP share process management but keep separate protocol logic.
//! All blocking I/O happens on a worker thread; the UI receives events.

use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;

use crate::Error;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Protocol {
    Uci,
    Cecp,
}

impl Protocol {
    pub fn initialization_commands(self) -> Vec<&'static str> {
        match self {
            Self::Uci => vec!["uci"],
            Self::Cecp => vec!["xboard", "protover 2"],
        }
    }
}

/// Events emitted by a running engine.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EngineEvent {
    Line(String),
    Exited(Option<i32>),
    Failed(String),
}

/// A launched engine process with a background reader.
pub struct Engine {
    child: Child,
    stdin: ChildStdin,
    events: Receiver<EngineEvent>,
    protocol: Protocol,
}

impl Engine {
    /// Launches an engine and sends its protocol initialization commands.
    pub fn launch(program: &str, args: &[&str], protocol: Protocol) -> Result<Self, Error> {
        let mut attempt = 0;
        let mut child = loop {
            match Command::new(program)
                .args(args)
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .spawn()
            {
                Ok(child) => break child,
                // ETXTBSY: a script can be briefly open for writing by another
                // process (e.g. a test writing a scripted engine). Retry
                // instead of failing the game.
                Err(error) if error.raw_os_error() == Some(26) && attempt < 20 => {
                    attempt += 1;
                    thread::sleep(std::time::Duration::from_millis(5));
                }
                Err(error) => {
                    return Err(Error::InvalidInput(format!("launch failed: {error}")));
                }
            }
        };

        let stdin = child
            .stdin
            .take()
            .ok_or_else(|| Error::InvalidInput("engine stdin unavailable".into()))?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| Error::InvalidInput("engine stdout unavailable".into()))?;

        let (sender, events) = mpsc::channel();
        spawn_reader(stdout, sender);

        let mut engine = Self {
            child,
            stdin,
            events,
            protocol,
        };
        for command in protocol.initialization_commands() {
            engine.send(command)?;
        }
        Ok(engine)
    }

    pub fn protocol(&self) -> Protocol {
        self.protocol
    }

    /// Sends one line to the engine.
    pub fn send(&mut self, line: &str) -> Result<(), Error> {
        writeln!(self.stdin, "{line}")
            .and_then(|()| self.stdin.flush())
            .map_err(|error| Error::InvalidInput(format!("engine write failed: {error}")))
    }

    /// Non-blocking poll for the next engine event.
    pub fn try_recv(&self) -> Option<EngineEvent> {
        self.events.try_recv().ok()
    }

    /// Whether the engine process is still running.
    pub fn is_alive(&mut self) -> bool {
        matches!(self.child.try_wait(), Ok(None))
    }

    /// Blocks until the next event or the engine closes its output.
    pub fn recv(&self) -> Option<EngineEvent> {
        self.events.recv().ok()
    }

    /// Terminates the engine and reaps it.
    pub fn shutdown(mut self) -> Result<(), Error> {
        let _ = self.child.kill();
        self.child
            .wait()
            .map(|_| ())
            .map_err(|error| Error::InvalidInput(format!("engine wait failed: {error}")))
    }
}

fn spawn_reader(stdout: std::process::ChildStdout, sender: Sender<EngineEvent>) {
    thread::spawn(move || {
        let reader = BufReader::new(stdout);
        for line in reader.lines() {
            match line {
                Ok(line) => {
                    if sender.send(EngineEvent::Line(line)).is_err() {
                        return;
                    }
                }
                Err(error) => {
                    let _ = sender.send(EngineEvent::Failed(error.to_string()));
                    return;
                }
            }
        }
        let _ = sender.send(EngineEvent::Exited(None));
    });
}
