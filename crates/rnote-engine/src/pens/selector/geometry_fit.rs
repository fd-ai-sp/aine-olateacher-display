//! Fit a single framed outline in document coordinates, independent of pen sample rate.
pub type Point = [f64; 2];
#[path = "school_figures.rs"]
pub mod school;
#[path = "school_match.rs"]
mod school_match;

#[derive(Clone, Debug)]
pub enum Figure {
    Line([Point; 2]),
    School {
        kind: &'static str,
        pts: Vec<Point>,
        variant: usize,
    },
    Rectangle([Point; 4]),
    Triangle([Point; 3]),
    Oval {
        center: Point,
        radii: Point,
        angle: f64,
    },
}

fn distance(a: Point, b: Point) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

fn cross(a: Point, b: Point, c: Point) -> f64 {
    (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
}

fn interpolate(a: Point, b: Point, t: f64) -> Point {
    [a[0] + t * (b[0] - a[0]), a[1] + t * (b[1] - a[1])]
}

/// The convex hull supplies corner candidates. The independent outline check below also
/// measures interior ink and gaps, so scribbles inside a convincing hull are retained.
fn hull(points: &[Point]) -> Vec<Point> {
    let mut sorted = points.to_vec();
    sorted.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
    sorted.dedup();
    fn half(points: impl Iterator<Item = Point>) -> Vec<Point> {
        let mut out = Vec::new();
        for p in points {
            while out.len() >= 2 && cross(out[out.len() - 2], out[out.len() - 1], p) <= 0. {
                out.pop();
            }
            out.push(p);
        }
        out.pop();
        out
    }
    let mut out = half(sorted.iter().copied());
    out.extend(half(sorted.iter().rev().copied()));
    out
}

fn sampled_edges(vertices: &[Point], closed: bool) -> Vec<Point> {
    let edges = vertices.len() - usize::from(!closed);
    (0..edges)
        .flat_map(|i| {
            let (a, b) = (vertices[i], vertices[(i + 1) % vertices.len()]);
            (0..=24).map(move |n| interpolate(a, b, n as f64 / 24.))
        })
        .collect()
}

#[derive(Debug, Default)]
pub enum Fit {
    #[default]
    None,
    Certain(Figure),
    Candidates(Vec<Figure>),
}

fn squared_distance(a: Point, b: Point) -> f64 {
    (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)
}

#[derive(Debug)]
struct Scored {
    figure: Figure,
    rms: f64,
    worst: f64,
}

impl Scored {
    /// Check both directions: every mark must belong to the figure, and the
    /// teacher must have drawn its outline, including the side opposite the pen.
    fn measure(figure: Figure, points: &[Point], model: &[Point], scale: f64) -> Self {
        let mut reverse = vec![f64::INFINITY; model.len()];
        let mut sum = 0.;
        let mut worst: f64 = 0.;
        for &p in points {
            let mut nearest = f64::INFINITY;
            for (&q, back) in model.iter().zip(&mut reverse) {
                let d = squared_distance(p, q);
                nearest = nearest.min(d);
                *back = back.min(d);
            }
            sum += nearest;
            worst = worst.max(nearest);
        }
        let reverse_sum: f64 = reverse.iter().sum();
        let rms = (sum / points.len() as f64)
            .max(reverse_sum / model.len() as f64)
            .sqrt()
            / scale;
        let worst = reverse.into_iter().fold(worst, f64::max).sqrt() / scale;
        Self { figure, rms, worst }
    }
}

fn choose(mut scores: Vec<Scored>) -> Fit {
    // Errors are fractions of the outline's size, independent of zoom and pen speed.
    scores.retain(|s| s.rms <= 0.09 && s.worst <= 0.225);
    scores.sort_by(|a, b| a.rms.total_cmp(&b.rms));
    let Some(best) = scores.first() else {
        return Fit::None;
    };
    let precise = best.rms <= 0.034 && best.worst <= 0.10;
    let limit = best.rms + if precise { 0.025 } else { 0.045 };
    scores.retain(|s| s.rms <= limit);
    if precise && scores.len() == 1 {
        return Fit::Certain(scores.remove(0).figure);
    }
    Fit::Candidates(scores.into_iter().map(|s| s.figure).collect())
}

fn limits(points: &[Point]) -> (Point, Point) {
    let mut lo = [f64::INFINITY; 2];
    let mut hi = [f64::NEG_INFINITY; 2];
    for p in points {
        for i in 0..2 {
            lo[i] = lo[i].min(p[i]);
            hi[i] = hi[i].max(p[i]);
        }
    }
    (lo, hi)
}

fn loop_connected(ends: &[(Point, Point)], gap: f64) -> bool {
    let (start, mut end) = ends[0];
    let mut rest = ends[1..].to_vec();
    while !rest.is_empty() {
        let mut closest = (f64::INFINITY, 0, end);
        for (i, &(a, b)) in rest.iter().enumerate() {
            for (near, far) in [(a, b), (b, a)] {
                let d = distance(end, near);
                if d < closest.0 {
                    closest = (d, i, far);
                }
            }
        }
        if closest.0 > gap {
            return false;
        }
        rest.swap_remove(closest.1);
        end = closest.2;
    }
    distance(start, end) <= gap
}

pub fn recognize_ink(strokes: &[Vec<Point>]) -> Fit {
    if let [stroke] = strokes
        && !stroke.is_empty()
        && stroke.iter().flatten().all(|v| v.is_finite())
    {
        let (lo, hi) = limits(stroke);
        if distance(lo, hi) < 1.5 {
            return framed_dot(lo, hi);
        }
    }
    if strokes.is_empty() || strokes.len() > 96 {
        return Fit::None;
    }
    let mut ends = Vec::new();
    let mut length = 0.;
    for stroke in strokes {
        let n: f64 = stroke.windows(2).map(|s| distance(s[0], s[1])).sum();
        if !n.is_finite() || n < 1. {
            return Fit::None;
        }
        length += n;
        ends.push((stroke[0], stroke[stroke.len() - 1]));
    }
    // Allocate samples by distance across all sides, not by pointer event count.
    let count = if strokes.len() > 4 { 384 } else { 224 };
    let mut samples = Vec::with_capacity(count + strokes.len() * 2);
    let step = length / count as f64;
    for stroke in strokes {
        let mut offset = 0.;
        let mut next = 0.;
        for s in stroke.windows(2) {
            let n = distance(s[0], s[1]);
            while n > 0. && next < offset + n {
                samples.push(interpolate(s[0], s[1], (next - offset) / n));
                next += step;
            }
            offset += n;
        }
        samples.push(stroke[stroke.len() - 1]);
    }
    fit(&samples, Some((length, &ends)))
}

pub(crate) fn framed_dot(lo: Point, hi: Point) -> Fit {
    school_match::dot(lo, hi)
}

pub fn fit_outline(points: &[Point]) -> Fit {
    if points.len() >= 2 && points.iter().flatten().all(|v| v.is_finite()) {
        let (lo, hi) = limits(points);
        if (hi[0] - lo[0]).max(hi[1] - lo[1]) <= 5.0 && (hi[0] - lo[0]).min(hi[1] - lo[1]) >= 1. {
            return framed_dot(lo, hi);
        }
    }
    fit(points, None)
}

/// Centroid and principal axes of the filled convex contour. Integrating over the
/// hull keeps slow pen samples, thick pixel edges and a single pointed tip from
/// pulling the center toward one side. Translate first for large page coordinates.
struct OvalFrame {
    center: Point,
    radii: Point,
    angle: f64,
    area: f64,
}

fn oval_frame(hull: &[Point]) -> Option<OvalFrame> {
    let origin = hull[0];
    let mut twice_area = 0.;
    let (mut x, mut y, mut xx, mut yy, mut xy) = (0., 0., 0., 0., 0.);
    for i in 0..hull.len() {
        let a = hull[i];
        let b = hull[(i + 1) % hull.len()];
        let (ax, ay) = (a[0] - origin[0], a[1] - origin[1]);
        let (bx, by) = (b[0] - origin[0], b[1] - origin[1]);
        let weight = ax * by - bx * ay;
        twice_area += weight;
        x += (ax + bx) * weight;
        y += (ay + by) * weight;
        xx += (ax * ax + ax * bx + bx * bx) * weight;
        yy += (ay * ay + ay * by + by * by) * weight;
        xy += (2. * ax * ay + ax * by + bx * ay + 2. * bx * by) * weight;
    }
    if twice_area <= f64::EPSILON {
        return None;
    }
    x /= 3. * twice_area;
    y /= 3. * twice_area;
    xx = xx / (6. * twice_area) - x * x;
    yy = yy / (6. * twice_area) - y * y;
    xy = xy / (12. * twice_area) - x * y;
    let spread = (xx - yy).hypot(2. * xy);
    let radii = [
        (2. * (xx + yy + spread)).sqrt(),
        (2. * (xx + yy - spread).max(0.)).sqrt(),
    ];
    if radii[1] < 1. {
        return None;
    }
    Some(OvalFrame {
        center: [origin[0] + x, origin[1] + y],
        radii,
        angle: 0.5 * (2. * xy).atan2(xx - yy),
        area: twice_area * 0.5,
    })
}

impl OvalFrame {
    fn project(&self, p: Point, sin: f64, cos: f64) -> Point {
        let (x, y) = (p[0] - self.center[0], p[1] - self.center[1]);
        [
            (cos * x + sin * y) / self.radii[0],
            (cos * y - sin * x) / self.radii[1],
        ]
    }

    fn scores(&self, points: &[Point], scale: f64) -> Option<Vec<Scored>> {
        let (sin, cos) = self.angle.sin_cos();
        let mut sectors = [false; 32];
        let (mut radial_sum, mut circle_sum) = (0., 0.);
        for &p in points {
            let [u, v] = self.project(p, sin, cos);
            radial_sum += u.hypot(v);
            circle_sum += distance(p, self.center);
            let turn = v.atan2(u).rem_euclid(std::f64::consts::TAU) / std::f64::consts::TAU;
            sectors[(turn * 32.) as usize % 32] = true;
        }
        // Missing sectors are common in letters and partial arcs. A short pen lift is fine.
        if (0..32).any(|i| (0..4).all(|j| !sectors[(i + j) % 32])) {
            return None;
        }
        let ratio = self.radii[1] / self.radii[0];
        let mut scores = Vec::new();
        let mut measure = |radii: Point, angle: f64| {
            let (sn, cs) = angle.sin_cos();
            let model: Vec<_> = (0..96)
                .map(|i| {
                    let (s, c) = (std::f64::consts::TAU * i as f64 / 96.).sin_cos();
                    [
                        self.center[0] + cs * radii[0] * c - sn * radii[1] * s,
                        self.center[1] + sn * radii[0] * c + cs * radii[1] * s,
                    ]
                })
                .collect();
            scores.push(Scored::measure(
                Figure::Oval {
                    center: self.center,
                    radii,
                    angle,
                },
                points,
                &model,
                scale,
            ));
        };
        if ratio >= 0.84 {
            measure([circle_sum / points.len() as f64; 2], 0.);
        }
        if ratio < 0.94 {
            let correction = radial_sum / points.len() as f64;
            measure(self.radii.map(|r| r * correction), self.angle);
        }
        Some(scores)
    }
}

/// Maximum-area inscribed triangle. On a convex hull the best third vertex
/// advances monotonically as the second vertex moves along the boundary.
fn triangle_score(
    points: &[Point],
    hull: &[Point],
    frame: &OvalFrame,
    scale: f64,
) -> Option<Scored> {
    let mut area = 0.;
    let mut tri = [hull[0]; 3];
    for a in 0..hull.len() - 2 {
        let mut c = a + 2;
        for b in a + 1..hull.len() - 1 {
            c = c.max(b + 1);
            while c + 1 < hull.len()
                && cross(hull[a], hull[b], hull[c + 1]) > cross(hull[a], hull[b], hull[c])
            {
                c += 1;
            }
            let candidate = cross(hull[a], hull[b], hull[c]) * 0.5;
            if candidate > area {
                area = candidate;
                tri = [hull[a], hull[b], hull[c]];
            }
        }
    }
    // An ellipse fills much more area than its three most extreme points. Real
    // rounded triangles retain three dominant corners even when a side bows.
    if area < frame.area * 0.52 {
        return None;
    }
    let center = [
        (tri[0][0] + tri[1][0] + tri[2][0]) / 3.,
        (tri[0][1] + tri[1][1] + tri[2][1]) / 3.,
    ];
    let expansion = (frame.area / area).sqrt().min(1.22);
    let (lo, hi) = limits(hull);
    for p in &mut tri {
        for i in 0..2 {
            p[i] = (center[i] + (p[i] - center[i]) * expansion)
                .clamp(lo[i] - 0.06 * scale, hi[i] + 0.06 * scale);
        }
    }
    Some(Scored::measure(
        Figure::Triangle(tri),
        points,
        &sampled_edges(&tri, true),
        scale,
    ))
}

/// A minimum-area enclosing rectangle preserves the direction of a tilted board drawing.
fn rectangle_score(points: &[Point], hull: &[Point], area: f64, scale: f64) -> Option<Scored> {
    let origin = hull[0];
    let mut smallest = f64::INFINITY;
    let mut rectangle = [origin; 4];
    for (i, &a) in hull.iter().enumerate() {
        let b = hull[(i + 1) % hull.len()];
        let length = distance(a, b);
        let (cos, sin) = ((b[0] - a[0]) / length, (b[1] - a[1]) / length);
        let mut lo = [f64::INFINITY; 2];
        let mut hi = [f64::NEG_INFINITY; 2];
        for p in hull {
            let (x, y) = (p[0] - origin[0], p[1] - origin[1]);
            let (u, v) = (x * cos + y * sin, y * cos - x * sin);
            lo = [lo[0].min(u), lo[1].min(v)];
            hi = [hi[0].max(u), hi[1].max(v)];
        }
        let enclosing = (hi[0] - lo[0]) * (hi[1] - lo[1]);
        if enclosing < smallest {
            smallest = enclosing;
            rectangle = [lo, [hi[0], lo[1]], hi, [lo[0], hi[1]]]
                .map(|[u, v]| [origin[0] + cos * u - sin * v, origin[1] + sin * u + cos * v]);
        }
    }
    if area < smallest * 0.865 {
        return None;
    }
    Some(Scored::measure(
        Figure::Rectangle(rectangle),
        points,
        &sampled_edges(&rectangle, true),
        scale,
    ))
}

fn fit(points: &[Point], ink: Option<(f64, &[(Point, Point)])>) -> Fit {
    if points.len() < 2 || points.iter().flatten().any(|v| !v.is_finite()) {
        return Fit::None;
    }
    let hull = hull(points);
    if hull.len() < 2 {
        return Fit::None;
    }
    let (lo, hi) = limits(&hull);
    let scale = (hi[0] - lo[0]).max(hi[1] - lo[1]);
    if scale < 4. {
        return Fit::None;
    }
    let farthest = |from| {
        *hull
            .iter()
            .max_by(|&&a, &&b| squared_distance(from, a).total_cmp(&squared_distance(from, b)))
            .unwrap()
    };
    let start = farthest(hull[0]);
    let end = farthest(start);
    let endpoints = [start, end];
    if ink.is_none_or(|(length, _)| length <= distance(start, end) * 1.22) {
        let line = Scored::measure(
            Figure::Line(endpoints),
            points,
            &sampled_edges(&endpoints, false),
            scale,
        );
        if line.rms < 0.025 && line.worst < 0.06 {
            return Fit::Certain(line.figure);
        }
    }
    if hull.len() < 3 {
        return Fit::None;
    }
    let simple = simple_outline(points, &hull, scale, ink);
    school_match::classify(points, &hull, scale, ink, simple)
}

fn simple_outline(
    points: &[Point],
    hull: &[Point],
    scale: f64,
    ink: Option<(f64, &[(Point, Point)])>,
) -> Fit {
    if let Some((length, ends)) = ink {
        let perimeter: f64 = hull
            .iter()
            .enumerate()
            .map(|(i, &a)| distance(a, hull[(i + 1) % hull.len()]))
            .sum();
        if !loop_connected(ends, scale * 0.16) || length > 1.36 * perimeter {
            return Fit::None;
        }
    }
    let Some(frame) = oval_frame(hull) else {
        return Fit::None;
    };
    // A convex outline can enclose two neighboring figures or a letter. Interior
    // marks lie far from every supporting edge even when the outer hull looks round.
    let margin = (0.14 * scale).min(0.45 * frame.radii[1]);
    let edges: Vec<_> = hull
        .iter()
        .enumerate()
        .map(|(i, &a)| {
            let b = hull[(i + 1) % hull.len()];
            (a, b, margin * distance(a, b))
        })
        .collect();
    if points
        .iter()
        .any(|&p| edges.iter().all(|&(a, b, limit)| cross(a, b, p) > limit))
    {
        return Fit::None;
    }
    let Some(mut scores) = frame.scores(points, scale) else {
        return Fit::None;
    };
    if let Some(triangle) = triangle_score(points, &hull, &frame, scale) {
        scores.push(triangle);
    }
    if let Some(rectangle) = rectangle_score(points, &hull, frame.area, scale) {
        scores.push(rectangle);
    }
    choose(scores)
}

#[cfg(test)]
#[path = "geometry_fit_tests.rs"]
mod tests;
