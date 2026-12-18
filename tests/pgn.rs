//! PGN interchange acceptance seeds.

use rusty_castle::adapters::pgn::{Game, parse_pgn, write_pgn};

const TWO_GAMES: &str = r#"[Event "First"]
[White "Alpha"]
[Black "Beta"]
[Result "1-0"]

1. e4 e5 2. Nf3 Nc6 3. Bb5 a6 1-0

[Event "Second"]
[White "Gamma"]
[Black "Delta"]
[Result "0-1"]

1. d4 d5 2. c4 e6 0-1
"#;

#[test]
fn fn01_parses_every_game_in_a_collection() {
    let games = parse_pgn(TWO_GAMES).expect("valid collection");
    assert_eq!(games.len(), 2);
    assert_eq!(games[0].tag("White"), Some("Alpha"));
    assert_eq!(games[1].tag("White"), Some("Gamma"));
}

#[test]
fn fn01_replays_moves_to_the_final_position() {
    let games = parse_pgn(TWO_GAMES).expect("valid collection");
    let position = games[0].position().expect("replayable game");
    assert_eq!(
        position.fen(),
        "r1bqkbnr/1ppp1ppp/p1n5/1B2p3/4P3/5N2/PPPP1PPP/RNBQK2R w KQkq - 0 4"
    );
}

#[test]
fn fn01_round_trip_preserves_games_and_moves() {
    let games = parse_pgn(TWO_GAMES).expect("valid collection");
    let text = write_pgn(&games);
    let reparsed = parse_pgn(&text).expect("round-tripped collection");
    assert_eq!(reparsed.len(), 2);
    assert_eq!(reparsed[0].moves, games[0].moves);
    assert_eq!(reparsed[1].moves, games[1].moves);
    assert_eq!(reparsed[0].result, games[0].result);
}

#[test]
fn fn01_nonstandard_start_is_retained() {
    let pgn = r#"[FEN "7k/8/8/8/8/8/8/K7 w - - 0 1"]
[SetUp "1"]

1. Kb2 1/2-1/2
"#;
    let games = parse_pgn(pgn).expect("valid nonstandard game");
    let position = games[0].position().expect("replayable");
    assert_eq!(position.fen(), "7k/8/8/8/8/8/1K6/8 b - - 1 1");
}

#[test]
fn fn03_malformed_pgn_is_rejected() {
    let result = parse_pgn("this is not a game");
    assert!(result.is_err(), "expected rejection, got {result:?}");
}

#[test]
fn fn01_empty_collection_is_rejected() {
    let result = parse_pgn("");
    assert!(result.is_err(), "expected rejection, got {result:?}");
}

#[test]
fn fn01_game_default_is_empty() {
    let game = Game::default();
    assert!(game.moves.is_empty());
    assert!(game.tags.is_empty());
}
