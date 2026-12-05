//! Recognize vertices by their measured angles and lengths, and spatial constructions
//! by bidirectional distance to both their silhouette and their interior strokes.
use super::{
    Figure, Fit, Point, Scored, cross, distance, distance_to_segment, interpolate, limits,
    loop_connected, sampled_edges,
    school::{CATALOG, Form, Template},
};
use std::{f64::consts::FRAC_PI_2, sync::LazyLock};

pub(super) fn dot(lo: Point, hi: Point) -> Fit {
    let c = interpolate(lo, hi, 0.5);
    let r = (0.5 * distance(lo, hi)).clamp(1.6, 3.);
    Fit::Candidates(vec![school_figure(
        "point",
        vec![
            [c[0] - r, c[1] - r],
            [c[0] + r, c[1] - r],
            [c[0] + r, c[1] + r],
            [c[0] - r, c[1] + r],
        ],
        0,
    )])
}

fn school_figure(kind: &'static str, pts: Vec<Point>, variant: usize) -> Figure {
    Figure::School { kind, pts, variant }
}

fn polygon_kind(v: &[Point]) -> &'static str {
    let n = v.len();
    let sides: Vec<_> = (0..n).map(|i| distance(v[i], v[(i + 1) % n])).collect();
    let cos: Vec<_> = (0..n)
        .map(|i| {
            let (a, b, c) = (v[(i + n - 1) % n], v[i], v[(i + 1) % n]);
            ((a[0] - b[0]) * (c[0] - b[0]) + (a[1] - b[1]) * (c[1] - b[1]))
                / (sides[(i + n - 1) % n] * sides[i])
        })
        .collect();
    // A slight scalene asymmetry can be the actual subject of a lesson.
    let tolerance = if n == 3 { 0.04 } else { 0.09 };
    let equal =
        |i: usize, j: usize| (sides[i] - sides[j]).abs() < tolerance * sides[i].max(sides[j]);
    let near_right = cos.iter().any(|a| a.abs() < 0.105);
    if n == 3 {
        if equal(0, 1) && equal(1, 2) && equal(0, 2) {
            return "equilateral_triangle";
        }
        let iso = equal(0, 1) || equal(1, 2) || equal(2, 0);
        return match (iso, near_right) {
            (true, true) => "isosceles_right_triangle",
            (false, true) => "right_triangle",
            (true, false) => "isosceles_triangle",
            _ if cos.iter().any(|&a| a < 0.) => "obtuse_triangle",
            _ => "acute_triangle",
        };
    }
    if n == 4 {
        let parallel = |i: usize, j: usize| {
            let (a, b, c, d) = (v[i], v[(i + 1) % n], v[j], v[(j + 1) % n]);
            ((b[0] - a[0]) * (d[1] - c[1]) - (b[1] - a[1]) * (d[0] - c[0])).abs()
                / (sides[i] * sides[j])
                < 0.105
        };
        let (u, w) = (parallel(0, 2), parallel(1, 3));
        if u && w {
            return match (cos.iter().all(|c| c.abs() < 0.14), equal(0, 1)) {
                (true, true) => "square",
                (true, false) => "rect",
                (false, true) => "rhombus",
                _ => "parallelogram",
            };
        }
        if u || w {
            return if near_right {
                "right_trapezoid"
            } else if (u && equal(1, 3)) || (w && equal(0, 2)) {
                "isosceles_trapezoid"
            } else {
                "trapezoid"
            };
        }
        if (equal(0, 1) && equal(2, 3)) || (equal(1, 2) && equal(3, 0)) {
            return "kite";
        }
        return "quadrilateral";
    }
    let lo = sides.iter().copied().fold(f64::INFINITY, f64::min);
    let hi = sides.iter().copied().fold(0., f64::max);
    let expected = -(std::f64::consts::TAU / n as f64).cos();
    if lo > 0.79 * hi && cos.iter().all(|c| (c - expected).abs() < 0.13) {
        match n {
            5 => "regular_pentagon",
            6 => "regular_hexagon",
            7 => "regular_heptagon",
            8 => "regular_octagon",
            9 => "regular_nonagon",
            10 => "regular_decagon",
            _ => "polygon",
        }
    } else {
        match n {
            5 => "pentagon",
            6 => "hexagon",
            _ => "polygon",
        }
    }
}

fn difference(a: Point, b: Point) -> Point {
    [a[0] - b[0], a[1] - b[1]]
}
fn dot_product(a: Point, b: Point) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}
fn offset(p: Point, d: Point, length: f64) -> Point {
    [p[0] + length * d[0], p[1] + length * d[1]]
}
fn unit(d: Point) -> Point {
    let n = d[0].hypot(d[1]).max(1e-9);
    [d[0] / n, d[1] / n]
}
fn normal(d: Point) -> Point {
    [-d[1], d[0]]
}

