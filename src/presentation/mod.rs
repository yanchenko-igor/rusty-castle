//! GTK4 presentation: widgets project application state and submit intent.

use gtk4 as gtk;

use gtk::prelude::*;
use gtk::{Application, ApplicationWindow, DrawingArea, Orientation};

use crate::application::Session;

const APP_ID: &str = "local.forgejo.igor.RsBoard";

pub fn run() -> gtk::glib::ExitCode {
    let app = Application::builder().application_id(APP_ID).build();
    app.connect_activate(build_ui);
    app.run()
}

fn build_ui(app: &Application) {
    let session = std::rc::Rc::new(std::cell::RefCell::new(Session::default()));

    let board = DrawingArea::builder()
        .content_width(480)
        .content_height(480)
        .hexpand(true)
        .vexpand(true)
        .build();

    {
        let session = session.clone();
        board.set_draw_func(move |area, cr, width, height| {
            draw_board(area, cr, width, height, &session.borrow());
        });
    }

    let status = gtk::Label::new(Some("White to move"));
    status.set_xalign(0.0);

    let entry = gtk::Entry::builder()
        .placeholder_text("Move (e2e4 or Nf3)")
        .build();

    {
        let session = session.clone();
        let board = board.clone();
        let status = status.clone();
        entry.connect_activate(move |entry| {
            let text = entry.text().to_string();
            let result = {
                let mut session = session.borrow_mut();
                session
                    .play_coordinate_move(&text)
                    .or_else(|_| session.play_san_move(&text))
            };
            match result {
                Ok(()) => {
                    entry.set_text("");
                    status.set_text(&session.borrow().status_text());
                    board.queue_draw();
                }
                Err(error) => status.set_text(&format!("{error}")),
            }
        });
    }

    let content = gtk::Box::new(Orientation::Vertical, 8);
    content.set_margin_top(12);
    content.set_margin_bottom(12);
    content.set_margin_start(12);
    content.set_margin_end(12);
    content.append(&board);
    content.append(&status);
    content.append(&entry);

    let window = ApplicationWindow::builder()
        .application(app)
        .title("rs-board")
        .default_width(560)
        .default_height(640)
        .child(&content)
        .build();
    window.present();
}

fn draw_board(
    area: &DrawingArea,
    cr: &gtk::cairo::Context,
    width: i32,
    height: i32,
    session: &Session,
) {
    let size = width.min(height) as f64;
    let cell = size / 8.0;
    let squares = session.inspected_position().squares();

    for rank in 0..8 {
        for file in 0..8 {
            let light = (rank + file) % 2 == 0;
            let (r, g, b) = if light {
                (0.94, 0.85, 0.71)
            } else {
                (0.46, 0.59, 0.34)
            };
            cr.set_source_rgb(r, g, b);
            cr.rectangle(file as f64 * cell, rank as f64 * cell, cell, cell);
            let _ = cr.fill();
        }
    }

    cr.set_font_size(cell * 0.72);
    for (index, piece) in squares.iter().enumerate() {
        let Some((letter, white)) = piece else {
            continue;
        };
        let file = index % 8;
        let rank = index / 8;
        let glyph = match (letter, white) {
            ('p', true) => '\u{2659}',
            ('n', true) => '\u{2658}',
            ('b', true) => '\u{2657}',
            ('r', true) => '\u{2656}',
            ('q', true) => '\u{2655}',
            ('k', true) => '\u{2654}',
            ('p', false) => '\u{265F}',
            ('n', false) => '\u{265E}',
            ('b', false) => '\u{265D}',
            ('r', false) => '\u{265C}',
            ('q', false) => '\u{265B}',
            ('k', false) => '\u{265A}',
            _ => continue,
        };
        let text = glyph.to_string();
        let extents = cr.text_extents(&text).expect("text extents");
        let x = file as f64 * cell + (cell - extents.width()) / 2.0 - extents.x_bearing();
        let y = rank as f64 * cell + (cell - extents.height()) / 2.0 - extents.y_bearing();
        if *white {
            cr.set_source_rgb(1.0, 1.0, 1.0);
        } else {
            cr.set_source_rgb(0.08, 0.08, 0.08);
        }
        cr.move_to(x, y);
        let _ = cr.show_text(&text);
    }

    let _ = area;
}
