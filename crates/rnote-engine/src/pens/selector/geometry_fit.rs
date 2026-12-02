//! Fit a single framed outline in document coordinates, independent of pen sample rate.
pub type Point = [f64; 2];

#[derive(Clone, Debug)]
pub enum Figure {
    Triangle([Point; 3]),
    Oval { center: Point, radii: Point },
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

fn matches_outline(points: &[Point], outline: &[Point], scale: f64) -> bool {
    fn fits(from: &[Point], to: &[Point], scale: f64) -> bool {
        let mut total = 0.;
        for &p in from {
            let err = to
                .iter()
                .map(|&q| distance(p, q))
                .fold(f64::INFINITY, f64::min)
                / scale;
            if err > 0.095 {
                return false;
            }
            total += err * err;
        }
        total / (from.len() as f64) < 0.035_f64.powi(2)
    }
    fits(points, outline, scale) && fits(outline, points, scale)
}

pub fn recognize_ink(strokes: &[Vec<Point>]) -> Vec<Figure> {
    if strokes.is_empty() || strokes.len() > 6 {
        return vec![];
    }
    let mut samples = Vec::new();
    for stroke in strokes {
        let length: f64 = stroke.windows(2).map(|s| distance(s[0], s[1])).sum();
        if !length.is_finite() || length < 1. {
            return vec![];
        }
        // Resample by arc length to give a slow stylus and sparse line segments equal weight.
        let step = length / 96.;
        let mut offset = 0.;
        let mut next = 0.;
        for s in stroke.windows(2) {
            let len = distance(s[0], s[1]);
            if len > 0. {
                while next < offset + len {
                    samples.push(interpolate(s[0], s[1], (next - offset) / len));
                    next += step;
                }
            }
            offset += len;
        }
        samples.push(*stroke.last().unwrap());
    }
    fit_outline(&samples)
}

pub fn fit_outline(points: &[Point]) -> Vec<Figure> {
    let mut corners = hull(points);
    if corners.len() < 3 {
        return vec![];
    }
    let scale = corners
        .iter()
        .map(|&p| distance(corners[0], p))
        .fold(0., f64::max);
    if scale < 4. {
        return vec![];
    }
    let extrema = |axis: usize| {
        corners
            .iter()
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), p| {
                (lo.min(p[axis]), hi.max(p[axis]))
            })
    };
    let (x1, x2) = extrema(0);
    let (y1, y2) = extrema(1);
    let center = [(x1 + x2) * 0.5, (y1 + y2) * 0.5];
    let radius = (x2 - x1 + y2 - y1) * 0.25;
    if ((x2 - x1) - (y2 - y1)).abs() < radius * 0.12 {
        let circle: Vec<_> = (0..96)
            .map(|i| {
                let theta = std::f64::consts::TAU * i as f64 / 96.;
                [
                    center[0] + radius * theta.cos(),
                    center[1] + radius * theta.sin(),
                ]
            })
            .collect();
        if matches_outline(points, &circle, 2. * radius) {
            return vec![Figure::Oval {
                center,
                radii: [radius; 2],
            }];
        }
    }
    while corners.len() > 3 {
        let n = corners.len();
        let i = (0..n)
            .min_by(|&a, &b| {
                let area =
                    |i| cross(corners[(i + n - 1) % n], corners[i], corners[(i + 1) % n]).abs();
                area(a).total_cmp(&area(b))
            })
            .unwrap();
        corners.remove(i);
    }
    if matches_outline(points, &sampled_edges(&corners, true), scale) {
        return vec![Figure::Triangle([corners[0], corners[1], corners[2]])];
    }
    vec![]
}

#[cfg(test)]
#[path = "geometry_fit_tests.rs"]
mod tests;