/// A named figure must satisfy its construction, even when the pen missed the
/// parallel direction or equal lengths. Free quadrilaterals keep their vertices.
fn snap_polygon(key: &str, v: &mut [Point]) {
    let n = v.len();
    if key == "square" || key == "equilateral_triangle" || key.starts_with("regular_") {
        let center = v.iter().fold([0., 0.], |p, &a| offset(p, a, 1. / n as f64));
        let mut basis = [0., 0.];
        for (i, &a) in v.iter().enumerate() {
            let (s, c) = (std::f64::consts::TAU * i as f64 / n as f64).sin_cos();
            basis = offset(basis, rotated(difference(a, center), s, c), 1. / n as f64);
        }
        for (i, a) in v.iter_mut().enumerate() {
            let (s, c) = (std::f64::consts::TAU * i as f64 / n as f64).sin_cos();
            *a = offset(center, rotated(basis, -s, c), 1.);
        }
    } else if n == 3
        && matches!(
            key,
            "right_triangle" | "isosceles_right_triangle" | "isosceles_triangle"
        )
    {
        let apex = (0..3)
            .min_by(|&i, &j| {
                let error = |i: usize| {
                    let u = difference(v[(i + 1) % 3], v[i]);
                    let w = difference(v[(i + 2) % 3], v[i]);
                    if key == "isosceles_triangle" {
                        (distance(u, [0., 0.]) - distance(w, [0., 0.])).abs()
                    } else {
                        dot_product(unit(u), unit(w)).abs()
                    }
                };
                error(i).total_cmp(&error(j))
            })
            .unwrap();
        let (b, c) = (v[(apex + 1) % 3], v[(apex + 2) % 3]);
        let middle = interpolate(b, c, 0.5);
        let axis = unit(difference(v[apex], middle));
        let bisector = normal(unit(difference(c, b)));
        let height = dot_product(difference(v[apex], middle), bisector);
        v[apex] = match key {
            "right_triangle" => offset(middle, axis, 0.5 * distance(b, c)),
            "isosceles_right_triangle" => {
                offset(middle, bisector, height.signum() * 0.5 * distance(b, c))
            }
            _ => offset(middle, bisector, height),
        };
    } else if matches!(key, "parallelogram" | "rect" | "rhombus") {
        let center = interpolate(
            interpolate(v[0], v[2], 0.5),
            interpolate(v[1], v[3], 0.5),
            0.5,
        );
        let u = interpolate(difference(v[1], v[0]), difference(v[2], v[3]), 0.5);
        let mut w = interpolate(difference(v[3], v[0]), difference(v[2], v[1]), 0.5);
        if key == "rect" {
            let axis = normal(unit(u));
            w = offset([0., 0.], axis, dot_product(w, axis));
        }
        if key == "rhombus" {
            w = offset([0., 0.], unit(w), distance([0., 0.], u));
        }
        for (a, [x, y]) in v
            .iter_mut()
            .zip([[-0.5, -0.5], [0.5, -0.5], [0.5, 0.5], [-0.5, 0.5]])
        {
            *a = offset(offset(center, u, x), w, y);
        }
    } else if key.ends_with("trapezoid") {
        let err = |i: usize| {
            let a = unit(difference(v[(i + 1) % 4], v[i]));
            let b = unit(difference(v[(i + 3) % 4], v[(i + 2) % 4]));
            dot_product(normal(a), b).abs()
        };
        let i = usize::from(err(1) < err(0));
        let (a, b, c, d) = (v[i], v[(i + 1) % 4], v[(i + 2) % 4], v[(i + 3) % 4]);
        let axis = unit(difference(b, a));
        let top = interpolate(c, d, 0.5);
        let bottom = interpolate(a, b, 0.5);
        let length = distance(c, d);
        let adjustment = match key {
            "isosceles_trapezoid" => dot_product(difference(bottom, top), axis),
            "right_trapezoid" => {
                let left = dot_product(difference(a, top), axis) + length / 2.;
                let right = dot_product(difference(b, top), axis) - length / 2.;
                if left.abs() < right.abs() {
                    left
                } else {
                    right
                }
            }
            _ => 0.,
        };
        v[(i + 2) % 4] = offset(top, axis, adjustment + length / 2.);
        v[(i + 3) % 4] = offset(top, axis, adjustment - length / 2.);
    } else if key == "kite" {
        let err =
            |i: usize| (distance(v[i], v[(i + 1) % 4]) - distance(v[i], v[(i + 3) % 4])).abs();
        let i = usize::from(err(1) < err(0));
        let axis = unit(difference(v[(i + 2) % 4], v[i]));
        let (a, b) = (v[(i + 1) % 4], v[(i + 3) % 4]);
        let center = offset(
            v[i],
            axis,
            dot_product(difference(interpolate(a, b, 0.5), v[i]), axis),
        );
        let d = 0.5 * dot_product(difference(a, b), normal(axis));
        v[(i + 1) % 4] = offset(center, normal(axis), d);
        v[(i + 3) % 4] = offset(center, normal(axis), -d);
    }
}

