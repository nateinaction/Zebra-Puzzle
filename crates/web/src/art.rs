//! Tile art: emoji, or a shape in a color with a non-color visual pattern.

use leptos::either::Either;
use leptos::prelude::*;
use zebra_core::grid::Tile;
use zebra_core::tiles::{Art, Color, Family, Shape};

/// Pattern id for checkerboard fills (`Color::Red`).
const PAT_CHECK: &str = "shape-pat-check";
/// Pattern id for diagonal-stripe fills (`Color::Green`).
const PAT_DIAG: &str = "shape-pat-diag";
/// Pattern id for left/right half-split fills (`Color::Orange`).
const PAT_HALF: &str = "shape-pat-half";
/// Pattern id for horizontal-stripe fills (`Color::Purple`).
const PAT_HORIZ: &str = "shape-pat-horiz";

/// Shared SVG `<defs>` patterns for colored shapes.
///
/// Mounted once in the application shell so repeated tile SVGs reference the
/// patterns without duplicating DOM `id` attributes.
#[component]
#[allow(
    clippy::must_use_candidate,
    reason = "the component macro generates this signature"
)]
pub fn ShapePatterns() -> impl IntoView {
    view! {
        <svg class="shape-defs" aria-hidden="true" focusable="false">
            <defs>
                <pattern id=PAT_CHECK width="8" height="8" patternUnits="userSpaceOnUse">
                    <rect class="pat-cut" x="4" y="0" width="4" height="4" />
                    <rect class="pat-cut" x="0" y="4" width="4" height="4" />
                </pattern>
                <pattern id=PAT_DIAG width="6.5" height="6.5" patternUnits="userSpaceOnUse" patternTransform="rotate(45)">
                    <rect class="pat-cut" x="3.5" y="0" width="3" height="6.5" />
                </pattern>
                <pattern id=PAT_HALF width="24" height="24" patternUnits="userSpaceOnUse">
                    <rect class="pat-cut" x="12" y="0" width="12" height="24" />
                    <line class="pat-seam" x1="12" y1="0" x2="12" y2="24" />
                </pattern>
                <pattern id=PAT_HORIZ width="6.5" height="6.5" patternUnits="userSpaceOnUse">
                    <rect class="pat-cut" x="0" y="3.5" width="6.5" height="3" />
                </pattern>
            </defs>
        </svg>
    }
}

/// Draws a tile's art. Decorative: the tile's name carries the meaning.
///
/// Type-erased to [`AnyView`] so Leptos does not monomorphize the shape view
/// tree across every board, clue, and picker call site.
#[must_use]
pub fn art_view(art: &Art) -> AnyView {
    match art {
        Art::Emoji(glyph) => {
            Either::Left(view! { <span class="emoji" aria-hidden="true">{glyph.clone()}</span> })
        }
        Art::Shape(shape, color) => Either::Right(shape_view(*shape, *color)),
    }
    .into_any()
}

/// Draws the art for `tile` from `families`, or nothing if out of bounds.
#[must_use]
pub fn tile_art(families: StoredValue<Vec<Family>>, tile: Tile) -> Option<AnyView> {
    families.with_value(|f| {
        f.get(usize::from(tile.category))
            .and_then(|fam| fam.tiles.get(usize::from(tile.index)))
            .map(|d| art_view(&d.art))
    })
}

/// Unified SVG `<path d="...">` geometry for every shape in the `0..24` viewBox.
const fn shape_path(shape: Shape) -> &'static str {
    match shape {
        Shape::Circle => "M12,3 A9,9 0 1 0 12,21 A9,9 0 1 0 12,3 Z",
        Shape::Square => "M3,3 H21 V21 H3 Z",
        Shape::Triangle => "M12,3 L21,20 L3,20 Z",
        Shape::Diamond => "M12,2 L22,12 L12,22 L2,12 Z",
        Shape::Pentagon => "M12,2 L22,9.5 L18.5,21 L5.5,21 L2,9.5 Z",
        Shape::Hexagon => "M7,3 L17,3 L22,12 L17,21 L7,21 L2,12 Z",
        Shape::Star => {
            "M12,2 L14.9,8.6 L22,9.3 L16.6,14 L18.2,21 L12,17.3 L5.8,21 L7.4,14 L2,9.3 L9.1,8.6 Z"
        }
        Shape::Cross => "M9,2 H15 V9 H22 V15 H15 V22 H9 V15 H2 V9 H9 Z",
        Shape::Semicircle => "M1.5,17.5 A10.5,10.5 0 0 1 22.5,17.5 Z",
    }
}

