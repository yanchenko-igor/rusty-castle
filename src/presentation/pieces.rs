//! Vector geometry for the twelve chess pieces, drawn with Cairo.
//!
//! Pieces are defined on a 45x45 grid (classic Cburnett geometry) and scaled
//! to the target square. Paths are parsed with `svgtypes`, so rendering is
//! independent of installed fonts.

use svgtypes::{PathParser, PathSegment};

const PAWN: &str = "M22.5 9c-2.21 0-4 1.79-4 4 0 .89.29 1.71.78 2.38C17.33 16.5 16 18.59 16 21c0 2.03.94 3.84 2.41 5.03-3 1.06-7.41 5.55-7.41 13.47h23c0-7.92-4.41-12.41-7.41-13.47 1.47-1.19 2.41-3 2.41-5.03 0-2.41-1.33-4.5-3.28-5.62.49-.67.78-1.49.78-2.38 0-2.21-1.79-4-4-4z";

const KNIGHT_BODY: &str = "M22 10C32.5 11 38.5 18 38 39L15 39C15 30 25 32.5 23 18";
const KNIGHT_HEAD: &str = "M24 18C24.38 20.91 18.45 25.37 16 27C13 29 13.18 31.34 11 31C9.958 30.06 12.41 27.96 11 28C10 28 11.19 29.23 10 30C9 30 5.997 31 6 26C6 24 12 14 12 14C12 14 13.89 12.1 14 10.5C13.27 9.506 13.5 8.5 13.5 7.5C14.5 6.5 16.5 10 16.5 10L18.5 10C18.5 10 19.28 8.008 21 7C22 7 22 10 22 10";
const KNIGHT_EYE: &str = "M9.5 25.5A0.5 0.5 0 1 1 8.5 25.5A0.5 0.5 0 1 1 9.5 25.5Z";
const KNIGHT_EYE_SIDE: &str =
    "M14.933 15.75A0.5 1.5 30 1 1 14.067 15.25A0.5 1.5 30 1 1 14.933 15.75Z";
const KNIGHT_HIGHLIGHT: &str = "M24.55 10.4L24.1 11.85L24.6 12C27.75 13 30.25 14.49 32.5 18.75C34.75 23.01 35.75 29.06 35.25 39L35.2 39.5L37.45 39.5L37.5 39C38 28.94 36.62 22.15 34.25 17.66C31.88 13.17 28.46 11.02 25.06 10.5L24.55 10.4Z";

const QUEEN_CROWN: &str = "M9 26C17.5 24.5 30 24.5 36 26L38.5 13.5L31 25L30.7 10.9L25.5 24.5L22.5 10L19.5 24.5L14.3 10.9L14 25L6.5 13.5L9 26Z";
const QUEEN_BODY: &str = "M9 26C9 28 10.5 28 11.5 30C12.5 31.5 12.5 31 12 33.5C10.5 34.5 11 36 11 36C9.5 37.5 11 38.5 11 38.5C17.5 39.5 27.5 39.5 34 38.5C34 38.5 35.5 37.5 34 36C34 36 34.5 34.5 33 33.5C32.5 31 32.5 31.5 33.5 30C34.5 28 36 28 36 26C27.5 24.5 17.5 24.5 9 26Z";
const QUEEN_DETAIL_1: &str = "M11.5 30C15 29 30 29 33.5 30";
const QUEEN_DETAIL_2: &str = "M12 33.5C18 32.5 27 32.5 33 33.5";
const QUEEN_BASE: &str = "M11 38.5A35 35 1 0 0 34 38.5";
const QUEEN_ARC_1: &str = "M11 29A35 35 1 0 1 34 29";
const QUEEN_ARC_2: &str = "M11.5 34.5A35 35 1 0 0 33.5 34.5";
const QUEEN_ARC_3: &str = "M10.5 37.5A35 35 1 0 0 34.5 37.5";
const QUEEN_LINE: &str = "M12.5 31.5L32.5 31.5";
const QUEEN_CAP_1: &str = "M6 10A2 2 0 1 1 6 14A2 2 0 1 1 6 10Z";
const QUEEN_CAP_2: &str = "M14 7A2 2 0 1 1 14 11A2 2 0 1 1 14 7Z";
const QUEEN_CAP_3: &str = "M22.5 6A2 2 0 1 1 22.5 10A2 2 0 1 1 22.5 6Z";
const QUEEN_CAP_4: &str = "M31 7A2 2 0 1 1 31 11A2 2 0 1 1 31 7Z";
const QUEEN_CAP_5: &str = "M39 10A2 2 0 1 1 39 14A2 2 0 1 1 39 10Z";