fn hull_offset(h: &[Point], i: usize, forward: bool, mut remaining: f64) -> Point {
    let n = h.len();
    let mut j = i;
    for _ in h {
        let k = if forward {
            (j + 1) % n
        } else {
            (j + n - 1) % n
        };
        let d = distance(h[j], h[k]);
        if remaining <= d {
            return interpolate(h[j], h[k], remaining / d);
        }
        remaining -= d;
        j = k;
    }
    h[j]
}

fn corner_strength(a: Point, b: Point, c: Point) -> f64 {
    let u = distance(a, b) * distance(b, c);
    if u < 1e-9 {
        return 0.;
    }
    (((b[0] - a[0]) * (c[0] - b[0]) + (b[1] - a[1]) * (c[1] - b[1])) / u)
        .clamp(-1., 1.)
        .acos()
}

/// Simplify slowly-curving hulls only when actual turns are concentrated at the
/// proposed corners. This distinguishes a hand-drawn circle from a many-sided polygon.
fn convex_corners(h: &[Point], scale: f64, side_bow: f64) -> Option<Vec<Point>> {
    let mut corners: Vec<usize> = (0..h.len()).collect();
    while corners.len() > 3 {
        let n = corners.len();
        let (j, cost) = (0..n)
            .map(|i| {
                let a = h[corners[(i + n - 1) % n]];
                let b = h[corners[i]];
                let c = h[corners[(i + 1) % n]];
                (i, cross(a, b, c).abs() / distance(a, c).max(1e-9))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))?;
        // Let small bows in a freehand side straighten into the adjacent corners.
        if n <= 12 && cost > scale * side_bow {
            break;
        }
        corners.remove(j);
    }
    let n = corners.len();
    if !(3..=12).contains(&n) {
        return None;
    }
    let v: Vec<_> = corners.iter().map(|&i| h[i]).collect();
    for (j, &i) in corners.iter().enumerate() {
        let (a, b, c) = (v[(j + n - 1) % n], v[j], v[(j + 1) % n]);
        let reach = (scale * 0.105).min(0.43 * distance(a, b).min(distance(b, c)));
        let measured = corner_strength(
            hull_offset(h, i, false, reach),
            b,
            hull_offset(h, i, true, reach),
        );
        if measured < 0.49 * corner_strength(a, b, c) || measured < 0.18 {
            return None;
        }
    }
    Some(v)
}

pub(super) fn polygon_corners(h: &[Point], scale: f64) -> Option<Vec<Point>> {
    convex_corners(h, scale, 0.035)
}

pub(super) fn triangle_corners(h: &[Point], scale: f64) -> Option<[Point; 3]> {
    convex_corners(h, scale, 0.062)?.try_into().ok()
}

fn polygon(points: &[Point], h: &[Point], scale: f64) -> Option<Figure> {
    let mut v = polygon_corners(h, scale)?;
    let score = Scored::measure(
        school_figure("", vec![], 0),
        points,
        &sampled_edges(&v, true),
        scale,
    );
    if score.rms > 0.023 || score.worst > 0.061 {
        return None;
    }
    let key = polygon_kind(&v);
    snap_polygon(key, &mut v);
    Some(if key == "rect" {
        Figure::Rectangle(v.try_into().ok()?)
    } else {
        school_figure(key, v, 0)
    })
}

/// A funnel follows two opposite rims and both diagonals of its four-corner
/// hull. Check the full crossed path so an angular scribble or plain X stays ink.
fn funnel(
    points: &[Point],
    hull: &[Point],
    scale: f64,
    ink: Option<(f64, &[(Point, Point)])>,
) -> Option<Fit> {
    if !ink.is_none_or(|(_, ends)| loop_connected(ends, scale * 0.085)) {
        return None;
    }
    let [a, b, c, d] = polygon_corners(hull, scale)?.try_into().ok()?;
    let best = [[a, b, d, c], [b, c, a, d]]
        .into_iter()
        .filter_map(|v| {
            let [first, second, third, fourth] = v;
            let rim1 = distance(first, second);
            let rim2 = distance(third, fourth);
            if rim1.min(rim2) < 0.13 * scale {
                return None;
            }
            let diagonal1 = distance(second, third);
            let diagonal2 = distance(fourth, first);
            // A ray's arrowhead can supply four hull corners but no second long diagonal.
            if diagonal1.min(diagonal2) < 0.30 * scale {
                return None;
            }
            let perimeter = rim1 + rim2 + diagonal1 + diagonal2;
            if ink.is_some_and(|(length, _)| length > 1.22 * perimeter) {
                return None;
            }
            // Ink must span both rims, even when they have the same width.
            // The interior of each rim distinguishes a closed funnel from an X.
            let drawn_rim = |a, b| {
                let tolerance = (0.055 * distance(a, b)).clamp(0.02 * scale, 0.038 * scale);
                [0.25, 0.5, 0.75].into_iter().all(|t| {
                    let p = interpolate(a, b, t);
                    points.iter().any(|&q| distance(p, q) <= tolerance)
                })
            };
            if !drawn_rim(first, second) || !drawn_rim(third, fourth) {
                return None;
            }
            let model = sampled_edges(&v, true);
            let score = Scored::measure(
                school_figure("funnel", v.to_vec(), 0),
                points,
                &model,
                scale,
            );
            // Two supported rims allow more bow in the crossed sides. Only
            // straight, closely matching traces qualify for automatic conversion.
            (score.rms <= 0.066 && score.worst <= 0.14).then_some(score)
        })
        .min_by(|a, b| a.rms.total_cmp(&b.rms))?;
    Some(if best.rms <= 0.034 && best.worst <= 0.08 {
        Fit::Certain(best.figure)
    } else {
        Fit::Candidates(vec![best.figure])
    })
}