/// Inner-cutout `<path d="...">` for the hollow treatment (`Color::Yellow`),
/// directly in `0..24` viewBox coordinates so every shape keeps crisp, visible
/// fill walls (`>= 1.2u` inside strokes) even in 28 px candidate cells.
const fn hole_path(shape: Shape) -> &'static str {
    match shape {
        Shape::Circle => "M12,7.5 A4.5,4.5 0 1 0 12,16.5 A4.5,4.5 0 1 0 12,7.5 Z",
        Shape::Square => "M7.5,7.5 H16.5 V16.5 H7.5 Z",
        Shape::Triangle => "M12,9.5 L16,17 L8,17 Z",
        Shape::Diamond => "M12,7 L17,12 L12,17 L7,12 Z",
        Shape::Pentagon => "M12,7.2 L17,11 L15.2,16.7 L8.8,16.7 L7,11 Z",
        Shape::Hexagon => "M9.5,7.5 L14.5,7.5 L17,12 L14.5,16.5 L9.5,16.5 L7,12 Z",
        Shape::Star => "M12,10.3 A2.2,2.2 0 1 0 12,14.7 A2.2,2.2 0 1 0 12,10.3 Z",
        Shape::Cross => "M12,10 A2,2 0 1 0 12,14 A2,2 0 1 0 12,10 Z",
        Shape::Semicircle => "M6.5,15 A5.5,5.5 0 0 1 17.5,15 Z",
    }
}

/// Each `Color` carries a distinct graphic treatment alongside its fill hue so
/// multiple shape categories stay distinguishable without color (ADR 0001).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Treatment {
    Solid,
    Hollow,
    Pattern(&'static str),
}

const fn color_treatment(color: Color) -> Treatment {
    match color {
        Color::Blue => Treatment::Solid,
        Color::Yellow => Treatment::Hollow,
        Color::Red => Treatment::Pattern("url(#shape-pat-check)"),
        Color::Green => Treatment::Pattern("url(#shape-pat-diag)"),
        Color::Orange => Treatment::Pattern("url(#shape-pat-half)"),
        Color::Purple => Treatment::Pattern("url(#shape-pat-horiz)"),
    }
}

fn shape_view(shape: Shape, color: Color) -> impl IntoView {
    let class = shape_class(color);
    let d = shape_path(shape);
    let (base_class, overlay) = match color_treatment(color) {
        Treatment::Solid => (None, None),
        Treatment::Hollow => (None, Some(("shape-hole", hole_path(shape), None))),
        Treatment::Pattern(pat_url) => (Some("shape-base"), Some(("shape-pat", d, Some(pat_url)))),
    };
    view! {
        <svg class=class viewBox="0 0 24 24" aria-hidden="true">
            <path class=base_class d=d />
            {overlay.map(|(ov_class, ov_d, ov_fill)| {
                view! { <path class=ov_class d=ov_d fill=ov_fill /> }
            })}
        </svg>
    }
}

const fn shape_class(color: Color) -> &'static str {
    match color {
        Color::Red => "shape red",
        Color::Blue => "shape blue",
        Color::Green => "shape green",
        Color::Orange => "shape orange",
        Color::Purple => "shape purple",
        Color::Yellow => "shape yellow",
    }
}

#[cfg(test)]
mod tests {
    use super::{
        color_treatment, hole_path, shape_class, shape_path, Treatment, PAT_CHECK, PAT_DIAG,
        PAT_HALF, PAT_HORIZ,
    };
    use zebra_core::tiles::{Color, Shape};

