//! Engine session: protocol-aware play against a launched engine.

use crate::{
    Error,
    adapters::engines::{Engine, EngineEvent, Protocol},
    domain::Position,
};

/// A live engine game. The engine plays the side opposite the human.
pub struct EngineSession {
    engine: Engine,
    protocol: Protocol,
    engine_plays_black: bool,
}

impl EngineSession {
    pub fn launch(program: &str, args: &[&str], protocol: Protocol) -> Result<Self, Error> {
        let engine = Engine::launch(program, args, protocol)?;
        Ok(Self {
            engine,
            protocol,
            engine_plays_black: true,
        })
    }

    pub fn protocol(&self) -> Protocol {
        self.protocol
    }

    /// Tells the engine the current position and asks for its move.
    pub fn request_move(&mut self, position: &Position) -> Result<(), Error> {
        match self.protocol {
            Protocol::Uci => {
                self.engine.send("ucinewgame")?;
                self.engine
                    .send(&format!("position fen {}", position.fen()))?;
                self.engine.send("go depth 4")?;
            }
            Protocol::Cecp => {
                self.engine.send("new")?;
                self.engine.send(&format!("setboard {}", position.fen()))?;
                self.engine.send("go")?;
            }
        }
        Ok(())
    }

    /// Polls for the engine's chosen move, if it has produced one.
    pub fn poll_move(&self) -> Option<Result<String, Error>> {
        while let Some(event) = self.engine.try_recv() {
            match event {
                EngineEvent::Line(line) => {
                    // CECP reports rejected moves explicitly.
                    if let Some(rejected) = parse_rejection(&line, self.protocol) {
                        return Some(Err(Error::IllegalMove(rejected)));
                    }
                    if let Some(mv) = parse_bestmove(&line, self.protocol) {
                        return Some(Ok(mv));
                    }
                }
                EngineEvent::Failed(message) => return Some(Err(Error::InvalidInput(message))),
                EngineEvent::Exited(_) => {
                    return Some(Err(Error::InvalidInput("engine exited".into())));
                }
            }
        }
        None
    }

    /// Whether the engine process is still alive.
    pub fn is_active(&mut self) -> bool {
        self.engine.is_alive()
    }

    pub fn engine_plays_black(&self) -> bool {
        self.engine_plays_black
    }

    pub fn shutdown(self) -> Result<(), Error> {
        self.engine.shutdown()
    }
}

fn parse_bestmove(line: &str, protocol: Protocol) -> Option<String> {
    match protocol {
        Protocol::Uci => line
            .strip_prefix("bestmove ")
            .map(|rest| rest.split_whitespace().next().unwrap_or("").to_owned()),
        Protocol::Cecp => line
            .strip_prefix("move ")
            .map(|rest| rest.split_whitespace().next().unwrap_or("").to_owned()),
    }
    .filter(|mv| !mv.is_empty() && mv != "(none)")
}

/// CECP reports a rejected move as `Illegal move: e2e4`.
fn parse_rejection(line: &str, protocol: Protocol) -> Option<String> {
    if protocol != Protocol::Cecp {
        return None;
    }
    line.strip_prefix("Illegal move:")
        .map(|rest| rest.trim().to_owned())
        .filter(|mv| !mv.is_empty())
}