const GRID: usize = 36;
type Grid = [u8; GRID * GRID];
struct Mask {
    distance: Grid,
    cells: Vec<usize>,
}
fn index([x, y]: Point) -> usize {
    let coord = |v: f64| (v.clamp(0., 1.) * (GRID - 1) as f64).round() as usize;
    coord(y) * GRID + coord(x)
}

impl Mask {
    /// An eight-neighbor distance field keeps unordered raster and ink comparisons bounded.
    fn new(points: impl Iterator<Item = Point>) -> Self {
        let mut d = [240u8; GRID * GRID];
        let mut cells = Vec::new();
        for p in points {
            let k = index(p);
            if d[k] != 0 {
                d[k] = 0;
                cells.push(k)
            }
        }
        for k in 0..d.len() {
            let x = k % GRID;
            if x > 0 {
                d[k] = d[k].min(d[k - 1] + 3)
            }
            if k >= GRID {
                d[k] = d[k].min(d[k - GRID] + 3);
                if x > 0 {
                    d[k] = d[k].min(d[k - GRID - 1] + 4)
                }
                if x + 1 < GRID {
                    d[k] = d[k].min(d[k - GRID + 1] + 4)
                }
            }
        }
        for k in (0..d.len()).rev() {
            let x = k % GRID;
            if x + 1 < GRID {
                d[k] = d[k].min(d[k + 1] + 3)
            }
            if k + GRID < d.len() {
                d[k] = d[k].min(d[k + GRID] + 3);
                if x > 0 {
                    d[k] = d[k].min(d[k + GRID - 1] + 4)
                }
                if x + 1 < GRID {
                    d[k] = d[k].min(d[k + GRID + 1] + 4)
                }
            }
        }
        Self { distance: d, cells }
    }

    fn error(&self, other: &Self) -> (f64, u8) {
        let mut sum = 0u32;
        let mut peak = 0;
        for &k in &self.cells {
            let d = other.distance[k];
            sum += u32::from(d).pow(2);
            peak = peak.max(d);
        }
        (
            (sum as f64 / self.cells.len().max(1) as f64).sqrt() / (3 * (GRID - 1)) as f64,
            peak,
        )
    }
}

struct Reference {
    t: &'static Template,
    variant: usize,
    mask: Mask,
}
static REFERENCES: LazyLock<Vec<Reference>> = LazyLock::new(|| {
    let mut refs = Vec::new();
    for t in CATALOG
        .iter()
        .filter(|t| t.form == Form::Frame && t.key != "point")
    {
        for (variant, paths) in t.variants.iter().enumerate() {
            let mask = Mask::new(paths.iter().flat_map(|p| p.windows(2)).flat_map(|s| {
                let count = (distance(s[0], s[1]) * GRID as f64 * 2.).ceil().max(1.) as usize;
                (0..=count).map(move |i| interpolate(s[0], s[1], i as f64 / count as f64))
            }));
            refs.push(Reference { t, variant, mask });
        }
    }
    refs
});

struct Match {
    key: &'static str,
    variant: usize,
    score: f64,
    frame: [Point; 4],
}
fn rotated(p: Point, s: f64, c: f64) -> Point {
    [p[0] * c + p[1] * s, p[1] * c - p[0] * s]
}