    const ALL_SHAPES: [Shape; 9] = [
        Shape::Circle,
        Shape::Square,
        Shape::Triangle,
        Shape::Diamond,
        Shape::Pentagon,
        Shape::Hexagon,
        Shape::Star,
        Shape::Cross,
        Shape::Semicircle,
    ];

    #[test]
    fn shape_classes_follow_color_ids() {
        for color in Color::ALL {
            assert_eq!(shape_class(color).strip_prefix("shape "), Some(color.id()));
        }
    }

    #[test]
    fn every_shape_color_has_a_unique_non_color_treatment_and_valid_pattern_ref() {
        let defined_patterns = [PAT_CHECK, PAT_DIAG, PAT_HALF, PAT_HORIZ];
        for (i, &a) in Color::ALL.iter().enumerate() {
            if let Treatment::Pattern(url) = color_treatment(a) {
                let id = url
                    .strip_prefix("url(#")
                    .and_then(|s| s.strip_suffix(')'))
                    .unwrap_or_else(|| panic!("invalid pattern url for {a:?}: {url}"));
                assert!(
                    defined_patterns.contains(&id),
                    "{a:?} references undefined pattern id `{id}`"
                );
            }
            for &b in Color::ALL.iter().skip(i + 1) {
                assert_ne!(
                    color_treatment(a),
                    color_treatment(b),
                    "{a:?} and {b:?} must have distinct non-color treatments"
                );
                assert_ne!(shape_class(a), shape_class(b));
            }
        }
    }

