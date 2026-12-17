//! Renders the board to a PNG so geometry and coordinates can be inspected
//! without a display. Run with `cargo test --test render -- --nocapture`.

use rs_board::application::Session;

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
    rs_board::presentation::board::draw_board(&cr, 480, 480, &session, None, None);

    surface.flush();
    let path = std::env::temp_dir().join("rs-board-start.png");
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
    rs_board::presentation::board::draw_board(&cr, 480, 480, &session, Some(52), None);

    surface.flush();
    let path = std::env::temp_dir().join("rs-board-selected.png");
    let mut file = std::fs::File::create(&path).expect("create png");
    surface.write_to_png(&mut file).expect("write png");
    println!("wrote {}", path.display());
}

#[test]
fn renders_a_review_badge_on_the_destination_square() {
    use rs_board::application::review::{MoveQuality, destination_index};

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
    rs_board::presentation::board::draw_board(
        &cr,
        480,
        480,
        &session,
        None,
        Some((index, MoveQuality::Blunder)),
    );

    surface.flush();
    let path = std::env::temp_dir().join("rs-board-badge.png");
    let mut file = std::fs::File::create(&path).expect("create png");
    surface.write_to_png(&mut file).expect("write png");
    println!("wrote {}", path.display());
}

#[test]
fn renders_a_badge_on_a_top_rank_square() {
    use rs_board::application::review::MoveQuality;

    let session = Session::default();
    let surface =
        gtk4::cairo::ImageSurface::create(gtk4::cairo::Format::ARgb32, 480, 480).expect("surface");
    let cr = gtk4::cairo::Context::new(&surface).expect("context");

    // h8 is the top-right square: its file letter shares the badge corner.
    rs_board::presentation::board::draw_board(
        &cr,
        480,
        480,
        &session,
        None,
        Some((7, MoveQuality::Blunder)),
    );

    surface.flush();
    let path = std::env::temp_dir().join("rs-board-badge-top.png");
    let mut file = std::fs::File::create(&path).expect("create png");
    surface.write_to_png(&mut file).expect("write png");
    println!("wrote {}", path.display());
}

/// Counts light pixels inside a badge, proving that its mark was drawn.
fn badge_light_pixels(quality: rs_board::application::review::MoveQuality, square: usize) -> usize {
    let session = Session::default();
    let mut surface =
        gtk4::cairo::ImageSurface::create(gtk4::cairo::Format::ARgb32, 480, 480).expect("surface");
    {
        let cr = gtk4::cairo::Context::new(&surface).expect("context");
        rs_board::presentation::board::draw_board(
            &cr,
            480,
            480,
            &session,
            None,
            Some((square, quality)),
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
    use rs_board::application::review::MoveQuality;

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