fn template_matches(points: &[Point], hull: &[Point], scale: f64) -> Vec<Match> {
    // Snap to axis-aligned classroom projections and to strong drawn edges. Keeping
    // the inverse frame preserves the teacher's orientation, including a mirrored view.
    let mut directions = vec![0.];
    let mut edges: Vec<_> = hull
        .iter()
        .enumerate()
        .map(|(i, &a)| {
            let b = hull[(i + 1) % hull.len()];
            (
                distance(a, b),
                (b[1] - a[1]).atan2(b[0] - a[0]).rem_euclid(FRAC_PI_2),
            )
        })
        .collect();
    edges.sort_unstable_by(|a, b| b.0.total_cmp(&a.0));
    for (length, angle) in edges {
        if directions.len() >= 4 || length < 0.09 * scale {
            break;
        }
        if directions.iter().all(|a: &f64| {
            let d = (angle - *a).abs();
            d.min(FRAC_PI_2 - d) > 0.075
        }) {
            directions.push(angle);
        }
    }
    // A sphere has no dominant outer edge. Its equator, and the curved base of a
    // cone or hemisphere, still provide a principal direction in the drawing.
    for interior_only in [false, true] {
        let subset: Vec<_> = points
            .iter()
            .copied()
            .filter(|&p| {
                !interior_only
                    || hull.iter().enumerate().all(|(i, &a)| {
                        let b = hull[(i + 1) % hull.len()];
                        cross(a, b, p) > 0.055 * scale * distance(a, b)
                    })
            })
            .collect();
        if subset.len() < 6 {
            continue;
        }
        let center = subset
            .iter()
            .fold([0., 0.], |a, &p| offset(a, p, 1. / subset.len() as f64));
        let (mut xx, mut xy, mut yy) = (0., 0., 0.);
        for p in subset {
            let [x, y] = difference(p, center);
            xx += x * x;
            xy += x * y;
            yy += y * y;
        }
        if (xx - yy).hypot(2. * xy) < 0.1 * (xx + yy) {
            continue;
        }
        let angle = (0.5 * (2. * xy).atan2(xx - yy)).rem_euclid(FRAC_PI_2);
        if directions.iter().all(|a| {
            let d = (angle - *a).abs();
            d.min(FRAC_PI_2 - d) > 0.043
        }) {
            directions.push(angle);
        }
    }
    let mut hits: Vec<Match> = Vec::new();
    for base in directions {
        for turn in 0..4 {
            let (s, c) = (base + turn as f64 * FRAC_PI_2).sin_cos();
            let local: Vec<_> = points.iter().map(|&p| rotated(p, s, c)).collect();
            let (lo, hi) = limits(&local);
            let w = hi[0] - lo[0];
            let h = hi[1] - lo[1];
            if w < 1. || h < 1. {
                continue;
            }
            for mirror in [false, true] {
                let (left, right) = if mirror {
                    (hi[0], lo[0])
                } else {
                    (lo[0], hi[0])
                };
                let mask = Mask::new(
                    local
                        .iter()
                        .map(|p| [(p[0] - left) / (right - left), (p[1] - lo[1]) / h]),
                );
                let frame = [[left, lo[1]], [right, lo[1]], [right, hi[1]], [left, hi[1]]]
                    .map(|p| rotated(p, -s, c));
                for r in REFERENCES.iter() {
                    let key = r.t.key;
                    let diff = (w / h / r.t.ratios[r.variant]).ln().abs();
                    let rigid = matches!(
                        key,
                        "cube"
                            | "cuboid"
                            | "sphere"
                            | "hemisphere"
                            | "annulus"
                            | "semicircle"
                            | "acute_angle"
                            | "obtuse_angle"
                            | "reflex_angle"
                            | "straight_angle"
                            | "full_angle"
                            | "ray"
                            | "straight_line"
                    );
                    if diff > if rigid { 0.36 } else { 0.93 } {
                        continue;
                    }
                    let (f, fp) = mask.error(&r.mask);
                    if f > 0.062 || fp > 19 {
                        continue;
                    }
                    let (b, bp) = r.mask.error(&mask);
                    if b > 0.062 || bp > 17 {
                        continue;
                    }
                    let score =
                        f.max(b) * 0.7 + (f + b) * 0.15 + diff * if rigid { 0.07 } else { 0.011 };
                    if score > 0.055 {
                        continue;
                    }
                    let hit = Match {
                        key,
                        variant: r.variant,
                        score,
                        frame,
                    };
                    if let Some(prev) = hits.iter_mut().find(|m| m.key == key) {
                        if score < prev.score {
                            *prev = hit
                        }
                    } else {
                        hits.push(hit)
                    }
                }
            }
        }
    }
    hits.sort_by(|a, b| a.score.total_cmp(&b.score));
    hits
}

