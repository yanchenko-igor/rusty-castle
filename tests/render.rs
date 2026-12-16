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
    rs_board::presentation::board::draw_board(&cr, 480, 480, &session, None);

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
    rs_board::presentation::board::draw_board(&cr, 480, 480, &session, Some(52));

    surface.flush();
    let path = std::env::temp_dir().join("rs-board-selected.png");
    let mut file = std::fs::File::create(&path).expect("create png");
    surface.write_to_png(&mut file).expect("write png");
    println!("wrote {}", path.display());
}