const KING_CROSS: &str = "M22.5 11.63V6M20 8h5";
const KING_CROSS_VERTICAL: &str = "M22.5 11.63L22.5 6";
const KING_CROSS_HORIZONTAL: &str = "M20 8L25 8";
const KING_MITRE: &str = "M22.5 25C22.5 25 27 17.5 25.5 14.5C25.5 14.5 24.5 12 22.5 12C20.5 12 19.5 14.5 19.5 14.5C18 17.5 22.5 25 22.5 25";
const KING_BODY: &str = "M12.5 37C18 40.5 27 40.5 32.5 37L32.5 30C32.5 30 41.5 25.5 38.5 19.5C34.5 13 25 16 22.5 23.5L22.5 27L22.5 23.5C20 16 10.5 13 6.5 19.5C3.5 25.5 12.5 30 12.5 30L12.5 37";
const KING_DETAILS: &str =
    "M12.5 30C18 27 27 27 32.5 30M12.5 33.5C18 30.5 27 30.5 32.5 33.5M12.5 37C18 34 27 34 32.5 37";
const KING_HIGHLIGHT: &str = "M32 29.5C32 29.5 40.5 25.5 38.03 19.85C34.15 14 25 18 22.5 24.5L22.5 26.6L22.5 24.5C20 18 10.85 14 6.97 19.85C4.5 25.5 13 29.5 13 29.5";

/// How a shape is painted.
#[derive(Clone, Copy)]
enum Ink {
    /// Filled with the piece colour and outlined in black.
    Body,
    /// A structural line that is always black (no fill).
    Line,
    /// A detail line in the colour that contrasts with the piece.
    Detail,
    /// A small mark filled and outlined in the contrasting colour (eyes).
    Accent,
}

/// One path of a piece on the 45x45 grid.
struct Shape {
    data: &'static str,
    ink: Ink,
}

/// The Cburnett rook: base, collar, body, shoulder and crenellated crown.
///
/// The detail lines are white on a black rook and black on a white one, which
/// is why they are separate shapes rather than one filled silhouette.
const BLACK_ROOK_SHAPES: &[Shape] = &[
    Shape {
        data: "M9 39L36 39L36 36L9 36Z",
        ink: Ink::Body,
    },
    Shape {
        data: "M12.5 32L14 29.5L31 29.5L32.5 32Z",
        ink: Ink::Body,
    },
    Shape {
        data: "M12 36L12 32L33 32L33 36Z",
        ink: Ink::Body,
    },
    Shape {
        data: "M14 29.5L14 16.5L31 16.5L31 29.5Z",
        ink: Ink::Body,
    },
    Shape {
        data: "M14 16.5L11 14L34 14L31 16.5Z",
        ink: Ink::Body,
    },
    Shape {
        data: "M11 14L11 9L15 9L15 11L20 11L20 9L25 9L25 11L30 11L30 9L34 9L34 14Z",
        ink: Ink::Body,
    },
    Shape {
        data: "M12 35.5L33 35.5M13 31.5L32 31.5M14 29.5L31 29.5M14 16.5L31 16.5M11 14L34 14",
        ink: Ink::Detail,
    },
];

/// The white rook, with the detail lines sitting on top of the body.
const WHITE_ROOK_SHAPES: &[Shape] = &[
    Shape {
        data: "M9 39L36 39L36 36L9 36Z",
        ink: Ink::Body,
    },
    Shape {
        data: "M12 36L12 32L33 32L33 36Z",
        ink: Ink::Body,
    },
    Shape {
        data: "M11 14L11 9L15 9L15 11L20 11L20 9L25 9L25 11L30 11L30 9L34 9L34 14",
        ink: Ink::Body,
    },
    Shape {
        data: "M14 16.5L11 14L34 14L31 16.5Z",
        ink: Ink::Body,
    },
    Shape {
        data: "M14 29.5L14 16.5L31 16.5L31 29.5Z",
        ink: Ink::Body,
    },
    Shape {
        data: "M12.5 32L14 29.5L31 29.5L32.5 32Z",
        ink: Ink::Body,
    },
    Shape {
        data: "M12 35.5L33 35.5M13 31.5L32 31.5M14 29.5L31 29.5M14 16.5L31 16.5M11 14L34 14",
        ink: Ink::Detail,
    },
];

