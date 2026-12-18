//! Persistent engine configuration.

use std::path::PathBuf;

use rusty_castle::adapters::engine_settings::{
    EngineDefaults, EnginePreset, EnginePurpose, EngineRole, EngineSettings, EngineSettingsStore,
};
use rusty_castle::adapters::preferences::Preferences;
use rusty_castle::application::engine_options::OptionValues;

fn temp_path(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "rusty-castle-engine-settings-{name}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    dir.join("preferences.conf")
}

fn settings() -> EngineSettings {
    let mut options = OptionValues::default();
    options.set("Threads", "4");
    options.set("Skill Level", "20");
    options.set("SyzygyPath", "/tmp/tb=main");
    EngineSettings {
        command: "/usr/bin/stockfish".to_owned(),
        depth: 12,
        options,
    }
}

#[test]
fn engine_settings_round_trip_through_the_preferences_file() {
    let path = temp_path("roundtrip");
    let mut store = EngineSettingsStore::open(&path).expect("open");
    store.save(&settings()).expect("save");

    let reloaded = EngineSettingsStore::open(&path).expect("reopen").settings();
    assert_eq!(reloaded, settings());

    let _ = std::fs::remove_dir_all(path.parent().expect("parent"));
}

#[test]
fn missing_preferences_give_engine_defaults() {
    let path = temp_path("missing");
    let store = EngineSettingsStore::open(&path).expect("open");
    let settings = store.settings();
    assert_eq!(settings.command, "");
    assert_eq!(settings.depth, 4);
    assert!(settings.options.is_empty());
    let _ = std::fs::remove_dir_all(path.parent().expect("parent"));
}

#[test]
fn an_invalid_depth_falls_back_or_clamps() {
    let path = temp_path("depth");
    let mut preferences = Preferences::default();
    preferences.set("engine.depth", "99");
    preferences.save(&path).expect("save");

    let store = EngineSettingsStore::open(&path).expect("open");
    assert_eq!(store.settings().depth, 40);

    preferences.set("engine.depth", "not a number");
    preferences.save(&path).expect("save");
    assert_eq!(
        EngineSettingsStore::open(&path)
            .expect("reopen")
            .settings()
            .depth,
        4
    );
    let _ = std::fs::remove_dir_all(path.parent().expect("parent"));
}

#[test]
fn saving_engine_settings_keeps_other_preferences() {
    let path = temp_path("others");
    let mut preferences = Preferences::default();
    preferences.set("window.width", "1200");
    preferences.save(&path).expect("save");

    let mut store = EngineSettingsStore::open(&path).expect("open");
    store.save(&settings()).expect("save");

    let preferences = Preferences::load(&path).expect("reload");
    assert_eq!(preferences.get("window.width"), Some("1200"));
    let _ = std::fs::remove_dir_all(path.parent().expect("parent"));
}

#[test]
fn saving_again_replaces_stale_option_values() {
    let path = temp_path("stale");
    let mut store = EngineSettingsStore::open(&path).expect("open");
    store.save(&settings()).expect("save");

    let mut options = OptionValues::default();
    options.set("Hash", "128");
    store
        .save(&EngineSettings {
            command: "/usr/bin/stockfish".to_owned(),
            depth: 8,
            options,
        })
        .expect("save again");

    let text = std::fs::read_to_string(&path).expect("read");
    assert!(text.contains("engine.option.Hash=128"), "{text}");
    assert!(!text.contains("engine.option.Threads"), "{text}");
    assert!(!text.contains("engine.option.Skill Level"), "{text}");

    let settings = EngineSettingsStore::open(&path).expect("reopen").settings();
    assert_eq!(settings.depth, 8);
    assert_eq!(settings.options.get("Hash"), Some("128"));
    assert_eq!(settings.options.get("Threads"), None);
    let _ = std::fs::remove_dir_all(path.parent().expect("parent"));
}

#[test]
fn the_last_used_time_control_is_remembered() {
    let path = temp_path("time-control");
    let mut store = EngineSettingsStore::open(&path).expect("open");
    store.save(&settings()).expect("save engine");
    store
        .save_time_control("incremental:180:2")
        .expect("save time");

    let reopened = EngineSettingsStore::open(&path).expect("reopen");
    assert_eq!(
        reopened.time_control().as_deref(),
        Some("incremental:180:2")
    );
    assert_eq!(reopened.settings(), settings());
    let _ = std::fs::remove_dir_all(path.parent().expect("parent"));
}

