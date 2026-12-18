//! Analysis parsing acceptance seeds (EN-04).

use rusty_castle::application::analysis::{
    Analysis, Score, ensure_bound, format_score, merge, parse_cecp_thinking, parse_uci_info,
    parse_uci_info_full,
};

#[test]
fn en04_parses_uci_info_with_score_and_pv() {
    let line =
        "info depth 12 seldepth 18 multipv 1 score cp 34 nodes 120000 time 450 pv e2e4 e7e5 g1f3";
    let variation = parse_uci_info(line).expect("parsed");
    assert_eq!(variation.depth, 12);
    assert_eq!(variation.multipv, 1);
    assert_eq!(variation.score, Score::Centipawns(34));
    assert_eq!(variation.moves, ["e2e4", "e7e5", "g1f3"]);
}

#[test]
fn en04_parses_mate_scores() {
    let line = "info depth 20 score mate 3 pv d1h5 g8f6 h5f7";
    let variation = parse_uci_info(line).expect("parsed");
    assert_eq!(variation.score, Score::Mate(3));
}

#[test]
fn en04_parses_negative_mate() {
    let line = "info depth 20 score mate -2 pv a1a2";
    let variation = parse_uci_info(line).expect("parsed");
    assert_eq!(variation.score, Score::Mate(-2));
}

#[test]
fn en04_ignores_info_lines_without_a_score() {
    assert!(parse_uci_info("info depth 1 currmove e2e4").is_none());
    assert!(parse_uci_info("bestmove e2e4").is_none());
}

#[test]
fn en04_full_parse_reports_nodes_and_time() {
    let line = "info depth 10 score cp 5 nodes 5000 time 120 pv e2e4";
    let (variation, nodes, time) = parse_uci_info_full(line).expect("parsed");
    assert_eq!(variation.depth, 10);
    assert_eq!(nodes, Some(5000));
    assert_eq!(time.map(|value| value.as_millis()), Some(120));
}

#[test]
fn en04_parses_cecp_thinking() {
    let line = "8 45 120 9000 e2e4 e7e5";
    let variation = parse_cecp_thinking(line).expect("parsed");
    assert_eq!(variation.depth, 8);
    assert_eq!(variation.score, Score::Centipawns(120));
    assert_eq!(variation.moves, ["e2e4", "e7e5"]);
}

#[test]
fn en04_cecp_thinking_without_moves_is_ignored() {
    assert!(parse_cecp_thinking("8 45 120 9000").is_none());
}

#[test]
fn en04_merge_keeps_the_deepest_line() {
    let mut analysis = Analysis::default();
    merge(
        &mut analysis,
        parse_uci_info("info depth 5 score cp 10 pv e2e4").expect("parsed"),
    );
    merge(
        &mut analysis,
        parse_uci_info("info depth 9 score cp 20 pv d2d4").expect("parsed"),
    );
    assert_eq!(analysis.depth, 9);
    assert_eq!(analysis.best().expect("best").moves, ["d2d4"]);
}

#[test]
fn en04_merge_ignores_shallower_updates() {
    let mut analysis = Analysis::default();
    merge(
        &mut analysis,
        parse_uci_info("info depth 9 score cp 20 pv d2d4").expect("parsed"),
    );
    merge(
        &mut analysis,
        parse_uci_info("info depth 4 score cp 5 pv e2e4").expect("parsed"),
    );
    assert_eq!(analysis.best().expect("best").moves, ["d2d4"]);
}

#[test]
fn en04_merge_tracks_multiple_lines() {
    let mut analysis = Analysis::default();
    merge(
        &mut analysis,
        parse_uci_info("info depth 8 multipv 1 score cp 30 pv e2e4").expect("parsed"),
    );
    merge(
        &mut analysis,
        parse_uci_info("info depth 8 multipv 2 score cp 25 pv d2d4").expect("parsed"),
    );
    assert_eq!(analysis.variations.len(), 2);
    assert_eq!(analysis.variations[0].multipv, 1);
    assert_eq!(analysis.variations[1].multipv, 2);
}

#[test]
fn en04_formats_scores() {
    assert_eq!(format_score(Score::Centipawns(34)), "+0.34");
    assert_eq!(format_score(Score::Centipawns(-120)), "-1.20");
    assert_eq!(format_score(Score::Mate(3)), "M3");
    assert_eq!(format_score(Score::Mate(-2)), "-M2");
}

#[test]
fn en04_analysis_is_bound_to_its_position() {
    let fen = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";
    assert!(ensure_bound(fen, fen).is_ok());
    assert!(ensure_bound(fen, "7k/8/8/8/8/8/8/K7 w - - 0 1").is_err());
}

#[test]
fn en04_empty_analysis_has_no_best_line() {
    let analysis = Analysis::default();
    assert!(analysis.is_empty());
    assert!(analysis.best().is_none());
}
