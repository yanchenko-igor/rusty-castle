//! Small presentation helpers shared by the views.

use gtk4 as gtk;

use gtk::prelude::*;

use crate::application::Session;

/// Converts a board index (0 = a8) to algebraic notation.
pub fn square_name(index: usize) -> String {
    let file = (b'a' + (index % 8) as u8) as char;
    let rank = (b'8' - (index / 8) as u8) as char;
    format!("{file}{rank}")
}

/// Formats a clock duration as `mm:ss`, `h:mm:ss` or `Nd`.
pub fn format_duration(duration: std::time::Duration) -> String {
    let total = duration.as_secs();
    if total >= 86_400 {
        format!("{}d", total / 86_400)
    } else if total >= 3_600 {
        format!(
            "{}:{:02}:{:02}",
            total / 3_600,
            (total % 3_600) / 60,
            total % 60
        )
    } else {
        format!("{:02}:{:02}", total / 60, total % 60)
    }
}

/// Cycles a square through empty, white pieces, then black pieces.
pub fn cycle_piece(current: Option<(char, bool)>) -> Option<(char, bool)> {
    const ORDER: [(char, bool); 12] = [
        ('p', true),
        ('n', true),
        ('b', true),
        ('r', true),
        ('q', true),
        ('k', true),
        ('p', false),
        ('n', false),
        ('b', false),
        ('r', false),
        ('q', false),
        ('k', false),
    ];
    match current {
        None => Some(ORDER[0]),
        Some(piece) => {
            let position = ORDER.iter().position(|candidate| *candidate == piece);
            match position {
                Some(index) if index + 1 < ORDER.len() => Some(ORDER[index + 1]),
                _ => None,
            }
        }
    }
}

/// Points the variant dropdown at the session's actual variant.
///
/// The dropdown is a view of session state; it must never disagree with the
/// board after Restart, New, or loading a game.
pub fn sync_variant_dropdown(dropdown: &gtk::DropDown, session: &Session) {
    let index = if session.is_chess960() {
        crate::domain::variants::PROFILES
            .iter()
            .position(|profile| profile.chess960)
            .unwrap_or(0)
    } else {
        match session.variant() {
            Some(variant) => crate::domain::variants::PROFILES
                .iter()
                .position(|profile| profile.variant == variant.variant)
                .unwrap_or(0),
            None => 0,
        }
    };
    if dropdown.selected() != index as u32 {
        dropdown.set_selected(index as u32);
    }
}

/// Asks which piece a pawn promotes to. Returns the UCI suffix, or `None`
/// when the dialog is dismissed.
pub fn ask_promotion(parent: &gtk::ApplicationWindow) -> Option<&'static str> {
    let window = gtk::Window::builder()
        .title("Promote to")
        .transient_for(parent)
        .modal(true)
        .resizable(false)
        .build();

    let row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    row.set_margin_top(12);
    row.set_margin_bottom(12);
    row.set_margin_start(12);
    row.set_margin_end(12);

    let chosen: std::rc::Rc<std::cell::RefCell<Option<&'static str>>> =
        std::rc::Rc::new(std::cell::RefCell::new(None));
    let loop_ = gtk::glib::MainLoop::new(None, false);

    for (label, suffix) in [
        ("Queen", "q"),
        ("Rook", "r"),
        ("Bishop", "b"),
        ("Knight", "n"),
    ] {
        let button = gtk::Button::with_label(label);
        let chosen = chosen.clone();
        let loop_ = loop_.clone();
        let window = window.clone();
        button.connect_clicked(move |_| {
            *chosen.borrow_mut() = Some(suffix);
            window.close();
            loop_.quit();
        });
        row.append(&button);
    }

    let cancel = gtk::Button::with_label("Cancel");
    {
        let loop_ = loop_.clone();
        let window = window.clone();
        cancel.connect_clicked(move |_| {
            window.close();
            loop_.quit();
        });
    }
    row.append(&cancel);

    window.set_child(Some(&row));
    window.present();
    loop_.run();

    *chosen.borrow()
}
