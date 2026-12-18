//! Renders the board to a PNG so geometry and coordinates can be inspected
//! without a display. Run with `cargo test --test render -- --nocapture`.

use rusty_castle::application::Session;

#[test]
fn renders_starting_position_to_png() {
    let session = Session::default();
    let squares = session.inspected_position().squares();
    assert_eq!(squares.len(), 64);
    let occupied = squares.iter().filter(|square| square.is_some()).count();
    assert_eq!(occupied, 32, "starting position has 32 pieces");

    let surface =
        gtk4::cairo::ImageSurface::create(gtk4::cairo::Format::ARgb32, 480, 480).expect("surface");
    let cr = gtk4::cairo::Context::new(&surface).expect("context");

    // Exercise the real drawing path, including coordinates.
    rusty_castle::presentation::board::draw_board(&cr, 480, 480, &session, None, None, false);

    surface.flush();
    let path = std::env::temp_dir().join("rusty-castle-start.png");
    let mut file = std::fs::File::create(&path).expect("create png");
    surface.write_to_png(&mut file).expect("write png");
    println!("wrote {}", path.display());

    let bytes = std::fs::read(&path).expect("read png");
    assert!(bytes.len() > 1000, "png too small: {} bytes", bytes.len());
    assert_eq!(&bytes[1..4], b"PNG", "not a PNG file");
}

#[test]
fn renders_selected_square_with_highlights() {
    let session = Session::default();
    let surface =
        gtk4::cairo::ImageSurface::create(gtk4::cairo::Format::ARgb32, 480, 480).expect("surface");
    let cr = gtk4::cairo::Context::new(&surface).expect("context");

    // e2 is index 52 in board order.
    rusty_castle::presentation::board::draw_board(&cr, 480, 480, &session, Some(52), None, false);

    surface.flush();
    let path = std::env::temp_dir().join("rusty-castle-selected.png");
    let mut file = std::fs::File::create(&path).expect("create png");
    surface.write_to_png(&mut file).expect("write png");
    println!("wrote {}", path.display());
}

#[test]
fn renders_a_review_badge_on_the_destination_square() {
    use rusty_castle::application::review::{MoveQuality, destination_index};

    let mut session = Session::default();
    session.play_san_move("e4").expect("e4");
    session.play_san_move("e5").expect("e5");
    session.play_san_move("Nf3").expect("Nf3");
    // Ply 2 is e5, a ply before the live end so it stays inspected.
    session.inspect_ply(2).expect("inspect");
    assert_eq!(session.inspected_index(), Some(2));

    let surface =
        gtk4::cairo::ImageSurface::create(gtk4::cairo::Format::ARgb32, 480, 480).expect("surface");
    let cr = gtk4::cairo::Context::new(&surface).expect("context");

    // The second move's badge sits on e5.
    let index = destination_index("e7e5").expect("destination");
    rusty_castle::presentation::board::draw_board(
        &cr,
        480,
        480,
        &session,
        None,
        Some((index, MoveQuality::Blunder)),
        false,
    );

    surface.flush();
    let path = std::env::temp_dir().join("rusty-castle-badge.png");
    let mut file = std::fs::File::create(&path).expect("create png");
    surface.write_to_png(&mut file).expect("write png");
    println!("wrote {}", path.display());
}

#[test]
fn renders_a_badge_on_a_top_rank_square() {
    use rusty_castle::application::review::MoveQuality;

    let session = Session::default();
    let surface =
        gtk4::cairo::ImageSurface::create(gtk4::cairo::Format::ARgb32, 480, 480).expect("surface");
    let cr = gtk4::cairo::Context::new(&surface).expect("context");

    // h8 is the top-right square: its file letter shares the badge corner.
    rusty_castle::presentation::board::draw_board(
        &cr,
        480,
        480,
        &session,
        None,
        Some((7, MoveQuality::Blunder)),
        false,
    );

    surface.flush();
    let path = std::env::temp_dir().join("rusty-castle-badge-top.png");
    let mut file = std::fs::File::create(&path).expect("create png");
    surface.write_to_png(&mut file).expect("write png");
    println!("wrote {}", path.display());
}