#[test]
fn engine_presets_round_trip_with_a_default() {
    let path = temp_path("presets");
    let mut options = OptionValues::default();
    options.set("Threads", "4");
    let presets = vec![
        EnginePreset {
            name: "Fast".to_owned(),
            purpose: EnginePurpose::Analysis,
            settings: EngineSettings {
                command: "stockfish".to_owned(),
                depth: 8,
                options,
            },
        },
        EnginePreset {
            name: "Deep".to_owned(),
            purpose: EnginePurpose::Opponent,
            settings: EngineSettings {
                command: "lc0 --weights weights.pb.gz".to_owned(),
                depth: 20,
                options: OptionValues::default(),
            },
        },
    ];
    let defaults = EngineDefaults {
        analysis: Some(0),
        opponent: Some(1),
    };
    {
        let mut store = EngineSettingsStore::open(&path).expect("open");
        store
            .save_presets(&presets, defaults)
            .expect("save presets");
        // Saving the active engine settings must not erase the presets.
        store.save(&presets[0].settings).expect("save settings");
    }

    let reopened = EngineSettingsStore::open(&path).expect("reopen");
    assert_eq!(reopened.presets(), presets);
    assert_eq!(reopened.defaults(), defaults);
    let reopened_presets = reopened.presets();
    assert_eq!(
        defaults
            .preset(&reopened_presets, EngineRole::Analysis)
            .map(|preset| preset.name.as_str()),
        Some("Fast")
    );
    assert_eq!(
        defaults
            .preset(&reopened_presets, EngineRole::Opponent)
            .map(|preset| preset.name.as_str()),
        Some("Deep")
    );

    let _ = std::fs::remove_dir_all(path.parent().expect("parent"));
}

#[test]
fn saving_presets_replaces_stale_ones() {
    let path = temp_path("preset-replace");
    let mut store = EngineSettingsStore::open(&path).expect("open");
    store
        .save_presets(
            &[EnginePreset {
                name: "One".to_owned(),
                purpose: EnginePurpose::Both,
                settings: EngineSettings::default(),
            }],
            EngineDefaults {
                analysis: Some(0),
                opponent: Some(0),
            },
        )
        .expect("save");
    store
        .save_presets(
            &[EnginePreset {
                name: "Two".to_owned(),
                purpose: EnginePurpose::Both,
                settings: EngineSettings::default(),
            }],
            EngineDefaults {
                analysis: Some(0),
                opponent: Some(5),
            },
        )
        .expect("replace");

    let reopened = EngineSettingsStore::open(&path).expect("reopen");
    let presets = reopened.presets();
    assert_eq!(presets.len(), 1);
    assert_eq!(presets[0].name, "Two");
    assert_eq!(
        reopened.defaults(),
        EngineDefaults {
            analysis: Some(0),
            opponent: None,
        }
    );
    let _ = std::fs::remove_dir_all(path.parent().expect("parent"));
}

#[test]
fn legacy_single_default_becomes_both_role_defaults() {
    let path = temp_path("legacy-default");
    let mut preferences = Preferences::default();
    preferences.set("engine.presets.count", "2");
    preferences.set("engine.presets.default", "1");
    preferences.set("engine.preset.0.name", "First");
    preferences.set("engine.preset.0.command", "engine-a");
    preferences.set("engine.preset.1.name", "Second");
    preferences.set("engine.preset.1.command", "engine-b");
    preferences.save(&path).expect("save legacy preferences");

    let store = EngineSettingsStore::open(&path).expect("open");
    let presets = store.presets();
    assert_eq!(presets.len(), 2);
    assert!(
        presets
            .iter()
            .all(|preset| preset.purpose == EnginePurpose::Both),
        "presets without a purpose key should serve both roles"
    );
    assert_eq!(
        store.defaults(),
        EngineDefaults {
            analysis: Some(1),
            opponent: Some(1),
        }
    );

    let _ = std::fs::remove_dir_all(path.parent().expect("parent"));
}
