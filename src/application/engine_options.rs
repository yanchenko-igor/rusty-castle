//! UCI engine options.
//!
//! An engine advertises its options after `uci`; the application sends the
//! chosen values as `setoption` before the first `go`. Only options the engine
//! actually reports are sent, so an engine that lacks one is unaffected.

use std::collections::BTreeMap;

use crate::Error;

/// The kind of value an option takes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OptionKind {
    /// A free-form string.
    String,
    /// An integer within a range.
    Spin { default: i64, min: i64, max: i64 },
    /// A boolean.
    Check { default: bool },
    /// A button; sending it triggers an action and carries no value.
    Button,
}

/// One option advertised by an engine.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EngineOption {
    pub name: String,
    pub kind: OptionKind,
}

/// The options an engine reported, in the order it reported them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OptionSet {
    options: Vec<EngineOption>,
}

impl OptionSet {
    pub fn new(options: Vec<EngineOption>) -> Self {
        Self { options }
    }

    pub fn options(&self) -> &[EngineOption] {
        &self.options
    }

    pub fn get(&self, name: &str) -> Option<&EngineOption> {
        self.options.iter().find(|option| option.name == name)
    }

    pub fn is_empty(&self) -> bool {
        self.options.is_empty()
    }

    /// Parses the `option name ... type ...` lines an engine prints after `uci`.
    pub fn parse(lines: &[String]) -> Self {
        let mut options = Vec::new();
        for line in lines {
            if let Some(option) = parse_option_line(line) {
                options.push(option);
            }
        }
        Self { options }
    }
}

/// Parses one `option name X type Y ...` line.
pub fn parse_option_line(line: &str) -> Option<EngineOption> {
    let rest = line.strip_prefix("option name ")?;
    let (name, tail) = rest.split_once(" type ")?;
    let mut parts = tail.split_whitespace();
    let kind = match parts.next()? {
        "string" => OptionKind::String,
        "button" => OptionKind::Button,
        "check" => {
            // UCI writes `default true`, not `default=true`.
            let default = match (parts.next(), parts.next()) {
                (Some("default"), Some(value)) => value == "true",
                _ => false,
            };
            OptionKind::Check { default }
        }
        "spin" => {
            let mut default = 0;
            let mut min = 0;
            let mut max = 0;
            // UCI writes `default 1 min 1 max 1024`.
            let mut previous: Option<&str> = None;
            for part in parts {
                match previous.replace(part) {
                    Some("default") => default = part.parse().unwrap_or(0),
                    Some("min") => min = part.parse().unwrap_or(0),
                    Some("max") => max = part.parse().unwrap_or(0),
                    _ => {}
                }
            }
            OptionKind::Spin { default, min, max }
        }
        _ => return None,
    };
    Some(EngineOption {
        name: name.to_owned(),
        kind,
    })
}

/// Values chosen for an engine's options.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OptionValues {
    values: BTreeMap<String, String>,
}

impl OptionValues {
    pub fn set(&mut self, name: &str, value: &str) {
        self.values.insert(name.to_owned(), value.to_owned());
    }

    pub fn get(&self, name: &str) -> Option<&str> {
        self.values.get(name).map(String::as_str)
    }

    pub fn remove(&mut self, name: &str) {
        self.values.remove(name);
    }

    pub fn is_empty(&self) -> bool {
        self.values.is_empty()
    }

    /// The chosen values, in option-name order.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &str)> {
        self.values
            .iter()
            .map(|(name, value)| (name.as_str(), value.as_str()))
    }

    /// Builds the `setoption` commands for the options the engine reported.
    ///
    /// Values for options the engine does not advertise are skipped, so a
    /// saved configuration stays valid across engines.
    pub fn commands(&self, available: &OptionSet) -> Vec<String> {
        let mut commands = Vec::new();
        for (name, value) in &self.values {
            let Some(option) = available.get(name) else {
                continue;
            };
            match option.kind {
                OptionKind::Button => commands.push(format!("setoption name {name}")),
                _ => commands.push(format!("setoption name {name} value {value}")),
            }
        }
        commands
    }

    /// Validates a value against the option's kind.
    pub fn validate(&self, available: &OptionSet) -> Result<(), Error> {
        for (name, value) in &self.values {
            let Some(option) = available.get(name) else {
                continue;
            };
            match option.kind {
                OptionKind::Spin { min, max, .. } => {
                    let parsed: i64 = value
                        .parse()
                        .map_err(|_| Error::InvalidInput(format!("{name} must be a number")))?;
                    if parsed < min || parsed > max {
                        return Err(Error::InvalidInput(format!(
                            "{name} must be between {min} and {max}"
                        )));
                    }
                }
                OptionKind::Check { .. } => {
                    if value != "true" && value != "false" {
                        return Err(Error::InvalidInput(format!("{name} must be true or false")));
                    }
                }
                OptionKind::String | OptionKind::Button => {}
            }
        }
        Ok(())
    }
}

/// The options worth exposing in the UI, with a short description.
pub const CURATED: &[(&str, &str)] = &[
    ("Threads", "Search threads"),
    ("Hash", "Hash table size in MB"),
    ("MultiPV", "Number of principal variations"),
    ("Skill Level", "Playing strength, 0 to 20"),
    ("UCI_LimitStrength", "Limit strength to an Elo rating"),
    ("UCI_Elo", "Target Elo when strength is limited"),
    ("Ponder", "Think during the opponent's time"),
    ("Move Overhead", "Milliseconds reserved for communication"),
    ("UCI_Chess960", "Play Chess960"),
    ("SyzygyPath", "Endgame tablebase directory"),
];
