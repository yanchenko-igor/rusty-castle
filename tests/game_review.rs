//! Game review: the engine's verdict on every move of a game.
//!
//! These seeds cover the grading rules and the SAN-to-UCI replay without GTK or
//! a real engine.

use rusty_castle::application::Session;
use rusty_castle::application::analysis::Score;
use rusty_castle::application::review::{MoveQuality, Review};
use rusty_castle::application::reviewer::{line_from_san, positions};

fn score(cp: i32) -> Option<Score> {
    Some(Score::Centipawns(cp))
}

fn line() -> Vec<(String, String)> {
    vec![
        ("e4".to_owned(), "e2e4".to_owned()),
        ("e5".to_owned(), "e7e5".to_owned()),
        ("Qh5".to_owned(), "d1h5".to_owned()),
        ("Nc6".to_owned(), "b8c6".to_owned()),
    ]
}

#[test]
fn best_move_is_graded_best() {
    let moves = line();
    // Scores are from the side to move, so they alternate sign.
    let scores = [score(20), score(-20), score(25), score(-25), score(30)];
    let bests = [
        Some("e2e4".to_owned()),
        Some("e7e5".to_owned()),
        Some("d1h5".to_owned()),
        Some("b8c6".to_owned()),
        None,
    ];
    let review = Review::from_scores(&moves, &scores, &bests);
    assert_eq!(review.verdicts().len(), 4);
    assert_eq!(review.quality(1), Some(MoveQuality::Best));
    assert_eq!(review.quality(3), Some(MoveQuality::Best));
    assert!(review.get(1).expect("verdict").loss <= 0);
}

#[test]
fn a_move_that_gives_away_material_is_graded_down() {
    let moves = vec![
        ("e4".to_owned(), "e2e4".to_owned()),
        ("e5".to_owned(), "e7e5".to_owned()),
    ];
    // Scores are from the side to move. Before e5 black is at 0; after it white
    // is to move and a knight up, so black's own result is -600: a blunder.
    let scores = [score(0), score(0), score(600)];
    let bests = [Some("e2e4".to_owned()), Some("g1f3".to_owned()), None];
    let review = Review::from_scores(&moves, &scores, &bests);
    assert_eq!(review.quality(2), Some(MoveQuality::Blunder));
    assert_eq!(review.get(2).expect("verdict").loss, 600);
}

#[test]
fn a_small_slip_is_an_inaccuracy() {
    let moves = vec![("Nh3".to_owned(), "g1h3".to_owned())];
    // Before: white is level. After Nh3, black is to move and 80 cp better, so
    // the move cost 80 cp: an inaccuracy, not a blunder. Nf3 was the engine's
    // choice, so this is not an exact match either.
    let scores = [score(0), score(80)];
    let bests = [Some("g1f3".to_owned()), None];
    let review = Review::from_scores(&moves, &scores, &bests);
    assert_eq!(review.quality(1), Some(MoveQuality::Inaccuracy));
    assert_eq!(review.get(1).expect("verdict").loss, 80);
}

