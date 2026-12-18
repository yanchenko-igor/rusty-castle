//! Training acceptance seeds (EN-04).

use rusty_castle::application::training::{Guess, Training};
use rusty_castle::domain::Position;

fn training() -> Training {
    Training::new(
        Position::default(),
        vec![
            "e4".to_owned(),
            "e5".to_owned(),
            "Nf3".to_owned(),
            "Nc6".to_owned(),
        ],
    )
    .expect("valid line")
}

#[test]
fn en04_training_starts_at_the_first_move() {
    let training = training();
    assert_eq!(training.index(), 0);
    assert_eq!(training.total(), 4);
    assert_eq!(training.expected(), Some("e4"));
    assert!(!training.is_finished());
}

#[test]
fn en04_correct_guess_advances() {
    let mut training = training();
    let result = training.guess("e2e4").expect("guess");
    assert_eq!(
        result,
        Guess::Correct {
            san: "e4".to_owned()
        }
    );
    assert_eq!(training.index(), 1);
    assert_eq!(training.expected(), Some("e5"));
}

#[test]
fn en04_correct_san_guess_advances() {
    let mut training = training();
    let result = training.guess("e4").expect("guess");
    assert!(matches!(result, Guess::Correct { .. }));
}

#[test]
fn en04_wrong_guess_does_not_advance() {
    let mut training = training();
    let result = training.guess("d2d4").expect("guess");
    match result {
        Guess::Wrong { expected, played } => {
            assert_eq!(expected, "e4");
            assert_eq!(played, "d4");
        }
        other => panic!("expected wrong, got {other:?}"),
    }
    assert_eq!(training.index(), 0, "wrong guess must not advance");
}

#[test]
fn en04_illegal_guess_is_reported() {
    let mut training = training();
    let result = training.guess("e2e5").expect("guess");
    assert!(matches!(result, Guess::Illegal { .. }));
    assert_eq!(training.index(), 0);
}

#[test]
fn en04_navigation_is_disabled() {
    let training = training();
    assert!(!training.can_navigate());
}

#[test]
fn en04_completing_the_line_finishes_training() {
    let mut training = training();
    for mv in ["e2e4", "e7e5", "g1f3", "b8c6"] {
        training.guess(mv).expect("guess");
    }
    assert!(training.is_finished());
    assert!(
        training.guess("e2e4").is_err(),
        "finished training rejects guesses"
    );
}

#[test]
fn en04_reveal_advances_without_a_guess() {
    let mut training = training();
    let revealed = training.reveal().expect("reveal");
    assert_eq!(revealed, "e4");
    assert_eq!(training.index(), 1);
}

#[test]
fn en04_position_tracks_the_training_index() {
    let mut training = training();
    let start = training.position().expect("position");
    assert_eq!(start.fen(), Position::default().fen());

    training.guess("e2e4").expect("guess");
    let after = training.position().expect("position");
    assert_ne!(after.fen(), start.fen());
}

#[test]
fn en04_empty_line_is_rejected() {
    assert!(Training::new(Position::default(), Vec::new()).is_err());
}

#[test]
fn en04_invalid_line_is_rejected_up_front() {
    let result = Training::new(Position::default(), vec!["e2e5".to_owned()]);
    assert!(result.is_err());
}

#[test]
fn en04_check_suffix_does_not_break_matching() {
    // Scholar's mate ends with Qh4#; guessing Qh4 must still match.
    let training = Training::new(
        Position::default(),
        vec![
            "e4".to_owned(),
            "e5".to_owned(),
            "Bc4".to_owned(),
            "Nc6".to_owned(),
            "Qh5".to_owned(),
            "Nf6".to_owned(),
            "Qxf7#".to_owned(),
        ],
    )
    .expect("valid line");
    let mut training = training;
    for mv in ["e2e4", "e7e5", "f1c4", "b8c6", "d1h5", "g8f6"] {
        training.guess(mv).expect("guess");
    }
    let result = training.guess("h5f7").expect("guess");
    assert!(matches!(result, Guess::Correct { .. }), "got {result:?}");
    assert!(training.is_finished());
}