/// Counts light pixels inside a badge, proving that its mark was drawn.
fn badge_light_pixels(
    quality: rusty_castle::application::review::MoveQuality,
    square: usize,
) -> usize {
    let session = Session::default();
    let mut surface =
        gtk4::cairo::ImageSurface::create(gtk4::cairo::Format::ARgb32, 480, 480).expect("surface");
    {
        let cr = gtk4::cairo::Context::new(&surface).expect("context");
        rusty_castle::presentation::board::draw_board(
            &cr,
            480,
            480,
            &session,
            None,
            Some((square, quality)),
            false,
        );
    }
    surface.flush();

    let cell = 480.0 / 8.0;
    let radius = cell * 0.17;
    let cx = (square % 8) as f64 * cell + cell - radius - cell * 0.02;
    let cy = (square / 8) as f64 * cell + radius + cell * 0.02;
    let stride = surface.stride() as usize;
    let data = surface.data().expect("surface data");
    let mut light = 0;
    for y in 0..480usize {
        for x in 0..480usize {
            let dx = x as f64 + 0.5 - cx;
            let dy = y as f64 + 0.5 - cy;
            if dx * dx + dy * dy > radius * radius {
                continue;
            }
            let offset = y * stride + x * 4;
            let word = u32::from_ne_bytes([
                data[offset],
                data[offset + 1],
                data[offset + 2],
                data[offset + 3],
            ]);
            let (r, g, b) = ((word >> 16) & 0xff, (word >> 8) & 0xff, word & 0xff);
            if r > 180 && g > 180 && b > 180 {
                light += 1;
            }
        }
    }
    light
}

#[test]
fn every_grade_draws_a_visible_mark() {
    use rusty_castle::application::review::MoveQuality;

    // A font glyph for ★ or ✓ is missing from many fonts, and Cairo's toy text
    // API does not fall back: those badges used to be empty circles.
    let qualities = [
        MoveQuality::Best,
        MoveQuality::Excellent,
        MoveQuality::Good,
        MoveQuality::Forced,
        MoveQuality::Inaccuracy,
        MoveQuality::Mistake,
        MoveQuality::Blunder,
    ];
    for (index, quality) in qualities.iter().enumerate() {
        let light = badge_light_pixels(*quality, index);
        assert!(
            light >= 5,
            "{quality:?} badge shows no mark ({light} light pixels)"
        );
    }
}

#[test]
fn renders_every_piece_with_visible_geometry() {
    use rusty_castle::presentation::pieces::draw_piece;

    let letters = ['p', 'r', 'n', 'b', 'q', 'k'];
    let cell = 96;
    let width = cell * letters.len() as i32;
    let height = cell * 2;
    let mut surface = gtk4::cairo::ImageSurface::create(gtk4::cairo::Format::ARgb32, width, height)
        .expect("surface");
    {
        let cr = gtk4::cairo::Context::new(&surface).expect("context");
        cr.set_source_rgb(1.0, 1.0, 1.0);
        cr.paint().expect("paint");
        for (column, letter) in letters.iter().enumerate() {
            for (row, white) in [true, false].iter().enumerate() {
                draw_piece(
                    &cr,
                    *letter,
                    *white,
                    (column as i32 * cell) as f64,
                    (row as i32 * cell) as f64,
                    cell as f64,
                );
            }
        }
    }
    surface.flush();

    // Every piece must leave dark pixels behind: a missing or unparsed path
    // would render as an empty square.
    let stride = surface.stride() as usize;
    let data = surface.data().expect("surface data");
    for (column, letter) in letters.iter().enumerate() {
        for (row, white) in [true, false].iter().enumerate() {
            let mut dark = 0;
            let x0 = column * cell as usize;
            let y0 = row * cell as usize;
            for y in y0..y0 + cell as usize {
                for x in x0..x0 + cell as usize {
                    let offset = y * stride + x * 4;
                    let word = u32::from_ne_bytes([
                        data[offset],
                        data[offset + 1],
                        data[offset + 2],
                        data[offset + 3],
                    ]);
                    let (r, g, b) = ((word >> 16) & 0xff, (word >> 8) & 0xff, word & 0xff);
                    if r < 100 && g < 100 && b < 100 {
                        dark += 1;
                    }
                }
            }
            assert!(
                dark > 100,
                "{letter} ({}) rendered almost nothing: {dark} dark pixels",
                if *white { "white" } else { "black" }
            );
        }
    }
    drop(data);

    let path = std::env::temp_dir().join("rusty-castle-pieces.png");
    let mut file = std::fs::File::create(&path).expect("create png");
    surface.write_to_png(&mut file).expect("write png");
    println!("wrote {}", path.display());
}

