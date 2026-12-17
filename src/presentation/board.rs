//! Board rendering: squares, pieces, highlights, and coordinates.

use crate::application::Session;
use crate::application::review::MoveQuality;

use super::pieces;

/// Draws the board for the session's current position.
///
/// `badge` is the grade of the move that led to the position being shown, as a
/// board index of the destination square and the grade to draw there.
pub fn draw_board(
    cr: &gtk4::cairo::Context,
    width: i32,
    height: i32,
    session: &Session,
    selected: Option<usize>,
    badge: Option<(usize, MoveQuality)>,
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

    // The grade of the move just played sits in the corner of its destination
    // square, the way review tools mark a move on the board. Coordinates are
    // drawn first so the badge stays on top of them.
    draw_coordinates(cr, cell, badge.map(|(index, _)| index));
    if let Some((index, quality)) = badge {
        draw_badge(cr, index % 8, index / 8, cell, quality);
    }
}

/// Draws a round grade badge in the top-right corner of a square.
fn draw_badge(
    cr: &gtk4::cairo::Context,
    file: usize,
    rank: usize,
    cell: f64,
    quality: MoveQuality,
) {
    let radius = cell * 0.17;
    let cx = file as f64 * cell + cell - radius - cell * 0.02;
    let cy = rank as f64 * cell + radius + cell * 0.02;

    // A soft shadow keeps the badge readable over both light and dark squares.
    cr.set_source_rgba(0.0, 0.0, 0.0, 0.35);
    cr.arc(cx, cy + 1.0, radius, 0.0, std::f64::consts::TAU);
    let _ = cr.fill();

    let (r, g, b) = quality.color();
    cr.set_source_rgb(r, g, b);
    cr.arc(cx, cy, radius, 0.0, std::f64::consts::TAU);
    let _ = cr.fill();

    // The mark itself, centred in the badge. "??" is wider than the others, so
    // the font size shrinks to fit.
    let symbol = quality.symbol();
    let size = if symbol.len() > 1 {
        cell * 0.18
    } else {
        cell * 0.24
    };
    cr.set_font_size(size);
    cr.select_font_face(
        "Sans",
        gtk4::cairo::FontSlant::Normal,
        gtk4::cairo::FontWeight::Bold,
    );
    if let Ok(extents) = cr.text_extents(symbol) {
        cr.set_source_rgb(1.0, 1.0, 1.0);
        cr.move_to(
            cx - extents.width() / 2.0 - extents.x_bearing(),
            cy - extents.height() / 2.0 - extents.y_bearing(),
        );
        let _ = cr.show_text(symbol);
    }
}

/// Draws file letters along the top and rank numbers along the left edge.
///
/// The file letter of `badge` is skipped when the badge sits on a top-rank
/// square, because both would occupy the same corner.
fn draw_coordinates(cr: &gtk4::cairo::Context, cell: f64, badge: Option<usize>) {
    cr.set_font_size(cell * 0.20);
    cr.select_font_face(
        "Sans",
        gtk4::cairo::FontSlant::Normal,
        gtk4::cairo::FontWeight::Bold,
    );

    // File letters sit in the top-right corner of each top-rank square, where
    // no piece glyph reaches.
    for file in 0..8 {
        if badge == Some(file) {
            continue;
        }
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
