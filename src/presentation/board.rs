//! Board rendering: squares, pieces, highlights, and coordinates.

use crate::application::Session;
use crate::application::review::MoveQuality;

use super::pieces;

/// A calm slate board that sits well under the warm interface accent.
const SQUARE_LIGHT: (f64, f64, f64) = (0.788, 0.812, 0.839);
const SQUARE_DARK: (f64, f64, f64) = (0.420, 0.498, 0.580);
/// Coordinates on a light square need dark ink; on a dark square, light ink.
const COORD_ON_LIGHT: (f64, f64, f64) = (0.290, 0.345, 0.400);
const COORD_ON_DARK: (f64, f64, f64) = (0.878, 0.902, 0.925);
/// The interface accent, used for the selected square and legal targets.
const ACCENT: (f64, f64, f64) = (0.878, 0.635, 0.227);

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
    flipped: bool,
) {
    let size = width.min(height) as f64;
    let cell = size / 8.0;

    // A non-square drawing area centres the square board instead of leaving
    // it pinned to the top-left corner.
    cr.save().ok();
    cr.translate((width as f64 - size) / 2.0, (height as f64 - size) / 2.0);

    // A variant game renders its own board; otherwise the standard position.
    let squares = match session.variant() {
        Some(variant) => variant.squares(),
        None => session.inspected_position().squares(),
    };

    for rank in 0..8 {
        for file in 0..8 {
            let light = (rank + file) % 2 == 0;
            let (r, g, b) = if light { SQUARE_LIGHT } else { SQUARE_DARK };
            cr.set_source_rgb(r, g, b);
            cr.rectangle(file as f64 * cell, rank as f64 * cell, cell, cell);
            let _ = cr.fill();
        }
    }

    // Tint the move that led to the shown position. This works in play and
    // while stepping through a stored game; story variations keep their own
    // board and are not marked.
    let current = session.inspected_index().unwrap_or(session.history().len());
    if current > 0
        && !session.has_variation()
        && let Some(record) = session.history().get(current - 1)
        && let Some((from, to)) = uci_squares(&record.uci)
    {
        cr.set_source_rgba(ACCENT.0, ACCENT.1, ACCENT.2, 0.24);
        for index in [from, to] {
            let (file, rank) = screen_square(index, flipped);
            cr.rectangle(file as f64 * cell, rank as f64 * cell, cell, cell);
            let _ = cr.fill();
        }
    }

    // Highlight the selected square and its legal destinations.
    if let Some(from) = selected {
        let (file, rank) = screen_square(from, flipped);
        cr.set_source_rgba(ACCENT.0, ACCENT.1, ACCENT.2, 0.42);
        cr.rectangle(file as f64 * cell, rank as f64 * cell, cell, cell);
        let _ = cr.fill();

        for target in session.legal_targets(from) {
            let (file, rank) = screen_square(target, flipped);
            cr.set_source_rgba(ACCENT.0, ACCENT.1, ACCENT.2, 0.65);
            cr.arc(
                file as f64 * cell + cell / 2.0,
                rank as f64 * cell + cell / 2.0,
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
        let (file, rank) = screen_square(index, flipped);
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
    draw_coordinates(cr, cell, badge.map(|(index, _)| index), flipped);
    if let Some((index, quality)) = badge {
        let (file, rank) = screen_square(index, flipped);
        draw_badge(cr, file, rank, cell, quality);
    }

    cr.restore().ok();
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
    draw_quality_badge(cr, cx, cy, radius, quality);
}

/// Draws a grade badge of any size, centred at `(cx, cy)`.
///
/// The review table uses this for its small badges; the mark sizes scale with
/// the radius, so the same drawing works at board and table sizes.
pub fn draw_quality_badge(
    cr: &gtk4::cairo::Context,
    cx: f64,
    cy: f64,
    radius: f64,
    quality: MoveQuality,
) {
    cr.save().ok();

    // A soft shadow keeps the badge readable over both light and dark squares.
    cr.set_source_rgba(0.0, 0.0, 0.0, 0.35);
    cr.arc(cx, cy + radius * 0.08, radius, 0.0, std::f64::consts::TAU);
    let _ = cr.fill();

    let (r, g, b) = quality.color();
    cr.set_source_rgb(r, g, b);
    cr.arc(cx, cy, radius, 0.0, std::f64::consts::TAU);
    let _ = cr.fill();

    // Marks are defined in 45-grid units; a badge radius of 0.17 cell is the
    // board's normal size, so scale from that.
    let cell = radius / 0.17;
    draw_mark(cr, quality, cx, cy, cell);

    cr.restore().ok();
}

/// Draws the grade's mark in white, centred in the badge.
///
/// The star, check and arrow are drawn as paths instead of text: Cairo's toy
/// font API picks a single face and does not fall back per glyph, so a common
/// font such as Nimbus Sans has no ★ or ✓ and those badges came out blank.
/// The remaining marks are plain ASCII punctuation, which every font has.
fn draw_mark(cr: &gtk4::cairo::Context, quality: MoveQuality, cx: f64, cy: f64, cell: f64) {
    cr.set_source_rgb(1.0, 1.0, 1.0);
    match quality {
        MoveQuality::Best => draw_star(cr, cx, cy, cell * 0.105),
        MoveQuality::Good => draw_check(cr, cx, cy, cell),
        MoveQuality::Forced => draw_arrow(cr, cx, cy, cell),
        _ => draw_text_mark(cr, quality, cx, cy, cell),
    }
}

/// Draws a five-pointed star, the mark for the engine's first choice.
fn draw_star(cr: &gtk4::cairo::Context, cx: f64, cy: f64, radius: f64) {
    let inner = radius * 0.42;
    cr.new_path();
    for point in 0..10 {
        let angle = -std::f64::consts::FRAC_PI_2 + point as f64 * std::f64::consts::PI / 5.0;
        let r = if point % 2 == 0 { radius } else { inner };
        let x = cx + r * angle.cos();
        let y = cy + r * angle.sin();
        if point == 0 {
            cr.move_to(x, y);
        } else {
            cr.line_to(x, y);
        }
    }
    cr.close_path();
    let _ = cr.fill();
}

/// Draws a check mark, the mark for a sound move.
fn draw_check(cr: &gtk4::cairo::Context, cx: f64, cy: f64, cell: f64) {
    cr.set_line_width(cell * 0.045);
    cr.set_line_cap(gtk4::cairo::LineCap::Round);
    cr.set_line_join(gtk4::cairo::LineJoin::Round);
    cr.new_path();
    cr.move_to(cx - cell * 0.085, cy + cell * 0.005);
    cr.line_to(cx - cell * 0.02, cy + cell * 0.07);
    cr.line_to(cx + cell * 0.095, cy - cell * 0.075);
    let _ = cr.stroke();
}

/// Draws an arrow, the mark for a move that had no alternative.
fn draw_arrow(cr: &gtk4::cairo::Context, cx: f64, cy: f64, cell: f64) {
    cr.set_line_width(cell * 0.04);
    cr.set_line_cap(gtk4::cairo::LineCap::Round);
    cr.set_line_join(gtk4::cairo::LineJoin::Round);
    cr.new_path();
    cr.move_to(cx - cell * 0.09, cy);
    cr.line_to(cx + cell * 0.07, cy);
    cr.move_to(cx + cell * 0.025, cy - cell * 0.055);
    cr.line_to(cx + cell * 0.07, cy);
    cr.line_to(cx + cell * 0.025, cy + cell * 0.055);
    let _ = cr.stroke();
}

/// Draws the punctuation marks (`!`, `?`, `?!`, `??`) with the system font.
fn draw_text_mark(cr: &gtk4::cairo::Context, quality: MoveQuality, cx: f64, cy: f64, cell: f64) {
    let symbol = quality.symbol();
    // "??" is wider than the others, so the font size shrinks to fit.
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
        cr.move_to(
            cx - extents.width() / 2.0 - extents.x_bearing(),
            cy - extents.height() / 2.0 - extents.y_bearing(),
        );
        let _ = cr.show_text(symbol);
    }
}

/// Converts a UCI move to the origin and destination board indices.
fn uci_squares(uci: &str) -> Option<(usize, usize)> {
    let bytes = uci.as_bytes();
    if bytes.len() < 4 {
        return None;
    }
    Some((
        uci_square(bytes[0], bytes[1])?,
        uci_square(bytes[2], bytes[3])?,
    ))
}

fn uci_square(file: u8, rank: u8) -> Option<usize> {
    let file = file.checked_sub(b'a')?;
    let rank = rank.checked_sub(b'1')?;
    if file > 7 || rank > 7 {
        return None;
    }
    Some((7 - rank) as usize * 8 + file as usize)
}

/// The screen `(file, rank)` of a board index, honouring the board flip.
fn screen_square(index: usize, flipped: bool) -> (usize, usize) {
    let file = index % 8;
    let rank = index / 8;
    if flipped {
        (7 - file, 7 - rank)
    } else {
        (file, rank)
    }
}

/// Draws file letters along the top and rank numbers along the left edge.
///
/// The file letter of `badge` is skipped when the badge sits on a top-rank
/// square, because both would occupy the same corner.
fn draw_coordinates(cr: &gtk4::cairo::Context, cell: f64, badge: Option<usize>, flipped: bool) {
    let badge = badge.map(|index| {
        let (file, rank) = screen_square(index, flipped);
        rank * 8 + file
    });
    cr.set_font_size(cell * 0.22);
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
        let board_file = if flipped { 7 - file } else { file };
        let letter = (b'a' + board_file as u8) as char;
        let text = letter.to_string();
        let extents = cr.text_extents(&text).expect("text extents");
        let x = file as f64 * cell + cell - extents.width() - cell * 0.06;
        let y = cell * 0.22;
        let (r, g, b) = if file % 2 == 0 {
            COORD_ON_LIGHT
        } else {
            COORD_ON_DARK
        };
        cr.set_source_rgb(r, g, b);
        cr.move_to(x, y);
        let _ = cr.show_text(&text);
    }

    // Rank numbers sit in the top-left corner of each left-file square.
    for rank in 0..8 {
        let number = if flipped { rank + 1 } else { 8 - rank } as u8;
        let text = number.to_string();
        let x = cell * 0.06;
        let y = rank as f64 * cell + cell * 0.22;
        let (r, g, b) = if rank % 2 == 0 {
            COORD_ON_LIGHT
        } else {
            COORD_ON_DARK
        };
        cr.set_source_rgb(r, g, b);
        cr.move_to(x, y);
        let _ = cr.show_text(&text);
    }
}