/// The Cburnett bishop: wavy base, mitre and knob, plus the cross details.
const BISHOP_SHAPES: &[Shape] = &[
    Shape {
        data: "M9 36C12.39 35.03 19.11 36.43 22.5 34C25.89 36.43 32.61 35.03 36 36C36 36 37.65 36.54 39 38C38.32 38.97 37.35 38.99 36 38.5C32.61 37.53 25.89 38.96 22.5 37.5C19.11 38.96 12.39 37.53 9 38.5C7.65 38.99 6.68 38.97 6 38C7.35 36.54 9 36 9 36Z",
        ink: Ink::Body,
    },
    Shape {
        data: "M15 32C17.5 34.5 27.5 34.5 30 32C30.5 30.5 30 30 30 30C30 27.5 27.5 26 27.5 26C33 24.5 33.5 14.5 22.5 10.5C11.5 14.5 12 24.5 17.5 26C17.5 26 15 27.5 15 30C15 30 14.5 30.5 15 32Z",
        ink: Ink::Body,
    },
    Shape {
        data: "M25 8A2.5 2.5 0 1 1 20 8A2.5 2.5 0 1 1 25 8Z",
        ink: Ink::Body,
    },
    Shape {
        data: "M17.5 26L27.5 26M15 30L30 30M22.5 15.5L22.5 20.5M20 18L25 18",
        ink: Ink::Detail,
    },
];

const PAWN_SHAPES: &[Shape] = &[Shape {
    data: PAWN,
    ink: Ink::Body,
}];

const WHITE_KNIGHT_SHAPES: &[Shape] = &[
    Shape {
        data: KNIGHT_BODY,
        ink: Ink::Body,
    },
    Shape {
        data: KNIGHT_HEAD,
        ink: Ink::Body,
    },
    Shape {
        data: KNIGHT_EYE,
        ink: Ink::Accent,
    },
    Shape {
        data: KNIGHT_EYE_SIDE,
        ink: Ink::Accent,
    },
];

const BLACK_KNIGHT_SHAPES: &[Shape] = &[
    Shape {
        data: KNIGHT_BODY,
        ink: Ink::Body,
    },
    Shape {
        data: KNIGHT_HEAD,
        ink: Ink::Body,
    },
    Shape {
        data: KNIGHT_EYE,
        ink: Ink::Accent,
    },
    Shape {
        data: KNIGHT_EYE_SIDE,
        ink: Ink::Accent,
    },
    Shape {
        data: KNIGHT_HIGHLIGHT,
        ink: Ink::Accent,
    },
];

const WHITE_QUEEN_SHAPES: &[Shape] = &[
    Shape {
        data: QUEEN_CROWN,
        ink: Ink::Body,
    },
    Shape {
        data: QUEEN_BODY,
        ink: Ink::Body,
    },
    Shape {
        data: QUEEN_DETAIL_1,
        ink: Ink::Detail,
    },
    Shape {
        data: QUEEN_DETAIL_2,
        ink: Ink::Detail,
    },
    Shape {
        data: QUEEN_CAP_1,
        ink: Ink::Body,
    },
    Shape {
        data: QUEEN_CAP_2,
        ink: Ink::Body,
    },
    Shape {
        data: QUEEN_CAP_3,
        ink: Ink::Body,
    },
    Shape {
        data: QUEEN_CAP_4,
        ink: Ink::Body,
    },
    Shape {
        data: QUEEN_CAP_5,
        ink: Ink::Body,
    },
];

