//! Renders the starting board to a PNG so piece geometry can be inspected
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

    let cell = 480.0 / 8.0;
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
            cr.fill().expect("fill");
        }
    }

    for (index, piece) in squares.iter().enumerate() {
        let Some((letter, white)) = piece else {
            continue;
        };
        let file = index % 8;
        let rank = index / 8;
        rs_board::presentation::pieces::draw_piece(
            &cr,
            *letter,
            *white,
            file as f64 * cell,
            rank as f64 * cell,
            cell,
        );
    }

    surface.flush();
    let path = std::env::temp_dir().join("rs-board-start.png");
    let mut file = std::fs::File::create(&path).expect("create png");
    surface.write_to_png(&mut file).expect("write png");
    println!("wrote {}", path.display());

    // Verify the image is not blank by reading the written PNG back.
    let bytes = std::fs::read(&path).expect("read png");
    assert!(bytes.len() > 1000, "png too small: {} bytes", bytes.len());
    assert_eq!(&bytes[1..4], b"PNG", "not a PNG file");
}
