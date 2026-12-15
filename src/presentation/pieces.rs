//! Vector geometry for the twelve chess pieces, drawn with Cairo.
//!
//! Pieces are defined on a 45x45 grid (classic Cburnett geometry) and scaled
//! to the target square. Paths are parsed with `svgtypes`, so rendering is
//! independent of installed fonts.

use svgtypes::{PathParser, PathSegment};

const PAWN: &str = "M22.5 9c-2.21 0-4 1.79-4 4 0 .89.29 1.71.78 2.38C17.33 16.5 16 18.59 16 21c0 2.03.94 3.84 2.41 5.03-3 1.06-7.41 5.55-7.41 13.47h23c0-7.92-4.41-12.41-7.41-13.47 1.47-1.19 2.41-3 2.41-5.03 0-2.41-1.33-4.5-3.28-5.62.49-.67.78-1.49.78-2.38 0-2.21-1.79-4-4-4z";

const ROOK: &str = "M9 39h27v-3H9v3zm3.5-7l1.5-2.5h17l1.5 2.5h-20zm-.5 4v-4h21v4H12zm-3-7v-4h3v2h4v-2h3v2h4v-2h3v2h4v-2h3v4H9z";

const KNIGHT: &str = "M22 10c10.5 1 16.5 8 16 29H15c0-9 10-6.5 8-21M24 18c.38 2.91-5.55 7.37-8 9-3 2-2.82 4.34-5 4-1.042-.94 1.41-3.04 0-3-1 0 .19 1.23-1 2-1 0-4.003 1-4-4 0-2 6-12 6-12s1.89-1.9 2-3.5c-.73-.994-.5-2-.5-3 1-1 3 2.5 3 2.5h2s.78-1.992 2.5-3c1 0 1 3 1 3";

const BISHOP: &str = "M9 36c3.39-.97 10.11.43 13.5-2 3.39 2.43 10.11 1.03 13.5 2 0 0 1.65.54 3 2-.68.97-1.65.99-3 .5-3.39-.97-10.11.46-13.5-1-3.39 1.46-10.11.03-13.5 1-1.354.49-2.323.47-3-.5 1.354-1.94 3-2 3-2zm6-5c-.5 2.5 1.5 3.5 3 3.5 1.5 0 3-1 3-3.5m-9 0c0 2 3 3.5 6 3.5 3 0 6-1.5 6-3.5 0-2-3-3.5-6-3.5-3 0-6 1.5-6 3.5zM17 25.5c0 3.5 4 6.5 8 6.5s8-3 8-6.5 -4-9.5-8-13.5c-4 4-8 10-8 13.5z";

const QUEEN: &str = "M9 26c8.5-1.5 21-1.5 27 0l2-12-7 11V11l-5.5 13.5-3-15-3 15-5.5-14V25L7 14l2 12zM9 26c0 2 1.5 2 2.5 4 1 1.5 1 1 .5 3.5-1.5 1-1 2.5-1 2.5-1.5 1.5.5 2.5.5 2.5 6.5 1 16.5 1 23 0 0 0 1.5-1 0-2.5 0 0 .5-1.5-1-2.5-.5-2.5-.5-2 .5-3.5 1-2 2.5-2 2.5-4-8.5-1.5-18.5-1.5-27 0z";

const KING: &str = "M22.5 11.63V6M20 8h5M22.5 25s4.5-7.5 3-10.5c0 0-1-2.5-3-2.5s-3 2.5-3 2.5c-1.5 3 3 10.5 3 10.5zM11.5 37c5.5 3.5 15.5 3.5 21 0v-7s9-4.5 6-10.5c-4-6.5-13.5-3.5-16 4V27v-3.5c-3.5-7.5-13-10.5-16-4-3 6 5 10 5 10V37z";

fn paths(letter: char) -> &'static [&'static str] {
    match letter {
        'p' => &[PAWN],
        'r' => &[ROOK],
        'n' => &[KNIGHT],
        'b' => &[BISHOP],
        'q' => &[QUEEN],
        'k' => &[KING],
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

    for path in paths(letter) {
        append_path(cr, path);
        if white {
            cr.set_source_rgb(1.0, 1.0, 1.0);
            cr.fill_preserve().ok();
            cr.set_source_rgb(0.0, 0.0, 0.0);
            cr.set_line_width(1.5);
            cr.stroke().ok();
        } else {
            cr.set_source_rgb(0.0, 0.0, 0.0);
            cr.fill_preserve().ok();
            cr.set_line_width(1.0);
            cr.stroke().ok();
        }
    }

    cr.restore().ok();
}

fn append_path(cr: &gtk4::cairo::Context, data: &str) {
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