#[test]
fn grades_follow_the_loss_thresholds() {
    // Six moves, each costing its mover a fixed amount: the grade must climb
    // with the loss, from good to blunder.
    let moves: Vec<(String, String)> = ["e2e4", "e7e5", "g1f3", "b8c6", "f1b5", "a7a6"]
        .iter()
        .map(|uci| ((*uci).to_owned(), (*uci).to_owned()))
        .collect();
    let losses = [0, 30, 60, 120, 200, 400];
    // Each score is the view of the side about to move, so a loss of `n` for
    // that side shows up as the next score being `n` better for its opponent:
    // the sign flips from ply to ply.
    let mut scores = vec![score(0)];
    let mut white = 0;
    for (index, loss) in losses.iter().enumerate() {
        // Every move is played by the side to move, so the evaluation shifts
        // against the mover by exactly `loss`.
        if index % 2 == 0 {
            white -= loss;
        } else {
            white += loss;
        }
        scores.push(score(if index % 2 == 0 { -white } else { white }));
    }
    let bests = vec![None; scores.len()];
    let review = Review::from_scores(&moves, &scores, &bests);
    let grades: Vec<Option<MoveQuality>> =
        (1..=moves.len()).map(|ply| review.quality(ply)).collect();
    assert_eq!(grades[0], Some(MoveQuality::Excellent));
    // 30 cp of the 50 allowed before an inaccuracy: still good.
    assert_eq!(grades[1], Some(MoveQuality::Good));
    assert_eq!(grades[2], Some(MoveQuality::Inaccuracy));
    assert_eq!(grades[3], Some(MoveQuality::Mistake));
    assert_eq!(grades[4], Some(MoveQuality::Mistake));
    assert_eq!(grades[5], Some(MoveQuality::Blunder));
}

#[test]
fn giving_up_a_forced_mate_is_a_blunder() {
    let moves = vec![("e4".to_owned(), "e2e4".to_owned())];
    let scores = [Some(Score::Mate(3)), score(0)];
    let bests = [Some("d1h5".to_owned()), None];
    let review = Review::from_scores(&moves, &scores, &bests);
    assert_eq!(review.quality(1), Some(MoveQuality::Blunder));
}

#[test]
fn evaluation_is_reported_from_white() {
    let moves = line();
    let scores = [score(20), score(-20), score(25), score(-25), score(30)];
    let bests = [None, None, None, None, None];
    let review = Review::from_scores(&moves, &scores, &bests);
    // Ply 0: white to move, +0.20. Ply 1: black to move and behind by 0.20,
    // which is +0.20 for white.
    assert_eq!(review.evaluation(0), Some(20));
    assert_eq!(review.evaluation(1), Some(20));
    assert_eq!(review.evaluation(2), Some(25));
    assert_eq!(review.evaluations().len(), 5);
}

#[test]
fn side_statistics_split_moves_by_colour() {
    let moves = vec![
        ("e4".to_owned(), "e2e4".to_owned()),
        ("e5".to_owned(), "e7e5".to_owned()),
    ];
    let scores = [score(0), score(0), score(600)];
    let bests = [Some("e2e4".to_owned()), Some("g1f3".to_owned()), None];
    let review = Review::from_scores(&moves, &scores, &bests);

    let (white, black) = review.sides(true);
    assert_eq!(white.best, 1);
    assert_eq!(white.total(), 1);
    assert_eq!(black.blunder, 1);
    assert_eq!(black.total(), 1);

    // A game starting with Black to move swaps the attribution.
    let (white, black) = review.sides(false);
    assert_eq!(white.blunder, 1);
    assert_eq!(black.best, 1);
}

#[test]
fn side_statistics_add_up_to_every_move() {
    use rusty_castle::application::review::CATEGORIES;

    let moves = line();
    let scores = [score(20), score(-20), score(25), score(-25), score(30)];
    let bests = [
        Some("e2e4".to_owned()),
        Some("e7e5".to_owned()),
        None,
        None,
        None,
    ];
    let review = Review::from_scores(&moves, &scores, &bests);
    let (white, black) = review.sides(true);
    assert_eq!(white.total(), 2);
    assert_eq!(black.total(), 2);
    let counted: usize = CATEGORIES
        .iter()
        .map(|quality| white.count(*quality) + black.count(*quality))
        .sum();
    assert_eq!(counted, 4);
}

#[test]
fn a_recorded_game_replays_from_san_to_uci() {
    let line = line_from_san(None, &["e4".to_owned(), "e5".to_owned()]).expect("line");
    assert_eq!(line.moves.len(), 2);
    assert_eq!(line.moves[0], ("e4".to_owned(), "e2e4".to_owned()));
    assert_eq!(line.moves[1], ("e5".to_owned(), "e7e5".to_owned()));

    let positions = positions(&line).expect("positions");
    // Start plus one position per move.
    assert_eq!(positions.len(), 3);
    assert_eq!(
        positions[0].fen(),
        rusty_castle::domain::Position::default().fen()
    );
    assert_ne!(positions[1].fen(), positions[0].fen());
}

