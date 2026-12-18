//! Engine session: protocol-aware play against a launched engine.

use crate::{
    Error,
    adapters::engines::{Engine, EngineEvent, Protocol},
    domain::Position,
};

/// The result of a UCI handshake.
///
/// A complete handshake means the engine answered `uci` with `uciok` before the
/// deadline. The name, author, and advertised options are included when the
/// engine reports them; they are useful for diagnostics even when the handshake
/// times out.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Handshake {
    pub complete: bool,
    pub name: Option<String>,
    pub author: Option<String>,
    pub options: crate::application::engine_options::OptionSet,
}

/// A live engine game. The engine plays the side opposite the human.
pub struct EngineSession {
    engine: Engine,
    protocol: Protocol,
    engine_plays_black: bool,
    /// Options to send before the first search.
    options: crate::application::engine_options::OptionValues,
    /// Search depth for each move.
    depth: u32,
}

impl EngineSession {
    pub fn launch(program: &str, args: &[&str], protocol: Protocol) -> Result<Self, Error> {
        let engine = Engine::launch(program, args, protocol)?;
        Ok(Self {
            engine,
            protocol,
            engine_plays_black: true,
            options: crate::application::engine_options::OptionValues::default(),
            depth: 4,
        })
    }

    /// Sets the search depth used for each move.
    pub fn set_depth(&mut self, depth: u32) {
        self.depth = depth.max(1);
    }

    pub fn depth(&self) -> u32 {
        self.depth
    }

    /// Sets an engine option, sent before the next search.
    pub fn set_option(&mut self, name: &str, value: &str) {
        self.options.set(name, value);
    }

    /// Replaces the whole option set, e.g. from saved settings.
    pub fn set_options(&mut self, options: crate::application::engine_options::OptionValues) {
        self.options = options;
    }

    /// Performs the UCI handshake and collects the engine's identity.
    ///
    /// Waits for `uciok` with a bounded deadline so a silent engine cannot hang
    /// the caller. A partial response still returns any options and identity
    /// lines received before the timeout.
    pub fn handshake(&mut self) -> Handshake {
        let mut lines = Vec::new();
        let mut result = Handshake::default();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);

        while std::time::Instant::now() < deadline {
            match self.engine.try_recv() {
                Some(crate::adapters::engines::EngineEvent::Line(line)) => {
                    if line == "uciok" {
                        result.complete = true;
                        break;
                    }
                    if let Some(name) = line.strip_prefix("id name ") {
                        result.name = Some(name.trim().to_owned());
                    } else if let Some(author) = line.strip_prefix("id author ") {
                        result.author = Some(author.trim().to_owned());
                    } else if line.starts_with("option ") {
                        lines.push(line);
                    }
                    // Any other line (readyok) is not ours to consume.
                }
                Some(_) => {}
                None => std::thread::sleep(std::time::Duration::from_millis(10)),
            }
        }

        result.options = crate::application::engine_options::OptionSet::parse(&lines);
        result
    }

    /// Reads the options the engine advertises after `uci`.
    ///
    /// Collects `option ...` lines until `uciok`, with a bounded wait so a
    /// silent engine cannot hang the caller.
    pub fn read_options(&mut self) -> crate::application::engine_options::OptionSet {
        self.handshake().options
    }

    /// Sends the configured options to the engine.
    ///
    /// Options the engine does not advertise are skipped, so a saved
    /// configuration stays valid across engines.
    pub fn apply_options(
        &mut self,
        available: &crate::application::engine_options::OptionSet,
    ) -> Result<(), Error> {
        for command in self.options.commands(available) {
            self.engine.send(&command)?;
        }
        Ok(())
    }

    pub fn protocol(&self) -> Protocol {
        self.protocol
    }

    /// Tells the engine the current position and asks for its move.
    pub fn request_move(&mut self, position: &Position) -> Result<(), Error> {
        let depth = self.depth;
        self.request_move_at_depth(position, depth)
    }

    /// Asks for a move at a specific search depth.
    pub fn request_move_at_depth(&mut self, position: &Position, depth: u32) -> Result<(), Error> {
        match self.protocol {
            Protocol::Uci => {
                self.engine.send("ucinewgame")?;
                self.engine
                    .send(&format!("position fen {}", position.fen()))?;
                self.engine.send(&format!("go depth {depth}"))?;
            }
            Protocol::Cecp => {
                self.engine.send("new")?;
                self.engine.send(&format!("setboard {}", position.fen()))?;
                self.engine.send("go")?;
            }
        }
        Ok(())
    }

    /// Asks the engine to analyse a position, collecting score and PVs.
    pub fn request_analysis(&mut self, position: &Position, depth: u32) -> Result<(), Error> {
        match self.protocol {
            Protocol::Uci => {
                self.engine.send("ucinewgame")?;
                self.engine
                    .send(&format!("position fen {}", position.fen()))?;
                self.engine.send(&format!("go depth {depth}"))?;
            }
            Protocol::Cecp => {
                self.engine.send("new")?;
                self.engine.send(&format!("setboard {}", position.fen()))?;
                self.engine.send("analyze")?;
            }
        }
        Ok(())
    }

    /// Drains pending analysis lines into the given accumulator.
    ///
    /// Returns `true` when the engine signalled the end of its search.
    pub fn poll_analysis(&self, analysis: &mut crate::application::analysis::Analysis) -> bool {
        let mut finished = false;
        while let Some(event) = self.engine.try_recv() {
            let EngineEvent::Line(line) = event else {
                continue;
            };
            match self.protocol {
                Protocol::Uci => {
                    if line.starts_with("bestmove") {
                        finished = true;
                        continue;
                    }
                    if let Some((variation, nodes, time)) =
                        crate::application::analysis::parse_uci_info_full(&line)
                    {
                        if let Some(nodes) = nodes {
                            analysis.nodes = Some(nodes);
                        }
                        if let Some(time) = time {
                            analysis.time = Some(time);
                        }
                        crate::application::analysis::merge(analysis, variation);
                    }
                }
                Protocol::Cecp => {
                    if let Some(variation) =
                        crate::application::analysis::parse_cecp_thinking(&line)
                    {
                        crate::application::analysis::merge(analysis, variation);
                    }
                }
            }
        }
        finished
    }

    /// Tells the engine to stop searching and answer with what it has.
    ///
    /// A UCI engine replies to `stop` with `bestmove` for the partial search,
    /// so a deep search can be cut short without losing the game.
    pub fn stop_search(&mut self) -> Result<(), Error> {
        if self.protocol == Protocol::Uci {
            self.engine.send("stop")?;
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