/// Two straight legs define an angle without a textbook angle mark. Map the unmarked
/// template through its three landmarks so that unequal arms keep their actual lengths.
fn two_leg_angle(points: &[Point], hull: &[Point], scale: f64) -> Option<Figure> {
    let mut v = hull.to_vec();
    while v.len() > 3 {
        let n = v.len();
        let (i, _cost) = (0..n)
            .map(|i| {
                let a = v[(i + n - 1) % n];
                let c = v[(i + 1) % n];
                (i, cross(a, v[i], c).abs() / distance(a, c).max(1e-9))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))?;
        v.remove(i);
    }
    for i in 0..3 {
        let (a, b, mut c) = (v[(i + 2) % 3], v[i], v[(i + 1) % 3]);
        let cosine = dot_product(unit(difference(a, b)), unit(difference(c, b)));
        let angle = cosine.clamp(-1., 1.).acos().to_degrees();
        if !(14. ..=167.).contains(&angle) || distance(a, b).min(distance(b, c)) < 0.16 * scale {
            continue;
        }
        let score = Scored::measure(
            Figure::Line([a, b]),
            points,
            &sampled_edges(&[a, b, c], false),
            scale,
        );
        if score.rms > 0.018 || score.worst > 0.042 {
            continue;
        }
        let key = if cosine.abs() < 0.085 {
            "right_angle"
        } else if cosine > 0. {
            "acute_angle"
        } else {
            "obtuse_angle"
        };
        if key == "right_angle" {
            let direction = normal(unit(difference(a, b)));
            let proj = dot_product(difference(c, b), direction);
            c = offset(b, direction, proj);
        }
        let t = super::school::get(key)?;
        let [q, o, r] = t.variants[1][0].as_slice() else {
            return None;
        };
        let u = difference(*q, *o);
        let w = difference(*r, *o);
        let det = u[0] * w[1] - u[1] * w[0];
        let frame = [[0., 0.], [1., 0.], [1., 1.], [0., 1.]].map(|p| {
            let [x, y] = difference(p, *o);
            let i = (x * w[1] - y * w[0]) / det;
            let j = (u[0] * y - u[1] * x) / det;
            offset(offset(b, difference(a, b), i), difference(c, b), j)
        });
        return Some(school_figure(key, frame.to_vec(), 1));
    }
    None
}

pub(super) fn simplify_chain(points: &[Point], tolerance: f64, out: &mut Vec<Point>) {
    let a = points[0];
    let b = points[points.len() - 1];
    let mut far = 0;
    let mut error = tolerance;
    for (i, &p) in points.iter().enumerate().skip(1).take(points.len() - 2) {
        let miss = distance_to_segment(p, a, b);
        if miss > error {
            far = i;
            error = miss
        }
    }
    if far == 0 {
        out.push(a)
    } else {
        simplify_chain(&points[..=far], tolerance, out);
        simplify_chain(&points[far..], tolerance, out)
    }
}

/// Recover a simple concave outline from unordered samples when it has a continuous
/// radial ordering. Gaps, crossings and rounded contours fail the independent edge fit.
fn concave_polygon(points: &[Point], scale: f64) -> Option<Figure> {
    let center = points
        .iter()
        .fold([0., 0.], |a, &p| offset(a, p, 1. / points.len() as f64));
    // A re-entrant vertex can lie close to the mean. Try viewpoints on either
    // side of it and accept only a reconstructed contour that fits all samples.
    [[0., 0.], [-0.20, 0.], [0.20, 0.], [0., -0.20], [0., 0.20]]
        .into_iter()
        .find_map(|d| concave_from(points, scale, offset(center, d, scale)))
}

fn concave_from(points: &[Point], scale: f64, center: Point) -> Option<Figure> {
    let mut ring = points.to_vec();
    ring.sort_by(|a, b| {
        (a[1] - center[1])
            .atan2(a[0] - center[0])
            .total_cmp(&(b[1] - center[1]).atan2(b[0] - center[0]))
    });
    fit_concave_ring(points, scale, ring)
}

pub(super) fn intersecting_sides(a: Point, b: Point, c: Point, d: Point) -> bool {
    (0..2).all(|i| a[i].min(b[i]) <= c[i].max(d[i]) && c[i].min(d[i]) <= a[i].max(b[i]))
        && cross(a, b, c) * cross(a, b, d) <= 0.
        && cross(c, d, a) * cross(c, d, b) <= 0.
}