    /// Samples a closed SVG path (`M`, `L`, `H`, `V`, `A` circular arcs, `Z`)
    /// into boundary points for geometric wall-thickness verification.
    #[allow(
        clippy::float_arithmetic,
        reason = "SVG viewBox wall-thickness geometry check; test-only"
    )]
    fn sample_path(d: &str) -> Vec<(f64, f64)> {
        let tokens: Vec<&str> = d.split_whitespace().collect();
        let parse_pair = |tok: &str| -> (f64, f64) {
            let (x, y) = tok.split_once(',').expect("x,y pair");
            (x.parse().expect("x"), y.parse().expect("y"))
        };
        let mut pts = Vec::new();
        let mut cur = (0.0, 0.0);
        let mut start = (0.0, 0.0);
        let mut i = 0;
        while i < tokens.len() {
            let tok = tokens[i];
            if let Some(rest) = tok.strip_prefix('M') {
                cur = parse_pair(rest);
                start = cur;
                pts.push(cur);
                i += 1;
            } else if let Some(rest) = tok.strip_prefix('L') {
                let next = parse_pair(rest);
                push_segment(&mut pts, cur, next);
                cur = next;
                i += 1;
            } else if let Some(rest) = tok.strip_prefix('H') {
                let next = (rest.parse().expect("h"), cur.1);
                push_segment(&mut pts, cur, next);
                cur = next;
                i += 1;
            } else if let Some(rest) = tok.strip_prefix('V') {
                let next = (cur.0, rest.parse().expect("v"));
                push_segment(&mut pts, cur, next);
                cur = next;
                i += 1;
            } else if let Some(rest) = tok.strip_prefix('A') {
                let (rx, ry) = parse_pair(rest);
                assert!((rx - ry).abs() < 1e-6, "expected circular arc: {d}");
                let sweep: u8 = tokens[i + 3].parse().expect("sweep");
                let next = parse_pair(tokens[i + 4]);
                push_circular_arc(&mut pts, cur, next, rx, sweep == 1);
                cur = next;
                i += 5;
            } else if tok == "Z" {
                push_segment(&mut pts, cur, start);
                cur = start;
                i += 1;
            } else {
                panic!("unexpected path token `{tok}` in `{d}`");
            }
        }
        pts
    }

    #[allow(
        clippy::float_arithmetic,
        reason = "SVG viewBox wall-thickness geometry check; test-only"
    )]
    fn push_segment(out: &mut Vec<(f64, f64)>, a: (f64, f64), b: (f64, f64)) {
        const STEPS: u32 = 32;
        for s in 1..=STEPS {
            let t = f64::from(s) / f64::from(STEPS);
            out.push((a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t));
        }
    }

    #[allow(
        clippy::float_arithmetic,
        reason = "SVG viewBox wall-thickness geometry check; test-only"
    )]
    fn push_circular_arc(
        out: &mut Vec<(f64, f64)>,
        a: (f64, f64),
        b: (f64, f64),
        r: f64,
        sweep_cw: bool,
    ) {
        const STEPS: u32 = 48;
        // All circular arcs in our shapes are half-circles (a and b are antipodal).
        let center = ((a.0 + b.0) * 0.5, (a.1 + b.1) * 0.5);
        let a0 = (a.1 - center.1).atan2(a.0 - center.0);
        let delta = if sweep_cw {
            std::f64::consts::PI
        } else {
            -std::f64::consts::PI
        };
        for s in 1..=STEPS {
            let theta = a0 + delta * (f64::from(s) / f64::from(STEPS));
            out.push((center.0 + r * theta.cos(), center.1 + r * theta.sin()));
        }
    }

    #[allow(
        clippy::float_arithmetic,
        reason = "SVG viewBox wall-thickness geometry check; test-only"
    )]
    fn point_in_polygon(pt: (f64, f64), poly: &[(f64, f64)]) -> bool {
        let mut inside = false;
        let mut j = poly.len() - 1;
        for i in 0..poly.len() {
            let (xi, yi) = poly[i];
            let (xj, yj) = poly[j];
            let crosses =
                ((yi > pt.1) != (yj > pt.1)) && (pt.0 < (xj - xi) * (pt.1 - yi) / (yj - yi) + xi);
            if crosses {
                inside = !inside;
            }
            j = i;
        }
        inside
    }

    #[test]
    #[allow(
        clippy::float_arithmetic,
        reason = "SVG viewBox wall-thickness geometry check; test-only"
    )]
    fn every_hollow_cutout_stays_inside_with_crisp_visible_yellow_walls() {
        // Half of outer `.shape` stroke (1.2 / 2 = 0.6) + half of `.shape-hole` stroke (0.8 / 2 = 0.4).
        const STROKE_ALLOWANCE: f64 = 1.0;
        const MIN_VISIBLE_WALL: f64 = 1.2;
        const MIN_HOLE_SPAN: f64 = 3.8;

        for shape in ALL_SHAPES {
            let outer = sample_path(shape_path(shape));
            let hole = sample_path(hole_path(shape));
            assert!(!outer.is_empty() && !hole.is_empty(), "{shape:?}");

            let mut min_dist = f64::INFINITY;
            let (mut min_x, mut max_x) = (f64::INFINITY, f64::NEG_INFINITY);
            let (mut min_y, mut max_y) = (f64::INFINITY, f64::NEG_INFINITY);
            for &hp in &hole {
                assert!(
                    point_in_polygon(hp, &outer),
                    "{shape:?} cutout point {hp:?} falls outside outer silhouette"
                );
                min_x = min_x.min(hp.0);
                max_x = max_x.max(hp.0);
                min_y = min_y.min(hp.1);
                max_y = max_y.max(hp.1);
                for &op in &outer {
                    let dist = (hp.0 - op.0).hypot(hp.1 - op.1);
                    min_dist = min_dist.min(dist);
                }
            }
            let visible_wall = min_dist - STROKE_ALLOWANCE;
            assert!(
                visible_wall >= MIN_VISIBLE_WALL,
                "{shape:?} visible yellow wall is {visible_wall:.2}u (boundary dist {min_dist:.2}u), needs >= {MIN_VISIBLE_WALL:.2}u"
            );
            let span_x = max_x - min_x;
            let span_y = max_y - min_y;
            assert!(
                span_x >= MIN_HOLE_SPAN && span_y >= MIN_HOLE_SPAN,
                "{shape:?} cutout span ({span_x:.2}u x {span_y:.2}u) must be >= {MIN_HOLE_SPAN:.2}u"
            );
        }
    }
}