const BLACK_QUEEN_SHAPES: &[Shape] = &[
    Shape {
        data: QUEEN_CROWN,
        ink: Ink::Body,
    },
    Shape {
        data: QUEEN_BODY,
        ink: Ink::Body,
    },
    Shape {
        data: QUEEN_DETAIL_1,
        ink: Ink::Line,
    },
    Shape {
        data: QUEEN_DETAIL_2,
        ink: Ink::Line,
    },
    Shape {
        data: QUEEN_CAP_1,
        ink: Ink::Body,
    },
    Shape {
        data: QUEEN_CAP_2,
        ink: Ink::Body,
    },
    Shape {
        data: QUEEN_CAP_3,
        ink: Ink::Body,
    },
    Shape {
        data: QUEEN_CAP_4,
        ink: Ink::Body,
    },
    Shape {
        data: QUEEN_CAP_5,
        ink: Ink::Body,
    },
    Shape {
        data: QUEEN_BASE,
        ink: Ink::Line,
    },
    Shape {
        data: QUEEN_ARC_1,
        ink: Ink::Detail,
    },
    Shape {
        data: QUEEN_LINE,
        ink: Ink::Detail,
    },
    Shape {
        data: QUEEN_ARC_2,
        ink: Ink::Detail,
    },
    Shape {
        data: QUEEN_ARC_3,
        ink: Ink::Detail,
    },
];

const WHITE_KING_SHAPES: &[Shape] = &[
    Shape {
        data: KING_CROSS,
        ink: Ink::Line,
    },
    Shape {
        data: KING_MITRE,
        ink: Ink::Body,
    },
    Shape {
        data: KING_BODY,
        ink: Ink::Body,
    },
    Shape {
        data: KING_DETAILS,
        ink: Ink::Line,
    },
];

const BLACK_KING_SHAPES: &[Shape] = &[
    Shape {
        data: KING_CROSS_VERTICAL,
        ink: Ink::Line,
    },
    Shape {
        data: KING_MITRE,
        ink: Ink::Body,
    },
    Shape {
        data: KING_BODY,
        ink: Ink::Body,
    },
    Shape {
        data: KING_CROSS_HORIZONTAL,
        ink: Ink::Line,
    },
    Shape {
        data: KING_HIGHLIGHT,
        ink: Ink::Detail,
    },
    Shape {
        data: KING_DETAILS,
        ink: Ink::Detail,
    },
];

fn shapes(letter: char, white: bool) -> &'static [Shape] {
    match letter {
        'p' => PAWN_SHAPES,
        'r' => {
            if white {
                WHITE_ROOK_SHAPES
            } else {
                BLACK_ROOK_SHAPES
            }
        }
        'n' => {
            if white {
                WHITE_KNIGHT_SHAPES
            } else {
                BLACK_KNIGHT_SHAPES
            }
        }
        'b' => BISHOP_SHAPES,
        'q' => {
            if white {
                WHITE_QUEEN_SHAPES
            } else {
                BLACK_QUEEN_SHAPES
            }
        }
        'k' => {
            if white {
                WHITE_KING_SHAPES
            } else {
                BLACK_KING_SHAPES
            }
        }
        _ => &[],
    }
}

/// Draws a piece centred in the given square.
pub fn draw_piece(cr: &gtk4::cairo::Context, letter: char, white: bool, x: f64, y: f64, size: f64) {
    let scale = size / 45.0;
    cr.save().ok();

    let inset = size * 0.06;
    cr.translate(x + inset, y + inset);
    cr.scale(scale * 0.88, scale * 0.88);
    cr.set_line_join(gtk4::cairo::LineJoin::Round);
    cr.set_line_cap(gtk4::cairo::LineCap::Round);

    for shape in shapes(letter, white) {
        append_path(cr, shape.data);
        match shape.ink {
            Ink::Body => {
                if white {
                    cr.set_source_rgb(1.0, 1.0, 1.0);
                } else {
                    cr.set_source_rgb(0.0, 0.0, 0.0);
                }
                cr.fill_preserve().ok();
                cr.set_source_rgb(0.0, 0.0, 0.0);
                cr.set_line_width(1.5);
                cr.stroke().ok();
            }
            Ink::Line => {
                cr.set_source_rgb(0.0, 0.0, 0.0);
                cr.set_line_width(1.5);
                cr.stroke().ok();
            }
            Ink::Detail => {
                // Details contrast with the body: black on white pieces,
                // white on black ones.
                let tone = if white { 0.0 } else { 1.0 };
                cr.set_source_rgb(tone, tone, tone);
                cr.set_line_width(if white { 1.25 } else { 1.0 });
                cr.stroke().ok();
            }
            Ink::Accent => {
                let tone = if white { 0.0 } else { 1.0 };
                cr.set_source_rgb(tone, tone, tone);
                cr.fill_preserve().ok();
                cr.set_line_width(if white { 0.75 } else { 1.0 });
                cr.stroke().ok();
            }
        }
    }

    cr.restore().ok();
}