#[test]
fn badge_follows_the_shown_position() {
    use rusty_castle::application::review::badge_for;

    let mut session = Session::default();
    session.play_san_move("e4").expect("e4");
    session.play_san_move("e5").expect("e5");

    let moves = vec![
        ("e4".to_owned(), "e2e4".to_owned()),
        ("e5".to_owned(), "e7e5".to_owned()),
    ];
    let scores = [score(20), score(-20), score(25)];
    let bests = [Some("e2e4".to_owned()), Some("e7e5".to_owned()), None];
    let review = Review::from_scores(&moves, &scores, &bests);

    // The live end still shows the last move, e5, so its badge must not vanish.
    assert_eq!(badge_for(&session, &review), Some((28, MoveQuality::Best)));
    // Stepping back shows the move that led to the shown position, e4.
    session.inspect_ply(1).expect("inspect");
    assert_eq!(badge_for(&session, &review), Some((36, MoveQuality::Best)));
    // The start position has no move to grade.
    session.inspect_ply(0).expect("inspect");
    assert_eq!(badge_for(&session, &review), None);
}

#[test]
fn castling_is_recorded_in_engine_form() {
    let sans = [
        "e4".to_owned(),
        "e5".to_owned(),
        "Nf3".to_owned(),
        "Nc6".to_owned(),
        "Bc4".to_owned(),
        "Bc5".to_owned(),
        "O-O".to_owned(),
    ];
    let line = line_from_san(None, &sans).expect("line");
    assert_eq!(line.moves[6].1, "e1g1");
}

#[test]
fn an_illegal_recorded_move_is_rejected() {
    let error = line_from_san(None, &["e4".to_owned(), "e4".to_owned()]).expect_err("illegal");
    assert!(format!("{error}").contains("e4"));
}

#[test]
fn destination_square_comes_from_the_uci_move() {
    use rusty_castle::application::review::destination_index;
    // e4 is the fourth file, fourth rank: index 36 in board order (a8 = 0).
    assert_eq!(destination_index("e2e4"), Some(36));
    // A promotion still only needs the destination square.
    assert_eq!(destination_index("e7e8q"), Some(4));
    assert_eq!(destination_index("a1h8"), Some(7));
    assert_eq!(destination_index(""), None);
    assert_eq!(destination_index("e2"), None);
    assert_eq!(destination_index("z9z9"), None);
}

#[test]
fn grades_have_distinct_colours() {
    use rusty_castle::application::review::MoveQuality;
    // Good moves read green, problem moves read warm: the badge must say the
    // same thing as the mark.
    for good in [
        MoveQuality::Best,
        MoveQuality::Excellent,
        MoveQuality::Good,
        MoveQuality::Forced,
    ] {
        let (r, _g, b) = good.color();
        assert!(r < 0.75 || b < 0.75, "{good:?} should not be red");
    }
    for bad in [
        MoveQuality::Inaccuracy,
        MoveQuality::Mistake,
        MoveQuality::Blunder,
    ] {
        let (r, g, b) = bad.color();
        assert!(r > g && r > b, "{bad:?} should read warm");
    }
    let (r, g, b) = MoveQuality::Blunder.color();
    assert!(r > 0.8 && g < 0.4 && b < 0.4, "a blunder is red");
}

