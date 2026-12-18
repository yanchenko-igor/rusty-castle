//! UCI option parsing and application (EN-01).

use rusty_castle::application::engine_options::{
    CURATED, EngineOption, OptionKind, OptionSet, OptionValues, parse_option_line,
};

const STOCKFISH_OPTIONS: &[&str] = &[
    "option name Debug Log File type string default <empty>",
    "option name NumaPolicy type string default auto",
    "option name Threads type spin default 1 min 1 max 1024",
    "option name Hash type spin default 16 min 1 max 33554432",
    "option name Clear Hash type button",
    "option name Ponder type check default false",
    "option name MultiPV type spin default 1 min 1 max 256",
    "option name Skill Level type spin default 20 min 0 max 20",
    "option name Move Overhead type spin default 10 min 0 max 5000",
    "option name UCI_Chess960 type check default false",
    "option name UCI_LimitStrength type check default false",
    "option name UCI_Elo type spin default 1320 min 1320 max 3190",
    "option name SyzygyPath type string default <empty>",
];

fn stockfish() -> OptionSet {
    OptionSet::parse(
        &STOCKFISH_OPTIONS
            .iter()
            .map(|line| (*line).to_owned())
            .collect::<Vec<_>>(),
    )
}

#[test]
fn en01_parses_a_spin_option() {
    let option = parse_option_line("option name Threads type spin default 1 min 1 max 1024")
        .expect("parsed");
    assert_eq!(option.name, "Threads");
    assert_eq!(
        option.kind,
        OptionKind::Spin {
            default: 1,
            min: 1,
            max: 1024
        }
    );
}

#[test]
fn en01_parses_a_check_option() {
    let option = parse_option_line("option name Ponder type check default false").expect("parsed");
    assert_eq!(option.kind, OptionKind::Check { default: false });
}

#[test]
fn en01_parses_a_string_option() {
    let option =
        parse_option_line("option name SyzygyPath type string default <empty>").expect("parsed");
    assert_eq!(option.kind, OptionKind::String);
}

#[test]
fn en01_parses_a_button_option() {
    let option = parse_option_line("option name Clear Hash type button").expect("parsed");
    assert_eq!(option.kind, OptionKind::Button);
}

#[test]
fn en01_ignores_non_option_lines() {
    assert!(parse_option_line("id name Stockfish 17").is_none());
    assert!(parse_option_line("uciok").is_none());
}

#[test]
fn en01_parses_a_full_option_set() {
    let set = stockfish();
    assert_eq!(set.options().len(), STOCKFISH_OPTIONS.len());
    assert!(set.get("Threads").is_some());
    assert!(set.get("Hash").is_some());
    assert!(set.get("Clear Hash").is_some());
}

#[test]
fn en01_builds_setoption_commands() {
    let set = stockfish();
    let mut values = OptionValues::default();
    values.set("Threads", "4");
    values.set("Hash", "256");

    let commands = values.commands(&set);
    assert!(commands.contains(&"setoption name Threads value 4".to_owned()));
    assert!(commands.contains(&"setoption name Hash value 256".to_owned()));
}

#[test]
fn en01_button_options_have_no_value() {
    let set = stockfish();
    let mut values = OptionValues::default();
    values.set("Clear Hash", "");
    let commands = values.commands(&set);
    assert_eq!(commands, vec!["setoption name Clear Hash".to_owned()]);
}

#[test]
fn en01_unknown_options_are_skipped() {
    let set = stockfish();
    let mut values = OptionValues::default();
    values.set("Not An Option", "1");
    assert!(values.commands(&set).is_empty());
}

#[test]
fn en01_spin_values_are_validated() {
    let set = stockfish();
    let mut values = OptionValues::default();
    values.set("Threads", "4");
    assert!(values.validate(&set).is_ok());

    values.set("Threads", "99999");
    assert!(values.validate(&set).is_err(), "out of range");

    values.set("Threads", "many");
    assert!(values.validate(&set).is_err(), "not a number");
}

#[test]
fn en01_check_values_are_validated() {
    let set = stockfish();
    let mut values = OptionValues::default();
    values.set("Ponder", "true");
    assert!(values.validate(&set).is_ok());

    values.set("Ponder", "yes");
    assert!(values.validate(&set).is_err());
}

#[test]
fn en01_curated_options_exist_in_stockfish() {
    let set = stockfish();
    for (name, _) in CURATED {
        assert!(
            set.get(name).is_some(),
            "curated option {name} is not advertised by the engine"
        );
    }
}

#[test]
fn en01_curated_options_are_a_subset() {
    // The curated list must stay small: the page shows only these.
    assert!(CURATED.len() <= 12, "too many curated options");
}

#[test]
fn en01_option_set_lookup_is_by_exact_name() {
    let set = stockfish();
    assert!(set.get("Threads").is_some());
    assert!(set.get("threads").is_none(), "names are case-sensitive");
}

#[test]
fn en01_empty_option_set_is_empty() {
    let set = OptionSet::new(Vec::new());
    assert!(set.is_empty());
    assert!(set.get("Threads").is_none());
}

#[test]
fn en01_option_round_trips_through_construction() {
    let option = EngineOption {
        name: "Hash".to_owned(),
        kind: OptionKind::Spin {
            default: 16,
            min: 1,
            max: 33554432,
        },
    };
    let set = OptionSet::new(vec![option.clone()]);
    assert_eq!(set.get("Hash"), Some(&option));
}