fn append_path(cr: &gtk4::cairo::Context, data: &str) {
    cr.new_path();
    let mut current = (0.0, 0.0);
    let mut start = (0.0, 0.0);
    let mut last_control: Option<(f64, f64)> = None;

    for segment in PathParser::from(data) {
        let Ok(segment) = segment else { continue };
        match segment {
            PathSegment::MoveTo { abs, x, y } => {
                let point = resolve(abs, current, x, y);
                cr.move_to(point.0, point.1);
                current = point;
                start = point;
                last_control = None;
            }
            PathSegment::LineTo { abs, x, y } => {
                let point = resolve(abs, current, x, y);
                cr.line_to(point.0, point.1);
                current = point;
                last_control = None;
            }
            PathSegment::HorizontalLineTo { abs, x } => {
                let point = if abs {
                    (x, current.1)
                } else {
                    (current.0 + x, current.1)
                };
                cr.line_to(point.0, point.1);
                current = point;
                last_control = None;
            }
            PathSegment::VerticalLineTo { abs, y } => {
                let point = if abs {
                    (current.0, y)
                } else {
                    (current.0, current.1 + y)
                };
                cr.line_to(point.0, point.1);
                current = point;
                last_control = None;
            }
            PathSegment::CurveTo {
                abs,
                x1,
                y1,
                x2,
                y2,
                x,
                y,
            } => {
                let c1 = resolve(abs, current, x1, y1);
                let c2 = resolve(abs, current, x2, y2);
                let end = resolve(abs, current, x, y);
                cr.curve_to(c1.0, c1.1, c2.0, c2.1, end.0, end.1);
                current = end;
                last_control = Some(c2);
            }
            PathSegment::SmoothCurveTo { abs, x2, y2, x, y } => {
                let c1 = match last_control {
                    Some(control) => (2.0 * current.0 - control.0, 2.0 * current.1 - control.1),
                    None => current,
                };
                let c2 = resolve(abs, current, x2, y2);
                let end = resolve(abs, current, x, y);
                cr.curve_to(c1.0, c1.1, c2.0, c2.1, end.0, end.1);
                current = end;
                last_control = Some(c2);
            }
            PathSegment::Quadratic { abs, x1, y1, x, y } => {
                let control = resolve(abs, current, x1, y1);
                let end = resolve(abs, current, x, y);
                cr.curve_to(
                    current.0 + 2.0 / 3.0 * (control.0 - current.0),
                    current.1 + 2.0 / 3.0 * (control.1 - current.1),
                    end.0 + 2.0 / 3.0 * (control.0 - end.0),
                    end.1 + 2.0 / 3.0 * (control.1 - end.1),
                    end.0,
                    end.1,
                );
                current = end;
                last_control = Some(control);
            }
            PathSegment::SmoothQuadratic { abs, x, y } => {
                let control = match last_control {
                    Some(control) => (2.0 * current.0 - control.0, 2.0 * current.1 - control.1),
                    None => current,
                };
                let end = resolve(abs, current, x, y);
                cr.curve_to(
                    current.0 + 2.0 / 3.0 * (control.0 - current.0),
                    current.1 + 2.0 / 3.0 * (control.1 - current.1),
                    end.0 + 2.0 / 3.0 * (control.0 - end.0),
                    end.1 + 2.0 / 3.0 * (control.1 - end.1),
                    end.0,
                    end.1,
                );
                current = end;
                last_control = Some(control);
            }
            PathSegment::EllipticalArc {
                abs,
                rx,
                ry,
                x_axis_rotation,
                large_arc,
                sweep,
                x,
                y,
            } => {
                let end = resolve(abs, current, x, y);
                append_arc(cr, current, end, rx, ry, x_axis_rotation, large_arc, sweep);
                current = end;
                last_control = None;
            }
            PathSegment::ClosePath { .. } => {
                cr.close_path();
                current = start;
                last_control = None;
            }
        }
    }
}

