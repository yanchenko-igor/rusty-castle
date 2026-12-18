//! Annotation acceptance seeds (EN-04).

use rusty_castle::application::annotation::{Annotations, Nag};

#[test]
fn en04_comment_is_stored_and_rendered() {
    let mut annotations = Annotations::default();
    annotations.set_comment(0, "A strong opening move");
    assert_eq!(
        annotations.get(0).expect("entry").comment.as_deref(),
        Some("A strong opening move")
    );
    assert_eq!(annotations.render(0), " { A strong opening move }");
}

#[test]
fn en04_nags_render_as_symbols() {
    let mut annotations = Annotations::default();
    annotations.add_nag(2, Nag::BRILLIANT);
    assert_eq!(annotations.render(2), "!!");
}

#[test]
fn en04_unknown_nag_renders_as_dollar_code() {
    let mut annotations = Annotations::default();
    annotations.add_nag(1, Nag(42));
    assert_eq!(annotations.render(1), "$42");
}

#[test]
fn en04_duplicate_nags_are_ignored() {
    let mut annotations = Annotations::default();
    annotations.add_nag(0, Nag::GOOD);
    annotations.add_nag(0, Nag::GOOD);
    assert_eq!(annotations.get(0).expect("entry").nags.len(), 1);
}

#[test]
fn en04_nag_can_be_removed() {
    let mut annotations = Annotations::default();
    annotations.add_nag(0, Nag::MISTAKE);
    annotations.remove_nag(0, Nag::MISTAKE);
    assert!(annotations.get(0).is_none());
}

#[test]
fn en04_comment_can_be_cleared() {
    let mut annotations = Annotations::default();
    annotations.set_comment(0, "note");
    annotations.clear_comment(0);
    assert!(annotations.get(0).is_none());
}

#[test]
fn en04_comment_and_nag_combine() {
    let mut annotations = Annotations::default();
    annotations.add_nag(3, Nag::BLUNDER);
    annotations.set_comment(3, "loses a piece");
    assert_eq!(annotations.render(3), "?? { loses a piece }");
}

#[test]
fn en04_annotation_beyond_the_game_is_rejected() {
    let mut annotations = Annotations::default();
    annotations.set_comment(5, "too far");
    assert!(annotations.validate(3).is_err());
    assert!(annotations.validate(6).is_ok());
}

#[test]
fn en04_unannotated_ply_renders_empty() {
    let annotations = Annotations::default();
    assert_eq!(annotations.render(0), "");
    assert!(annotations.get(0).is_none());
}

#[test]
fn en04_annotations_do_not_alter_move_structure() {
    // Annotations are keyed by ply and never reorder or drop moves.
    let mut annotations = Annotations::default();
    annotations.set_comment(1, "second move");
    annotations.set_comment(0, "first move");
    assert_eq!(
        annotations.get(0).expect("first").comment.as_deref(),
        Some("first move")
    );
    assert_eq!(
        annotations.get(1).expect("second").comment.as_deref(),
        Some("second move")
    );
}
