//! Durable engine configuration, kept in the preferences file.
//!
//! The engine command, search depth and UCI option values are user choices
//! that should survive a restart. They are stored as plain preference keys so
//! the existing line-oriented file keeps owning all durable settings.

use std::path::PathBuf;

use crate::{
    Error,
    adapters::preferences::{self, Preferences},
    application::engine_options::OptionValues,
};

/// Preference key for the engine command.
pub const COMMAND_KEY: &str = "engine.command";
/// Preference key for the search depth.
pub const DEPTH_KEY: &str = "engine.depth";
/// Prefix for one engine option value, followed by the option name.
const OPTION_PREFIX: &str = "engine.option.";
/// Preference key for the last used play time control.
pub const TIME_CONTROL_KEY: &str = "play.time_control";

/// The engine configuration that survives restarts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EngineSettings {
    pub command: String,
    pub depth: u32,
    pub options: OptionValues,
}

impl Default for EngineSettings {
    fn default() -> Self {
        Self {
            command: String::new(),
            depth: 4,
            options: OptionValues::default(),
        }
    }
}

/// Reads and writes engine settings from the preferences file.
pub struct EngineSettingsStore {
    path: PathBuf,
    preferences: Preferences,
}

impl EngineSettingsStore {
    /// Opens the store, using the default preferences path.
    pub fn open_default() -> Result<Self, Error> {
        Self::open(preferences::default_path())
    }

    /// Opens the store at `path`, creating nothing until the first save.
    pub fn open(path: impl Into<PathBuf>) -> Result<Self, Error> {
        let path = path.into();
        let preferences = Preferences::load(&path)?;
        Ok(Self { path, preferences })
    }

    /// A store that writes to `path` but starts with empty preferences.
    ///
    /// Used as a fallback when the preferences file cannot be read.
    pub fn new(path: impl Into<PathBuf>, preferences: Preferences) -> Self {
        Self {
            path: path.into(),
            preferences,
        }
    }

    /// The saved engine settings, or the defaults when nothing is stored.
    pub fn settings(&self) -> EngineSettings {
        let command = self
            .preferences
            .get(COMMAND_KEY)
            .unwrap_or_default()
            .to_owned();
        let depth = self
            .preferences
            .get(DEPTH_KEY)
            .and_then(|value| value.parse::<u32>().ok())
            .unwrap_or(4)
            .clamp(1, 40);
        let mut options = OptionValues::default();
        for (key, value) in self.preferences.iter() {
            if let Some(name) = key.strip_prefix(OPTION_PREFIX) {
                options.set(name, value);
            }
        }
        EngineSettings {
            command,
            depth,
            options,
        }
    }

    /// A previously stored play time control, if any.
    pub fn time_control(&self) -> Option<String> {
        self.preferences.get(TIME_CONTROL_KEY).map(str::to_owned)
    }

    /// Stores the last used play time control.
    pub fn save_time_control(&mut self, value: &str) -> Result<(), Error> {
        self.preferences.set(TIME_CONTROL_KEY, value);
        self.preferences.save(&self.path)
    }

    /// Saves the engine settings, leaving other preferences untouched.
    pub fn save(&mut self, settings: &EngineSettings) -> Result<(), Error> {
        let stale: Vec<String> = self
            .preferences
            .iter()
            .filter(|(key, _)| key.starts_with(OPTION_PREFIX))
            .map(|(key, _)| key.to_owned())
            .collect();
        for key in stale {
            self.preferences.remove(&key);
        }
        self.preferences.set(COMMAND_KEY, &settings.command);
        self.preferences
            .set(DEPTH_KEY, &settings.depth.clamp(1, 40).to_string());
        for (name, value) in settings.options.iter() {
            self.preferences
                .set(&format!("{OPTION_PREFIX}{name}"), value);
        }
        self.preferences.save(&self.path)
    }
}