fn resolve(abs: bool, current: (f64, f64), x: f64, y: f64) -> (f64, f64) {
    if abs {
        (x, y)
    } else {
        (current.0 + x, current.1 + y)
    }
}

/// Approximates an SVG elliptical arc with cubic Béziers.
#[allow(clippy::too_many_arguments)]
fn append_arc(
    cr: &gtk4::cairo::Context,
    from: (f64, f64),
    to: (f64, f64),
    rx: f64,
    ry: f64,
    rotation_deg: f64,
    large_arc: bool,
    sweep: bool,
) {
    let (mut rx, mut ry) = (rx.abs(), ry.abs());
    if rx == 0.0 || ry == 0.0 || from == to {
        cr.line_to(to.0, to.1);
        return;
    }

    let phi = rotation_deg.to_radians();
    let (sin_phi, cos_phi) = phi.sin_cos();

    let dx2 = (from.0 - to.0) / 2.0;
    let dy2 = (from.1 - to.1) / 2.0;
    let x1p = cos_phi * dx2 + sin_phi * dy2;
    let y1p = -sin_phi * dx2 + cos_phi * dy2;

    let lambda = (x1p * x1p) / (rx * rx) + (y1p * y1p) / (ry * ry);
    if lambda > 1.0 {
        let scale = lambda.sqrt();
        rx *= scale;
        ry *= scale;
    }

    let sign = if large_arc == sweep { -1.0 } else { 1.0 };
    let numerator = rx * rx * ry * ry - rx * rx * y1p * y1p - ry * ry * x1p * x1p;
    let denominator = rx * rx * y1p * y1p + ry * ry * x1p * x1p;
    let coefficient = sign * (numerator / denominator).max(0.0).sqrt();
    let cxp = coefficient * rx * y1p / ry;
    let cyp = -coefficient * ry * x1p / rx;

    let cx = cos_phi * cxp - sin_phi * cyp + (from.0 + to.0) / 2.0;
    let cy = sin_phi * cxp + cos_phi * cyp + (from.1 + to.1) / 2.0;

    let angle = |ux: f64, uy: f64, vx: f64, vy: f64| {
        let dot = ux * vx + uy * vy;
        let len = (ux * ux + uy * uy).sqrt() * (vx * vx + vy * vy).sqrt();
        let mut value = (dot / len).clamp(-1.0, 1.0).acos();
        if ux * vy - uy * vx < 0.0 {
            value = -value;
        }
        value
    };

    let theta1 = angle(1.0, 0.0, (x1p - cxp) / rx, (y1p - cyp) / ry);
    let mut delta = angle(
        (x1p - cxp) / rx,
        (y1p - cyp) / ry,
        (-x1p - cxp) / rx,
        (-y1p - cyp) / ry,
    );
    if !sweep && delta > 0.0 {
        delta -= std::f64::consts::TAU;
    } else if sweep && delta < 0.0 {
        delta += std::f64::consts::TAU;
    }

    let segments = (delta.abs() / (std::f64::consts::FRAC_PI_2))
        .ceil()
        .max(1.0) as usize;
    let step = delta / segments as f64;
    let mut theta = theta1;

    for _ in 0..segments {
        let next = theta + step;
        let alpha = 4.0 / 3.0 * (step / 4.0).tan();

        let point = |t: f64| {
            let (sin_t, cos_t) = t.sin_cos();
            (
                cx + rx * cos_t * cos_phi - ry * sin_t * sin_phi,
                cy + rx * cos_t * sin_phi + ry * sin_t * cos_phi,
            )
        };
        let derivative = |t: f64| {
            let (sin_t, cos_t) = t.sin_cos();
            (
                -rx * sin_t * cos_phi - ry * cos_t * sin_phi,
                -rx * sin_t * sin_phi + ry * cos_t * cos_phi,
            )
        };

        let p1 = point(theta);
        let p2 = point(next);
        let d1 = derivative(theta);
        let d2 = derivative(next);

        cr.curve_to(
            p1.0 + alpha * d1.0,
            p1.1 + alpha * d1.1,
            p2.0 - alpha * d2.0,
            p2.1 - alpha * d2.1,
            p2.0,
            p2.1,
        );
        theta = next;
    }
}
