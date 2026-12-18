//! Collection browsing and filtering acceptance seeds (FN-02).

use rusty_castle::adapters::pgn::{Game, parse_pgn};
use rusty_castle::application::collection::{Collection, Filter};

const COLLECTION: &str = r#"[Event "Club Championship"]
[White "Alpha"]
[Black "Beta"]
[Result "1-0"]

1. e4 e5 1-0

[Event "Club Championship"]
[White "Gamma"]
[Black "Alpha"]
[Result "0-1"]

1. d4 d5 0-1

[Event "Casual"]
[White "Delta"]
[Black "Epsilon"]
[Result "1/2-1/2"]

1. c4 c5 1/2-1/2
"#;

fn collection() -> Collection {
    Collection::new(parse_pgn(COLLECTION).expect("valid collection"))
}

#[test]
fn fn02_collection_lists_every_game() {
    let collection = collection();
    assert_eq!(collection.len(), 3);
    assert!(!collection.is_empty());
}

#[test]
fn fn02_first_game_is_selected_by_default() {
    let collection = collection();
    assert_eq!(collection.selected(), Some(0));
    assert_eq!(
        collection.selected_game().expect("selected").tag("White"),
        Some("Alpha")
    );
}

#[test]
fn fn02_selecting_a_game_changes_the_selection() {
    let mut collection = collection();
    collection.select(2).expect("select");
    assert_eq!(
        collection.selected_game().expect("selected").tag("White"),
        Some("Delta")
    );
}

#[test]
fn fn02_selecting_out_of_range_is_rejected() {
    let mut collection = collection();
    assert!(collection.select(3).is_err());
}

#[test]
fn fn02_filter_by_player_matches_either_side() {
    let collection = collection();
    let filter = Filter {
        player: Some("alpha".to_owned()),
        ..Filter::default()
    };
    let matches = collection.filter(&filter);
    assert_eq!(matches, vec![0, 1], "Alpha plays in games 0 and 1");
}

#[test]
fn fn02_filter_by_event() {
    let collection = collection();
    let filter = Filter {
        event: Some("casual".to_owned()),
        ..Filter::default()
    };
    assert_eq!(collection.filter(&filter), vec![2]);
}

#[test]
fn fn02_filter_by_result() {
    let collection = collection();
    let filter = Filter {
        result: Some("0-1".to_owned()),
        ..Filter::default()
    };
    assert_eq!(collection.filter(&filter), vec![1]);
}

#[test]
fn fn02_empty_filter_matches_everything() {
    let collection = collection();
    assert_eq!(collection.filter(&Filter::default()), vec![0, 1, 2]);
}

#[test]
fn fn02_export_selected_contains_only_that_game() {
    let mut collection = collection();
    collection.select(1).expect("select");
    let text = collection.export_selected().expect("export");
    let reparsed = parse_pgn(&text).expect("reparse");
    assert_eq!(reparsed.len(), 1);
    assert_eq!(reparsed[0].tag("White"), Some("Gamma"));
}

#[test]
fn fn02_export_filtered_contains_only_matches() {
    let collection = collection();
    let filter = Filter {
        event: Some("Club".to_owned()),
        ..Filter::default()
    };
    let text = collection.export_filtered(&filter);
    let reparsed = parse_pgn(&text).expect("reparse");
    assert_eq!(reparsed.len(), 2);
}

#[test]
fn fn02_append_preserves_earlier_games() {
    let mut collection = collection();
    let extra = parse_pgn(
        r#"[Event "Extra"]
[White "Zeta"]
[Black "Eta"]
[Result "1-0"]

1. e4 c5 1-0
"#,
    )
    .expect("valid");
    collection.append(extra);
    assert_eq!(collection.len(), 4);
    assert_eq!(
        collection.get(0).expect("first").tag("White"),
        Some("Alpha")
    );
    assert_eq!(collection.get(3).expect("last").tag("White"), Some("Zeta"));
}

#[test]
fn fn02_empty_collection_has_no_selection() {
    let collection = Collection::new(Vec::new());
    assert!(collection.is_empty());
    assert_eq!(collection.selected(), None);
    assert!(collection.export_selected().is_none());
}

#[test]
fn fn02_appending_to_empty_collection_selects_first() {
    let mut collection = Collection::new(Vec::new());
    collection.append(vec![Game {
        tags: vec![("White".to_owned(), "Solo".to_owned())],
        moves: vec!["e4".to_owned()],
        result: None,
    }]);
    assert_eq!(collection.selected(), Some(0));
}
