//! Regression: UI refresh must not hold a session borrow while re-entering
//! handlers that mutate the session (row selection, move list rebuild).

use std::cell::RefCell;
use std::rc::Rc;

use rusty_castle::application::Session;

/// Mirrors the presentation refresh path: snapshot state, drop the borrow,
/// then re-enter a handler that mutates the session.
#[test]
fn refresh_snapshot_then_reenter_does_not_panic() {
    let session = Rc::new(RefCell::new(Session::default()));
    session
        .borrow_mut()
        .play_coordinate_move("e2e4")
        .expect("legal move");

    // Snapshot phase (what refresh does).
    let (history_len, inspected) = {
        let session = session.borrow();
        (session.history().len(), session.inspected_index())
    };
    assert_eq!(history_len, 1);
    assert_eq!(inspected, None);

    // Re-entry phase (what row selection does after the list is rebuilt).
    let changed = session.borrow_mut().inspect_ply(0).is_ok();
    assert!(changed);

    // A second refresh must still work.
    let (history_len, inspected) = {
        let session = session.borrow();
        (session.history().len(), session.inspected_index())
    };
    assert_eq!(history_len, 1);
    assert_eq!(inspected, Some(0));
}

/// The old bug: holding a borrow across a call that borrows mutably panics.
#[test]
fn nested_borrow_is_the_documented_hazard() {
    let session = Rc::new(RefCell::new(Session::default()));
    let outer = session.borrow();
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        session.borrow_mut();
    }));
    drop(outer);
    assert!(result.is_err(), "nested borrow_mut must panic");
}

/// Playing a move then refreshing repeatedly stays stable.
#[test]
fn repeated_move_and_refresh_cycles_are_stable() {
    let session = Rc::new(RefCell::new(Session::default()));
    for mv in ["e2e4", "e7e5", "g1f3", "b8c6"] {
        session
            .borrow_mut()
            .play_coordinate_move(mv)
            .expect("legal");
        let snapshot = {
            let session = session.borrow();
            session.history().len()
        };
        assert!(snapshot > 0);
        let _ = session.borrow_mut().inspect_ply(0);
    }
    assert_eq!(session.borrow().history().len(), 4);
}
