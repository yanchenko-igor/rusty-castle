//! Regression: rebuilding the move list must not recurse through
//! `row-selected` -> refresh -> rebuild -> `select_row`.
//!
//! Runs the real GTK widgets headlessly. Skips when no display is available.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gtk::prelude::*;
use gtk4 as gtk;

use rusty_castle::application::Session;

fn gtk_ready() -> bool {
    gtk::init().is_ok()
}

#[test]
fn move_list_rebuild_does_not_recurse() {
    if !gtk_ready() {
        eprintln!("skipping: no GTK display available");
        return;
    }

    let session = Rc::new(RefCell::new(Session::default()));
    session
        .borrow_mut()
        .play_coordinate_move("e2e4")
        .expect("legal move");

    let moves = gtk::ListBox::new();
    moves.set_selection_mode(gtk::SelectionMode::Single);

    let updating = Rc::new(Cell::new(false));
    let refresh_count = Rc::new(Cell::new(0usize));

    // Mirrors the presentation wiring exactly.
    let refresh = {
        let session = session.clone();
        let moves = moves.clone();
        let updating = updating.clone();
        let refresh_count = refresh_count.clone();
        Rc::new(move || {
            refresh_count.set(refresh_count.get() + 1);
            assert!(
                refresh_count.get() < 50,
                "refresh recursed {} times",
                refresh_count.get()
            );

            let (history, inspected) = {
                let session = session.borrow();
                (
                    session
                        .history()
                        .iter()
                        .map(|record| record.san.clone())
                        .collect::<Vec<_>>(),
                    session.inspected_index(),
                )
            };

            updating.set(true);
            rebuild(&moves, &history, inspected);
            updating.set(false);
        })
    };

    {
        let session = session.clone();
        let refresh = refresh.clone();
        let updating = updating.clone();
        moves.connect_row_selected(move |_, row| {
            if updating.get() {
                return;
            }
            let Some(row) = row else { return };
            let ply = row.index() as usize;
            let changed = session.borrow_mut().inspect_ply(ply).is_ok();
            if changed {
                refresh();
            }
        });
    }

    // This is the call that used to overflow the stack.
    refresh();
    assert_eq!(refresh_count.get(), 1, "one refresh, no recursion");

    // Selecting a row by hand still works and refreshes once.
    if let Some(row) = moves.row_at_index(0) {
        moves.select_row(Some(&row));
    }
    assert_eq!(refresh_count.get(), 2, "manual selection refreshes once");
}

fn rebuild(moves: &gtk::ListBox, history: &[String], inspected: Option<usize>) {
    while let Some(child) = moves.first_child() {
        moves.remove(&child);
    }
    let start = gtk::Label::new(Some("Start"));
    moves.append(&start);
    for (index, san) in history.iter().enumerate() {
        let number = index / 2 + 1;
        let label = if index % 2 == 0 {
            format!("{number}. {san}")
        } else {
            format!("{number}... {san}")
        };
        moves.append(&gtk::Label::new(Some(&label)));
    }
    let selected = inspected.unwrap_or(history.len());
    if let Some(row) = moves.row_at_index(selected as i32) {
        moves.select_row(Some(&row));
    }
}
