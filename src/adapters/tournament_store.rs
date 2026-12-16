//! Tournament persistence: save and resume an interrupted run.
//!
//! The saved file records the parameters and every completed result, so a
//! reopened tournament restores both. It is written atomically: a failed write
//! never leaves a truncated file in place.

use std::path::Path;

use crate::{
    Error,
    application::tournament::{CompletedGame, Format, GameResult, Pairing, Progress, Tournament},
};

/// A tournament plus its progress, as persisted.
#[derive(Clone, Debug)]
pub struct SavedTournament {
    pub tournament: Tournament,
    pub progress: Progress,
}

impl SavedTournament {
    pub fn new(tournament: Tournament) -> Self {
        Self {
            tournament,
            progress: Progress::new(),
        }
    }

    /// Serializes to a line-oriented text format.
    pub fn to_text(&self) -> String {
        let mut out = String::new();
        out.push_str("version=1\n");
        out.push_str(&format!("name={}\n", escape(&self.tournament.name)));
        out.push_str(&format!(
            "participants={}\n",
            self.tournament
                .participants
                .iter()
                .map(|name| escape(name))
                .collect::<Vec<_>>()
                .join(",")
        ));
        match &self.tournament.format {
            Format::RoundRobin => out.push_str("format=roundrobin\n"),
            Format::Cycle { rounds } => out.push_str(&format!("format=cycle:{rounds}\n")),
            Format::Gauntlet { opponents } => out.push_str(&format!(
                "format=gauntlet:{}\n",
                opponents
                    .iter()
                    .map(|name| escape(name))
                    .collect::<Vec<_>>()
                    .join(",")
            )),
        }
        out.push_str(&format!(
            "openings={}\n",
            self.tournament
                .openings
                .iter()
                .map(|opening| escape(opening))
                .collect::<Vec<_>>()
                .join(",")
        ));
        for game in self.progress.completed() {
            out.push_str(&format!(
                "game={}|{}|{}|{}|{}\n",
                game.pairing.round,
                escape(&game.pairing.white),
                escape(&game.pairing.black),
                result_code(game.result),
                game.moves
                    .iter()
                    .map(|mv| escape(mv))
                    .collect::<Vec<_>>()
                    .join(" ")
            ));
        }
        out
    }

    /// Parses a saved tournament.
    pub fn from_text(text: &str) -> Result<Self, Error> {
        let mut name = String::new();
        let mut participants = Vec::new();
        let mut format = None;
        let mut openings = Vec::new();
        let mut games = Vec::new();

        for line in text.lines() {
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            match key {
                "name" => name = unescape(value),
                "participants" => {
                    participants = value
                        .split(',')
                        .filter(|part| !part.is_empty())
                        .map(unescape)
                        .collect();
                }
                "format" => format = Some(parse_format(value)?),
                "openings" => {
                    openings = value
                        .split(',')
                        .filter(|part| !part.is_empty())
                        .map(unescape)
                        .collect();
                }
                "game" => {
                    let fields: Vec<&str> = value.split('|').collect();
                    if fields.len() < 4 {
                        return Err(Error::InvalidInput("malformed game record".into()));
                    }
                    let round: u32 = fields[0]
                        .parse()
                        .map_err(|_| Error::InvalidInput("bad round".into()))?;
                    let result = parse_result(fields[3])?;
                    // The fifth field holds the moves, space-separated.
                    let moves = fields
                        .get(4)
                        .map(|field| field.split_whitespace().map(unescape).collect::<Vec<_>>())
                        .unwrap_or_default();
                    games.push(CompletedGame {
                        pairing: Pairing {
                            round,
                            white: unescape(fields[1]),
                            black: unescape(fields[2]),
                        },
                        result,
                        moves,
                    });
                }
                _ => {}
            }
        }

        let format = format.ok_or_else(|| Error::InvalidInput("missing format".into()))?;
        let mut tournament = Tournament::new(&name, participants, format)?;
        tournament.openings = openings;

        let mut progress = Progress::new();
        for game in games {
            // Keep the moves: they are what makes a finished game reviewable.
            progress.record_with_moves(game.pairing, game.result, game.moves)?;
        }

        Ok(Self {
            tournament,
            progress,
        })
    }

    /// Writes the tournament, replacing the destination atomically.
    pub fn save(&self, path: &Path) -> Result<(), Error> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|error| Error::InvalidInput(format!("mkdir failed: {error}")))?;
        }
        let temporary = path.with_extension("tmp");
        std::fs::write(&temporary, self.to_text())
            .map_err(|error| Error::InvalidInput(format!("write failed: {error}")))?;
        std::fs::rename(&temporary, path)
            .map_err(|error| Error::InvalidInput(format!("rename failed: {error}")))
    }

    /// Loads a tournament, preserving the destination on failure.
    pub fn load(path: &Path) -> Result<Self, Error> {
        let text = std::fs::read_to_string(path)
            .map_err(|error| Error::InvalidInput(format!("read failed: {error}")))?;
        Self::from_text(&text)
    }

    /// The next pairing that has not been played.
    pub fn next_pairing(&self) -> Option<Pairing> {
        self.tournament
            .schedule()
            .into_iter()
            .find(|pairing| !self.progress.is_completed(pairing))
    }

    /// Records a result and returns the next pairing.
    pub fn record(&mut self, pairing: Pairing, result: GameResult) -> Result<(), Error> {
        self.progress.record(pairing, result)
    }
}

fn result_code(result: GameResult) -> &'static str {
    match result {
        GameResult::WhiteWin => "1-0",
        GameResult::BlackWin => "0-1",
        GameResult::Draw => "1/2-1/2",
    }
}

fn parse_result(text: &str) -> Result<GameResult, Error> {
    GameResult::from_pgn(text).ok_or_else(|| Error::InvalidInput(format!("bad result: {text}")))
}

fn parse_format(text: &str) -> Result<Format, Error> {
    if text == "roundrobin" {
        return Ok(Format::RoundRobin);
    }
    if let Some(rounds) = text.strip_prefix("cycle:") {
        let rounds: u32 = rounds
            .parse()
            .map_err(|_| Error::InvalidInput("bad cycle rounds".into()))?;
        return Ok(Format::Cycle { rounds });
    }
    if let Some(opponents) = text.strip_prefix("gauntlet:") {
        return Ok(Format::Gauntlet {
            opponents: opponents
                .split(',')
                .filter(|part| !part.is_empty())
                .map(unescape)
                .collect(),
        });
    }
    Err(Error::InvalidInput(format!("unknown format: {text}")))
}

fn escape(text: &str) -> String {
    text.replace('\\', "\\\\")
        .replace('\n', "\\n")
        .replace('|', "\\p")
        .replace(',', "\\c")
        .replace('=', "\\e")
}

fn unescape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(ch) = chars.next() {
        if ch != '\\' {
            out.push(ch);
            continue;
        }
        match chars.next() {
            Some('n') => out.push('\n'),
            Some('p') => out.push('|'),
            Some('c') => out.push(','),
            Some('e') => out.push('='),
            Some('\\') => out.push('\\'),
            Some(other) => out.push(other),
            None => out.push('\\'),
        }
    }
    out
}
