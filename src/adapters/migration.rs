//! One-time migration from the pre-release internal `rs-board` data directory.

use std::path::{Path, PathBuf};

/// Copies preferences and history from the old internal directory into the
/// branded locations, once.
///
/// The old files are left in place as a backup. Existing branded files are
/// never overwritten.
pub fn migrate_legacy_data() {
    let pairs = [
        (
            legacy_config_path(),
            crate::adapters::preferences::default_path(),
        ),
        (
            legacy_history_path(),
            crate::adapters::history_store::default_path(),
        ),
    ];
    for (source, target) in pairs {
        migrate_file(&source, &target);
    }
}

fn migrate_file(source: &Path, target: &Path) {
    if target.exists() || !source.exists() {
        return;
    }
    let Some(parent) = target.parent() else {
        return;
    };
    if std::fs::create_dir_all(parent).is_err() {
        return;
    }
    let _ = std::fs::copy(source, target);
}

fn xdg_dir(variable: &str, fallback: &str) -> PathBuf {
    std::env::var_os(variable)
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(fallback)))
        .unwrap_or_else(|| PathBuf::from("."))
}

fn legacy_config_path() -> PathBuf {
    xdg_dir("XDG_CONFIG_HOME", ".config")
        .join("rs-board")
        .join("preferences.conf")
}

fn legacy_history_path() -> PathBuf {
    xdg_dir("XDG_DATA_HOME", ".local/share")
        .join("rs-board")
        .join("history.sqlite3")
}

#[cfg(test)]
mod tests {
    use super::migrate_file;

    #[test]
    fn copies_a_legacy_file_once() {
        let dir =
            std::env::temp_dir().join(format!("rusty-castle-migration-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let source = dir.join("old").join("data.conf");
        let target = dir.join("new").join("data.conf");
        std::fs::create_dir_all(source.parent().expect("source parent")).expect("mkdir");
        std::fs::write(&source, "migrated").expect("write source");

        migrate_file(&source, &target);
        assert_eq!(
            std::fs::read_to_string(&target).expect("target"),
            "migrated"
        );

        // A second run must not overwrite an existing target.
        std::fs::write(&source, "changed").expect("rewrite source");
        migrate_file(&source, &target);
        assert_eq!(
            std::fs::read_to_string(&target).expect("target"),
            "migrated"
        );

        let _ = std::fs::remove_dir_all(&dir);
    }
}