#[test]
fn review_badges_show_their_marks_at_table_size() {
    use rusty_castle::application::review::MoveQuality;

    let icon = 24i32;
    let radius = icon as f64 * 0.38;
    let cx = icon as f64 / 2.0;
    let cy = icon as f64 / 2.0;
    let qualities = [
        MoveQuality::Best,
        MoveQuality::Excellent,
        MoveQuality::Good,
        MoveQuality::Forced,
        MoveQuality::Inaccuracy,
        MoveQuality::Mistake,
        MoveQuality::Blunder,
    ];
    for quality in qualities {
        let mut surface =
            gtk4::cairo::ImageSurface::create(gtk4::cairo::Format::ARgb32, icon, icon)
                .expect("surface");
        {
            let cr = gtk4::cairo::Context::new(&surface).expect("context");
            cr.set_source_rgb(1.0, 1.0, 1.0);
            cr.paint().expect("paint");
            rusty_castle::presentation::board::draw_quality_badge(&cr, cx, cy, radius, quality);
        }
        surface.flush();

        let stride = surface.stride() as usize;
        let data = surface.data().expect("surface data");
        let mut light = 0;
        for y in 0..icon as usize {
            for x in 0..icon as usize {
                let dx = x as f64 + 0.5 - cx;
                let dy = y as f64 + 0.5 - cy;
                if dx * dx + dy * dy > radius * radius {
                    continue;
                }
                let offset = y * stride + x * 4;
                let word = u32::from_ne_bytes([
                    data[offset],
                    data[offset + 1],
                    data[offset + 2],
                    data[offset + 3],
                ]);
                let (r, g, b) = ((word >> 16) & 0xff, (word >> 8) & 0xff, word & 0xff);
                if r > 180 && g > 180 && b > 180 {
                    light += 1;
                }
            }
        }
        drop(data);
        assert!(
            light >= 3,
            "{quality:?} badge has no visible mark at table size ({light} light pixels)"
        );
    }
}

#[test]
fn renders_a_flipped_board_with_a_badge() {
    use rusty_castle::application::review::{MoveQuality, destination_index};

    let mut session = Session::default();
    session.play_san_move("e4").expect("e4");
    session.play_san_move("e5").expect("e5");
    session.inspect_ply(2).expect("inspect");

    let surface =
        gtk4::cairo::ImageSurface::create(gtk4::cairo::Format::ARgb32, 480, 480).expect("surface");
    let cr = gtk4::cairo::Context::new(&surface).expect("context");
    let index = destination_index("e7e5").expect("destination");
    rusty_castle::presentation::board::draw_board(
        &cr,
        480,
        480,
        &session,
        None,
        Some((index, MoveQuality::Blunder)),
        true,
    );

    surface.flush();
    let path = std::env::temp_dir().join("rusty-castle-flipped.png");
    let mut file = std::fs::File::create(&path).expect("create png");
    surface.write_to_png(&mut file).expect("write png");
    println!("wrote {}", path.display());
}
