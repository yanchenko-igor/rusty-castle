//! Preferences persistence acceptance seeds (CF-01).

use rusty_castle::adapters::preferences::Preferences;

#[test]
fn cf01_round_trips_through_text() {
    let mut prefs = Preferences::default();
    prefs.set("board.theme", "green");
    prefs.set("engine.path", "/usr/bin/stockfish");

    let text = prefs.to_text();
    let reparsed = Preferences::from_text(&text);
    assert_eq!(reparsed.get("board.theme"), Some("green"));
    assert_eq!(reparsed.get("engine.path"), Some("/usr/bin/stockfish"));
}

#[test]
fn cf01_escapes_separators_and_newlines() {
    let mut prefs = Preferences::default();
    prefs.set("weird", "a=b\nc\\d");
    let reparsed = Preferences::from_text(&prefs.to_text());
    assert_eq!(reparsed.get("weird"), Some("a=b\nc\\d"));
}

#[test]
fn cf01_missing_file_yields_defaults() {
    let path = std::env::temp_dir().join("rusty-castle-missing-prefs.conf");
    let _ = std::fs::remove_file(&path);
    let prefs = Preferences::load(&path).expect("load");
    assert_eq!(prefs, Preferences::default());
}

#[test]
fn cf01_save_then_load_preserves_values() {
    let dir = std::env::temp_dir().join("rusty-castle-prefs-test");
    let path = dir.join("preferences.conf");
    let _ = std::fs::remove_dir_all(&dir);

    let mut prefs = Preferences::default();
    prefs.set("ui.orientation", "black");
    prefs.save(&path).expect("save");

    let loaded = Preferences::load(&path).expect("load");
    assert_eq!(loaded.get("ui.orientation"), Some("black"));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn cf01_removing_a_key_drops_it() {
    let mut prefs = Preferences::default();
    prefs.set("a", "1");
    prefs.remove("a");
    assert_eq!(prefs.get("a"), None);
}

#[test]
fn cf01_unknown_lines_are_ignored() {
    let prefs = Preferences::from_text("valid=1\nnot a pair\n\n");
    assert_eq!(prefs.get("valid"), Some("1"));
}

#[test]
fn cf01_volatile_selections_are_not_persisted_by_default() {
    // A fresh preference set carries no engine or game state.
    let prefs = Preferences::default();
    assert_eq!(prefs.get("engine.path"), None);
    assert_eq!(prefs.get("game.current"), None);
}
