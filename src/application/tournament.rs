//! Tournament scheduling: round-robin, gauntlet, and cycles.
//!
//! Scheduling is pure: it produces an ordered list of pairings from
//! participants and parameters, with no I/O and no engine involvement.

use crate::Error;

/// A tournament format.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Format {
    /// Every participant plays every other participant.
    RoundRobin,
    /// Every participant plays the gauntlet opponents.
    Gauntlet { opponents: Vec<String> },
    /// Repeated round-robin cycles.
    Cycle { rounds: u32 },
}

/// One scheduled game.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pairing {
    pub round: u32,
    pub white: String,
    pub black: String,
}

/// Tournament parameters, saved so a run can be resumed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tournament {
    pub name: String,
    pub participants: Vec<String>,
    pub format: Format,
    /// Opening moves applied to every game, as UCI text.
    pub openings: Vec<String>,
}

impl Tournament {
    pub fn new(name: &str, participants: Vec<String>, format: Format) -> Result<Self, Error> {
        if participants.len() < 2 {
            return Err(Error::InvalidInput(
                "a tournament needs at least two participants".into(),
            ));
        }
        let mut seen = std::collections::HashSet::new();
        for participant in &participants {
            if !seen.insert(participant) {
                return Err(Error::InvalidInput(format!(
                    "duplicate participant: {participant}"
                )));
            }
        }
        if let Format::Gauntlet { opponents } = &format {
            if opponents.is_empty() {
                return Err(Error::InvalidInput(
                    "a gauntlet needs at least one opponent".into(),
                ));
            }
            for opponent in opponents {
                if !seen.contains(opponent) {
                    return Err(Error::InvalidInput(format!(
                        "gauntlet opponent {opponent} is not a participant"
                    )));
                }
            }
        }
        if let Format::Cycle { rounds } = &format
            && *rounds == 0
        {
            return Err(Error::InvalidInput(
                "a cycle needs at least one round".into(),
            ));
        }
        Ok(Self {
            name: name.to_owned(),
            participants,
            format,
            openings: Vec::new(),
        })
    }

    /// Builds the full schedule.
    pub fn schedule(&self) -> Vec<Pairing> {
        match &self.format {
            Format::RoundRobin => round_robin(&self.participants, 1),
            Format::Cycle { rounds } => round_robin(&self.participants, *rounds),
            Format::Gauntlet { opponents } => gauntlet(&self.participants, opponents),
        }
    }
}

/// Every pair plays once, alternating colours by round.
fn round_robin(participants: &[String], cycles: u32) -> Vec<Pairing> {
    let mut pairings = Vec::new();
    let mut round = 1;
    for _ in 0..cycles {
        for (i, white) in participants.iter().enumerate() {
            for black in participants.iter().skip(i + 1) {
                // Alternate colours so each pair plays both sides across cycles.
                let (white, black) = if round % 2 == 0 {
                    (black.clone(), white.clone())
                } else {
                    (white.clone(), black.clone())
                };
                pairings.push(Pairing {
                    round,
                    white,
                    black,
                });
                round += 1;
            }
        }
    }
    pairings
}

/// Each non-opponent plays every opponent.
fn gauntlet(participants: &[String], opponents: &[String]) -> Vec<Pairing> {
    let mut pairings = Vec::new();
    let mut round = 1;
    for participant in participants {
        if opponents.contains(participant) {
            continue;
        }
        for opponent in opponents {
            pairings.push(Pairing {
                round,
                white: participant.clone(),
                black: opponent.clone(),
            });
            round += 1;
        }
    }
    pairings
}

/// The result of one game.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GameResult {
    WhiteWin,
    BlackWin,
    Draw,
}

impl GameResult {
    /// Points awarded to white and black.
    pub fn points(self) -> (f64, f64) {
        match self {
            Self::WhiteWin => (1.0, 0.0),
            Self::BlackWin => (0.0, 1.0),
            Self::Draw => (0.5, 0.5),
        }
    }

    /// Parses a PGN result string.
    pub fn from_pgn(text: &str) -> Option<Self> {
        match text {
            "1-0" => Some(Self::WhiteWin),
            "0-1" => Some(Self::BlackWin),
            "1/2-1/2" => Some(Self::Draw),
            _ => None,
        }
    }
}

/// A completed game in a tournament.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompletedGame {
    pub pairing: Pairing,
    pub result: GameResult,
    /// The moves played, as SAN, so the game can be reviewed afterwards.
    pub moves: Vec<String>,
}

/// Standings for one participant.
#[derive(Clone, Debug, PartialEq)]
pub struct Standing {
    pub participant: String,
    pub played: u32,
    pub wins: u32,
    pub draws: u32,
    pub losses: u32,
    pub points: f64,
}

/// Accumulates results and computes standings.
#[derive(Clone, Debug, Default)]
pub struct Progress {
    completed: Vec<CompletedGame>,
}

impl Progress {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn completed(&self) -> &[CompletedGame] {
        &self.completed
    }

    /// Records a result. A pairing is only recorded once.
    pub fn record(&mut self, pairing: Pairing, result: GameResult) -> Result<(), Error> {
        self.record_with_moves(pairing, result, Vec::new())
    }

    /// Records a result together with the moves that produced it.
    pub fn record_with_moves(
        &mut self,
        pairing: Pairing,
        result: GameResult,
        moves: Vec<String>,
    ) -> Result<(), Error> {
        if self.completed.iter().any(|game| game.pairing == pairing) {
            return Err(Error::InvalidInput(format!(
                "game {} vs {} already recorded",
                pairing.white, pairing.black
            )));
        }
        self.completed.push(CompletedGame {
            pairing,
            result,
            moves,
        });
        Ok(())
    }

    /// Whether a pairing has already been played.
    pub fn is_completed(&self, pairing: &Pairing) -> bool {
        self.completed.iter().any(|game| &game.pairing == pairing)
    }

    /// Removes results for the given pairings so they can be replayed.
    pub fn invalidate(&mut self, pairings: &[Pairing]) {
        self.completed
            .retain(|game| !pairings.contains(&game.pairing));
    }

    /// Standings sorted by points, then wins, then name.
    pub fn standings(&self, participants: &[String]) -> Vec<Standing> {
        let mut standings: Vec<Standing> = participants
            .iter()
            .map(|participant| Standing {
                participant: participant.clone(),
                played: 0,
                wins: 0,
                draws: 0,
                losses: 0,
                points: 0.0,
            })
            .collect();

        for game in &self.completed {
            let (white_points, black_points) = game.result.points();
            if let Some(standing) = standings
                .iter_mut()
                .find(|standing| standing.participant == game.pairing.white)
            {
                standing.played += 1;
                standing.points += white_points;
                match game.result {
                    GameResult::WhiteWin => standing.wins += 1,
                    GameResult::Draw => standing.draws += 1,
                    GameResult::BlackWin => standing.losses += 1,
                }
            }
            if let Some(standing) = standings
                .iter_mut()
                .find(|standing| standing.participant == game.pairing.black)
            {
                standing.played += 1;
                standing.points += black_points;
                match game.result {
                    GameResult::BlackWin => standing.wins += 1,
                    GameResult::Draw => standing.draws += 1,
                    GameResult::WhiteWin => standing.losses += 1,
                }
            }
        }

        standings.sort_by(|a, b| {
            b.points
                .partial_cmp(&a.points)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then(b.wins.cmp(&a.wins))
                .then(a.participant.cmp(&b.participant))
        });
        standings
    }
}
