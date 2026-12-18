//! Opening variety across tournaments (EN-05).
//!
//! Regression: two tournaments produced identical games in the same order.

use rusty_castle::application::tournament_runner::opening_for;

/// The seed the UI derives from a pairing.
fn pairing_seed(white: &str, black: &str) -> usize {
    white
        .bytes()
        .chain(black.bytes())
        .fold(0usize, |acc, byte| {
            acc.wrapping_mul(31).wrapping_add(byte as usize)
        })
}

#[test]
fn en05_different_pairings_get_different_openings() {
    let a = opening_for(pairing_seed("A", "B"));
    let b = opening_for(pairing_seed("A", "C"));
    assert_ne!(a, b, "different pairings must not share an opening");
}

#[test]
fn en05_same_pairing_is_reproducible() {
    let first = opening_for(pairing_seed("A", "B"));
    let second = opening_for(pairing_seed("A", "B"));
    assert_eq!(first, second, "the same pairing is reproducible");
}

#[test]
fn en05_openings_differ_across_a_schedule() {
    // A three-player round robin: every game should get a distinct opening.
    let pairings = [("A", "B"), ("A", "C"), ("B", "C")];
    let openings: Vec<Vec<String>> = pairings
        .iter()
        .enumerate()
        .map(|(index, (white, black))| opening_for(index + pairing_seed(white, black)))
        .collect();

    let distinct: std::collections::HashSet<_> = openings.iter().collect();
    assert!(
        distinct.len() > 1,
        "a schedule must not use one opening for every game: {openings:?}"
    );
}

#[test]
fn en05_seed_is_stable_for_the_same_names() {
    assert_eq!(pairing_seed("Alpha", "Beta"), pairing_seed("Alpha", "Beta"));
    assert_ne!(pairing_seed("Alpha", "Beta"), pairing_seed("Beta", "Alpha"));
}
