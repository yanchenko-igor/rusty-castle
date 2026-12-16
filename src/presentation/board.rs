//! Board rendering: squares, pieces, highlights, and coordinates.

use crate::application::Session;

use super::pieces;

/// Draws the board for the session's current position.
pub fn draw_board(
    cr: &gtk4::cairo::Context,
    width: i32,
    height: i32,
    session: &Session,
    selected: Option<usize>,
) {
    let size = width.min(height) as f64;
    let cell = size / 8.0;

    // A variant game renders its own board; otherwise the standard position.
    let squares = match session.variant() {
        Some(variant) => variant.squares(),
        None => session.inspected_position().squares(),
    };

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

    // Highlight the selected square and its legal destinations.
    if let Some(from) = selected {
        let file = (from % 8) as f64;
        let rank = (from / 8) as f64;
        cr.set_source_rgba(0.2, 0.45, 0.9, 0.45);
        cr.rectangle(file * cell, rank * cell, cell, cell);
        let _ = cr.fill();

        for target in session.legal_targets(from) {
            let file = (target % 8) as f64;
            let rank = (target / 8) as f64;
            cr.set_source_rgba(0.15, 0.35, 0.75, 0.55);
            cr.arc(
                file * cell + cell / 2.0,
                rank * cell + cell / 2.0,
                cell * 0.16,
                0.0,
                std::f64::consts::TAU,
            );
            let _ = cr.fill();
        }
    }

    for (index, piece) in squares.iter().enumerate() {
        let Some((letter, white)) = piece else {
            continue;
        };
        let file = index % 8;
        let rank = index / 8;
        pieces::draw_piece(
            cr,
            *letter,
            *white,
            file as f64 * cell,
            rank as f64 * cell,
            cell,
        );
    }

    draw_coordinates(cr, cell);
}

/// Draws file letters along the top and rank numbers along the left edge.
fn draw_coordinates(cr: &gtk4::cairo::Context, cell: f64) {
    cr.set_font_size(cell * 0.20);
    cr.select_font_face(
        "Sans",
        gtk4::cairo::FontSlant::Normal,
        gtk4::cairo::FontWeight::Bold,
    );

    // File letters sit in the top-right corner of each top-rank square, where
    // no piece glyph reaches.
    for file in 0..8 {
        let letter = (b'a' + file as u8) as char;
        let text = letter.to_string();
        let extents = cr.text_extents(&text).expect("text extents");
        let x = file as f64 * cell + cell - extents.width() - cell * 0.06;
        let y = cell * 0.22;
        if file % 2 == 0 {
            cr.set_source_rgb(0.46, 0.59, 0.34);
        } else {
            cr.set_source_rgb(0.94, 0.85, 0.71);
        }
        cr.move_to(x, y);
        let _ = cr.show_text(&text);
    }

    // Rank numbers sit in the top-left corner of each left-file square.
    for rank in 0..8 {
        let number = (8 - rank) as u8;
        let text = number.to_string();
        let x = cell * 0.06;
        let y = rank as f64 * cell + cell * 0.22;
        if rank % 2 == 0 {
            cr.set_source_rgb(0.46, 0.59, 0.34);
        } else {
            cr.set_source_rgb(0.94, 0.85, 0.71);
        }
        cr.move_to(x, y);
        let _ = cr.show_text(&text);
    }
}