/// Verify the proposed boundary against all the ink, in either drawing direction.
/// Non-neighboring edges of an editable simple polygon may not cross or touch.
fn fit_concave_ring(points: &[Point], scale: f64, mut ring: Vec<Point>) -> Option<Figure> {
    ring.dedup();
    if ring.last() == ring.first() {
        ring.pop();
    }
    if ring.len() < 7 {
        return None;
    }
    ring.push(ring[0]);
    if ring.windows(2).any(|s| distance(s[0], s[1]) > scale * 0.12) {
        return None;
    }
    let first = ring[0];
    let split = (1..ring.len() - 1)
        .max_by(|&a, &b| distance(first, ring[a]).total_cmp(&distance(first, ring[b])))?;
    let mut v = Vec::new();
    simplify_chain(&ring[..=split], scale * 0.021, &mut v);
    simplify_chain(&ring[split..], scale * 0.021, &mut v);
    // The path start, the split and small bends along a side can all leave an
    // extra nearly straight vertex. The final distance check measures the full trace.
    while v.len() > 3 {
        let n = v.len();
        let (i, deviation) = (0..n)
            .map(|i| {
                (
                    i,
                    distance_to_segment(v[i], v[(i + n - 1) % n], v[(i + 1) % n]),
                )
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))?;
        if deviation > 0.025 * scale {
            break;
        }
        v.remove(i);
    }
    let n = v.len();
    if !(4..=12).contains(&n) {
        return None;
    }
    let mut left_turn = false;
    let mut right_turn = false;
    for i in 0..n {
        let (a, b, c) = (v[i], v[(i + 1) % n], v[(i + 2) % n]);
        if distance(a, b) < scale * 0.09 {
            return None;
        }
        let turn = cross(a, b, c);
        left_turn |= turn > scale * scale * 0.033;
        right_turn |= turn < -scale * scale * 0.033;
        for j in i + 2..n {
            if (j + 1) % n != i && intersecting_sides(a, b, v[j], v[(j + 1) % n]) {
                return None;
            }
        }
    }
    if !(left_turn && right_turn) {
        return None;
    }
    let score = Scored::measure(
        school_figure("polygon", v.clone(), 0),
        points,
        &sampled_edges(&v, true),
        scale,
    );
    (score.rms < 0.020 && score.worst < 0.046).then_some(score.figure)
}

/// On an open circular arc the largest empty angular interval gives its endpoints.
fn circular_arc(points: &[Point]) -> Option<Figure> {
    if points.len() < 8 {
        return None;
    }
    let n = points.len() as f64;
    let origin = points
        .iter()
        .fold([0., 0.], |a, p| [a[0] + p[0] / n, a[1] + p[1] / n]);
    let (mut xx, mut xy, mut yy, mut xrr, mut yrr) = (0., 0., 0., 0., 0.);
    for p in points {
        let x = p[0] - origin[0];
        let y = p[1] - origin[1];
        let rr = x * x + y * y;
        xx += x * x;
        xy += x * y;
        yy += y * y;
        xrr += x * rr;
        yrr += y * rr;
    }
    let det = xx * yy - xy * xy;
    if det < 1e-7 {
        return None;
    }
    let center = [
        origin[0] + (yy * xrr - xy * yrr) / (2. * det),
        origin[1] + (xx * yrr - xy * xrr) / (2. * det),
    ];
    let r = points.iter().map(|&p| distance(p, center)).sum::<f64>() / n;
    let mut error = 0.;
    for &p in points {
        let v = (distance(p, center) / r - 1.).abs();
        if v > 0.071 {
            return None;
        }
        error += v * v;
    }
    if (error / n).sqrt() > 0.026 {
        return None;
    }
    let mut angles: Vec<_> = points
        .iter()
        .map(|p| (p[1] - center[1]).atan2(p[0] - center[0]))
        .collect();
    angles.sort_by(f64::total_cmp);
    let tau = std::f64::consts::TAU;
    let mut gaps: Vec<_> = (0..angles.len())
        .map(|i| {
            (
                (if i + 1 == angles.len() {
                    angles[0] + tau
                } else {
                    angles[i + 1]
                }) - angles[i],
                i,
            )
        })
        .collect();
    gaps.sort_unstable_by(|a, b| b.0.total_cmp(&a.0));
    let (gap, end) = gaps[0];
    if !(0.64..=5.45).contains(&gap) || gaps[1].0 > 0.20 {
        return None;
    }
    let degrees = (tau - gap).to_degrees();
    let (variant, &sweep) = super::school::ARC_SWEEPS
        .iter()
        .enumerate()
        .min_by(|a, b| (*a.1 - degrees).abs().total_cmp(&(*b.1 - degrees).abs()))?;
    let (s, c) = (angles[end] + 0.5 * (sweep - degrees).to_radians()).sin_cos();
    let sample: Vec<_> = (0..=96)
        .map(|i| {
            let (v, u) = (-sweep.to_radians() * i as f64 / 96.).sin_cos();
            [r * u, r * v]
        })
        .collect();
    let (lo, hi) = limits(&sample);
    let frame = [lo, [hi[0], lo[1]], hi, [lo[0], hi[1]]].map(|p| {
        [
            center[0] + p[0] * c - p[1] * s,
            center[1] + p[0] * s + p[1] * c,
        ]
    });
    Some(school_figure("arc", frame.to_vec(), variant))
}

