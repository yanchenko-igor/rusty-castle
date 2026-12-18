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
/// Preference keys for engine presets.
const PRESETS_COUNT_KEY: &str = "engine.presets.count";
const PRESET_DEFAULT_KEY: &str = "engine.presets.default";
const PRESET_DEFAULT_ANALYSIS_KEY: &str = "engine.presets.default.analysis";
const PRESET_DEFAULT_OPPONENT_KEY: &str = "engine.presets.default.opponent";
const PRESET_PREFIX: &str = "engine.preset.";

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

/// The purposes an engine preset can be used for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EngineRole {
    Analysis,
    Opponent,
}

impl EngineRole {
    pub fn label(self) -> &'static str {
        match self {
            Self::Analysis => "analysis",
            Self::Opponent => "opponent",
        }
    }
}

/// The purposes a preset is enabled for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum EnginePurpose {
    Analysis,
    Opponent,
    #[default]
    Both,
}

impl EnginePurpose {
    pub fn label(self) -> &'static str {
        match self {
            Self::Analysis => "Analysis",
            Self::Opponent => "Opponent",
            Self::Both => "Both",
        }
    }

    pub fn includes(self, role: EngineRole) -> bool {
        matches!(
            (self, role),
            (Self::Both, _)
                | (Self::Analysis, EngineRole::Analysis)
                | (Self::Opponent, EngineRole::Opponent)
        )
    }

    fn key(self) -> &'static str {
        match self {
            Self::Analysis => "analysis",
            Self::Opponent => "opponent",
            Self::Both => "both",
        }
    }

    fn parse(value: &str) -> Self {
        match value {
            "analysis" => Self::Analysis,
            "opponent" => Self::Opponent,
            _ => Self::Both,
        }
    }
}

/// The default preset for each engine role.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EngineDefaults {
    pub analysis: Option<usize>,
    pub opponent: Option<usize>,
}

impl EngineDefaults {
    pub fn for_role(self, role: EngineRole) -> Option<usize> {
        match role {
            EngineRole::Analysis => self.analysis,
            EngineRole::Opponent => self.opponent,
        }
    }

    pub fn set_role(&mut self, role: EngineRole, index: Option<usize>) {
        match role {
            EngineRole::Analysis => self.analysis = index,
            EngineRole::Opponent => self.opponent = index,
        }
    }

    /// The default preset for a role, if it is still enabled for that role.
    pub fn preset(self, presets: &[EnginePreset], role: EngineRole) -> Option<&EnginePreset> {
        let index = self.for_role(role)?;
        presets
            .get(index)
            .filter(|preset| preset.purpose.includes(role))
    }
}

/// One named engine configuration in the preset list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EnginePreset {
    pub name: String,
    pub purpose: EnginePurpose,
    pub settings: EngineSettings,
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

    /// The saved engine presets, in display order.
    pub fn presets(&self) -> Vec<EnginePreset> {
        let count = self
            .preferences
            .get(PRESETS_COUNT_KEY)
            .and_then(|value| value.parse::<usize>().ok())
            .unwrap_or(0);
        let mut presets = Vec::with_capacity(count);
        for index in 0..count {
            let base = format!("{PRESET_PREFIX}{index}.");
            let name = self
                .preferences
                .get(&format!("{base}name"))
                .unwrap_or("Engine")
                .to_owned();
            let purpose = self
                .preferences
                .get(&format!("{base}purpose"))
                .map(EnginePurpose::parse)
                .unwrap_or_default();
            let command = self
                .preferences
                .get(&format!("{base}command"))
                .unwrap_or_default()
                .to_owned();
            let depth = self
                .preferences
                .get(&format!("{base}depth"))
                .and_then(|value| value.parse::<u32>().ok())
                .unwrap_or(4)
                .clamp(1, 40);
            let options_prefix = format!("{base}option.");
            let mut options = OptionValues::default();
            for (key, value) in self.preferences.iter() {
                if let Some(name) = key.strip_prefix(&options_prefix) {
                    options.set(name, value);
                }
            }
            presets.push(EnginePreset {
                name,
                purpose,
                settings: EngineSettings {
                    command,
                    depth,
                    options,
                },
            });
        }
        presets
    }

    /// The saved default preset for each role.
    ///
    /// The old single default is used as a fallback so existing installations
    /// keep working after the split into analysis and opponent defaults.
    pub fn defaults(&self) -> EngineDefaults {
        let legacy = self
            .preferences
            .get(PRESET_DEFAULT_KEY)
            .and_then(|value| value.parse().ok());
        let read = |key: &str| match self.preferences.get(key) {
            Some(value) => value.parse().ok(),
            None => legacy,
        };
        EngineDefaults {
            analysis: read(PRESET_DEFAULT_ANALYSIS_KEY),
            opponent: read(PRESET_DEFAULT_OPPONENT_KEY),
        }
    }

    /// Replaces the preset list and the default selections.
    pub fn save_presets(
        &mut self,
        presets: &[EnginePreset],
        defaults: EngineDefaults,
    ) -> Result<(), Error> {
        let stale: Vec<String> = self
            .preferences
            .iter()
            .filter(|(key, _)| key.starts_with(PRESET_PREFIX) || key.starts_with("engine.presets."))
            .map(|(key, _)| key.to_owned())
            .collect();
        for key in stale {
            self.preferences.remove(&key);
        }
        self.preferences
            .set(PRESETS_COUNT_KEY, &presets.len().to_string());
        let valid = |index: Option<usize>, role: EngineRole| {
            index.filter(|index| {
                presets
                    .get(*index)
                    .is_some_and(|preset| preset.purpose.includes(role))
            })
        };
        let analysis = valid(defaults.analysis, EngineRole::Analysis);
        let opponent = valid(defaults.opponent, EngineRole::Opponent);
        self.preferences.set(
            PRESET_DEFAULT_ANALYSIS_KEY,
            &analysis.map(|index| index.to_string()).unwrap_or_default(),
        );
        self.preferences.set(
            PRESET_DEFAULT_OPPONENT_KEY,
            &opponent.map(|index| index.to_string()).unwrap_or_default(),
        );
        // Keep the legacy key useful for older builds and migrations.
        self.preferences.set(
            PRESET_DEFAULT_KEY,
            &opponent
                .or(analysis)
                .map(|index| index.to_string())
                .unwrap_or_default(),
        );
        for (index, preset) in presets.iter().enumerate() {
            let base = format!("{PRESET_PREFIX}{index}.");
            self.preferences.set(&format!("{base}name"), &preset.name);
            self.preferences
                .set(&format!("{base}purpose"), preset.purpose.key());
            self.preferences
                .set(&format!("{base}command"), &preset.settings.command);
            self.preferences.set(
                &format!("{base}depth"),
                &preset.settings.depth.clamp(1, 40).to_string(),
            );
            for (name, value) in preset.settings.options.iter() {
                self.preferences.set(&format!("{base}option.{name}"), value);
            }
        }
        self.preferences.save(&self.path)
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