#[test]
fn a_reviewed_game_places_badges_on_the_played_moves() {
    use std::os::unix::fs::PermissionsExt;

    use rusty_castle::application::engine_options::OptionValues;
    use rusty_castle::application::review::badge_for;
    use rusty_castle::application::reviewer::review_line;

    // A tiny UCI engine: it answers the three positions of `1. e4 e5` with
    // scores that make e4 best and e5 a blunder.
    let path = std::env::temp_dir().join(format!(
        "rusty-castle-review-engine-{}.sh",
        std::process::id()
    ));
    std::fs::write(
        &path,
        r#"#!/bin/sh
n=0
while read line; do
  case "$line" in
    uci) echo "id name scripted"; echo "uciok" ;;
    isready) echo "readyok" ;;
    go*)
      n=$((n + 1))
      case "$n" in
        1) echo "info depth 10 score cp 30 pv e2e4"; echo "bestmove e2e4" ;;
        2) echo "info depth 10 score cp -30 pv d7d5"; echo "bestmove d7d5" ;;
        3) echo "info depth 10 score cp 600 pv g1f3"; echo "bestmove g1f3" ;;
      esac
      ;;
    quit) exit 0 ;;
  esac
done
"#,
    )
    .expect("write script");
    let mut permissions = std::fs::metadata(&path).expect("metadata").permissions();
    permissions.set_mode(0o755);
    std::fs::set_permissions(&path, permissions).expect("chmod");

    let sans = ["e4".to_owned(), "e5".to_owned()];
    let line = line_from_san(None, &sans).expect("line");
    let review = review_line(
        path.to_str().expect("path"),
        10,
        OptionValues::default(),
        &line,
        |_| {},
    )
    .expect("review");
    let _ = std::fs::remove_file(&path);

    assert_eq!(review.quality(1), Some(MoveQuality::Best));
    assert_eq!(review.quality(2), Some(MoveQuality::Blunder));

    let mut session = Session::default();
    for san in &sans {
        session.play_san_move(san).expect(san);
    }
    // e4 lands on index 36, e5 on 28; the live end shows the latter.
    assert_eq!(
        badge_for(&session, &review),
        Some((28, MoveQuality::Blunder))
    );
    session.inspect_ply(1).expect("inspect");
    assert_eq!(badge_for(&session, &review), Some((36, MoveQuality::Best)));
}

#[test]
fn a_review_round_trips_through_its_pgn_tag() {
    let moves = line();
    let scores = [
        score(20),
        score(-20),
        Some(Score::Mate(3)),
        score(-25),
        score(30),
    ];
    let bests = [
        Some("e2e4".to_owned()),
        Some("e7e5".to_owned()),
        Some("d1h5".to_owned()),
        None,
        None,
    ];
    let review = Review::from_scores(&moves, &scores, &bests);

    let tag = review.to_pgn_tag();
    assert!(
        !tag.contains('"'),
        "tag value must be safe inside PGN quotes"
    );

    let restored = Review::from_pgn_tag(&tag, &moves).expect("decode");
    assert_eq!(restored, review);
    assert_eq!(restored.evaluations(), review.evaluations());
    assert_eq!(restored.sides(true), review.sides(true));
}

#[test]
fn a_malformed_review_tag_is_ignored() {
    let moves = line();
    assert!(Review::from_pgn_tag("", &moves).is_none());
    assert!(Review::from_pgn_tag("v1|c20|", &moves).is_none());
    assert!(Review::from_pgn_tag("v1|x20|e2e4", &moves).is_none());
    assert!(Review::from_pgn_tag("v2|c20|-", &moves).is_none());
}

#[test]
fn a_hostile_engine_token_cannot_corrupt_the_pgn_tag() {
    let moves = vec![("e4".to_owned(), "e2e4".to_owned())];
    let scores = [score(0), score(0)];
    let bests = [Some("e2e4\"\n".to_owned()), None];
    let review = Review::from_scores(&moves, &scores, &bests);

    let tag = review.to_pgn_tag();
    assert!(!tag.contains('"'));
    assert!(!tag.contains('\n'));
    // The unusable token is stored as "no best move".
    assert_eq!(tag.rsplit_once('|').expect("sections").1, "-,-");
}