pub(super) fn classify(
    points: &[Point],
    h: &[Point],
    scale: f64,
    ink: Option<(f64, &[(Point, Point)])>,
    simple: Fit,
) -> Fit {
    let per: f64 = h
        .iter()
        .enumerate()
        .map(|(i, &p)| distance(p, h[(i + 1) % h.len()]))
        .sum();
    let closed = ink
        .is_none_or(|(length, ends)| length <= per * 1.24 && loop_connected(ends, scale * 0.105));
    if let Some(arc) = circular_arc(points) {
        return Fit::Candidates(vec![arc]);
    }
    if closed {
        if let Some(f) = polygon(points, h, scale) {
            // A coarse irregular hull can also outline a rounded freehand shape.
            let rough = matches!(
                &f,
                Figure::School {
                    kind: "polygon",
                    ..
                }
            ) && matches!(&simple, Fit::Candidates(_));
            if !rough {
                return Fit::Certain(f);
            }
        }
        if matches!(simple, Fit::Certain(Figure::Rectangle(_))) {
            return simple;
        }
        if matches!(&simple, Fit::Certain(Figure::Oval { radii, .. }) if radii[0] == radii[1]) {
            return simple;
        }
    }
    if let Some(fit) = funnel(points, h, scale, ink) {
        return fit;
    }
    // Repeatedly tracing the same outline should not turn it into a 3D object.
    if ink.is_some_and(|(length, ends)| ends.len() == 1 && length > per * 1.75) {
        return simple;
    }
    let mut hits = template_matches(points, h, scale);
    hits.retain(|m| m.key != "sphere" || m.score <= 0.031);
    if let Fit::Certain(oval @ Figure::Oval { .. }) = simple {
        if let Some(m) = hits
            .first()
            .filter(|m| m.key == "hemisphere" && m.score < 0.023)
        {
            return Fit::Candidates(vec![
                school_figure(m.key, m.frame.to_vec(), m.variant),
                oval,
            ]);
        }
        return Fit::Certain(oval);
    }
    if let Some(angle) = two_leg_angle(points, h, scale) {
        return Fit::Candidates(vec![angle]);
    }
    if hits.first().is_none_or(|m| m.score > 0.032)
        && ink
            .is_none_or(|(length, ends)| length < per * 1.65 && loop_connected(ends, scale * 0.085))
    {
        if let Some(p) = concave_polygon(points, scale) {
            return Fit::Certain(p);
        }
        // Deep notches can hide whole edges from every radial viewpoint. Only a
        // single pen trace supplies a continuous order for those edges.
        if hits.is_empty()
            && matches!(simple, Fit::None)
            && ink.is_some_and(|(_, ends)| ends.len() == 1)
            && let Some(p) = fit_concave_ring(points, scale, points.to_vec())
        {
            return Fit::Candidates(vec![p]);
        }
    }
    let Some(best) = hits.first() else {
        return simple;
    };
    // A triangle with a rounded base has the same silhouette as a cone drawn
    // without the back arc. A solid can only displace it with interior evidence.
    let supports_triangle = match &simple {
        Fit::Certain(Figure::Triangle(_)) => true,
        Fit::Candidates(v) => v.iter().any(|f| matches!(f, Figure::Triangle(_))),
        _ => false,
    };
    if supports_triangle && super::school::get(best.key).is_some_and(|t| t.solid) {
        let limit = if matches!(&simple, Fit::Candidates(_)) {
            0.040
        } else {
            0.023
        };
        if best.score > limit {
            return simple;
        }
        let mut choices = match simple {
            Fit::Certain(f) => vec![f],
            Fit::Candidates(v) => v,
            Fit::None => unreachable!(),
        };
        choices.truncate(2);
        choices.push(school_figure(best.key, best.frame.to_vec(), best.variant));
        return Fit::Candidates(choices);
    }
    if matches!(&simple, Fit::Candidates(_)) && best.score > 0.027 {
        return simple;
    }
    let best_score = best.score;
    let uncertain = matches!(
        best.key,
        "arc" | "parabola" | "polyline" | "ray" | "straight_line"
    ) || best_score > 0.033;
    // Similar silhouettes with weak internal evidence require confirmation. Retain
    // the original uncommitted ink until the teacher has chosen an interpretation.
    hits.retain(|m| m.score <= best_score + 0.011);
    let mut result: Vec<_> = hits
        .into_iter()
        .take(3)
        .map(|m| {
            if m.key == "polyline" {
                let [a, b, _, d] = m.frame;
                let line = &super::school::get(m.key).unwrap().variants[m.variant][0];
                let pts = line
                    .iter()
                    .map(|[x, y]| {
                        [
                            a[0] + (b[0] - a[0]) * x + (d[0] - a[0]) * y,
                            a[1] + (b[1] - a[1]) * x + (d[1] - a[1]) * y,
                        ]
                    })
                    .collect();
                school_figure(m.key, pts, 0)
            } else {
                school_figure(m.key, m.frame.to_vec(), m.variant)
            }
        })
        .collect();
    if result.len() == 1 && !uncertain {
        Fit::Certain(result.remove(0))
    } else {
        Fit::Candidates(result)
    }
}
