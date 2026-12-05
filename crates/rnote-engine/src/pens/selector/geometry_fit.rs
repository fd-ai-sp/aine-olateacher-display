//! Fit a single framed outline in document coordinates, independent of pen sample rate.
use std::ops::Range;

pub type Point = [f64; 2];
const SHORT_TAIL_FRACTION: f64 = 0.13;
#[path = "outline_fit.rs"]
mod outline_fit;
#[path = "school_figures.rs"]
pub mod school;
#[path = "school_match.rs"]
mod school_match;

#[derive(Clone, Debug)]
pub enum Figure {
    Line([Point; 2]),
    /// Collinear marks in their original stroke order, including reversed dashes.
    DashedLine(Vec<[Point; 2]>),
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
    Contour(kurbo::BezPath),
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

fn projection_fraction(p: Point, a: Point, b: Point) -> f64 {
    ((p[0] - a[0]) * (b[0] - a[0]) + (p[1] - a[1]) * (b[1] - a[1]))
        / squared_distance(a, b).max(1e-9)
}

fn distance_to_segment(p: Point, a: Point, b: Point) -> f64 {
    distance(
        p,
        interpolate(a, b, projection_fraction(p, a, b).clamp(0., 1.)),
    )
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

fn choose(mut scores: Vec<Scored>, allow_automatic: bool) -> Fit {
    // Errors are fractions of the outline's size, independent of zoom and pen speed.
    scores.retain(|s| s.rms <= 0.09 && s.worst <= 0.225);
    scores.sort_by(|a, b| a.rms.total_cmp(&b.rms));
    let Some(best) = scores.first() else {
        return Fit::None;
    };
    let precise = best.rms <= 0.034 && best.worst <= 0.10;
    let limit = best.rms + if precise { 0.025 } else { 0.045 };
    scores.retain(|s| s.rms <= limit);
    if allow_automatic && precise && scores.len() == 1 {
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

/// Measure travel in chords at the scale of the figure. A pen can oscillate
/// around the same edge many times between two visually distinct positions.
/// Keep the last partial chord and restart at each pen lift so real retracing counts.
fn stroke_travel(stroke: &[Point], resolution: f64) -> f64 {
    let mut anchor = stroke[0];
    let mut length = 0.;
    for &p in &stroke[1..] {
        let step = distance(anchor, p);
        if step >= resolution {
            length += step;
            anchor = p;
        }
    }
    length + distance(anchor, stroke[stroke.len() - 1])
}

/// A pen can cross its starting point and continue along the same outline. Count
/// this as a closed seam only when the whole remaining tail retraces the start.
fn overtraced_seam(samples: &[Point], tolerance: f64) -> bool {
    let window = samples.len() / 5;
    let start = &samples[..window];
    let tail = &samples[samples.len() - window..];
    let Some(join) = tail
        .iter()
        .rposition(|&p| distance(p, samples[0]) <= tolerance)
    else {
        return false;
    };
    tail[join..]
        .iter()
        .all(|&p| start.iter().any(|&q| distance(p, q) <= tolerance))
}

/// Two closed outlines separated by empty paper do not supply the connecting
/// edges of a solid. Nested rings and intersecting outlines overlap in projection.
fn separate_closed_loops(first: &[Point], second: &[Point]) -> bool {
    let closed_bounds = |stroke: &[Point]| {
        let (lo, hi) = limits(stroke);
        let span = distance(lo, hi);
        (distance(stroke[0], stroke[stroke.len() - 1]) <= 0.085 * span)
            .then(|| (interpolate(lo, hi, 0.5), span))
    };
    let (Some((a, first_span)), Some((b, second_span))) =
        (closed_bounds(first), closed_bounds(second))
    else {
        return false;
    };
    let axis = [b[0] - a[0], b[1] - a[1]];
    let project = |p: &Point| (p[0] - a[0]) * axis[0] + (p[1] - a[1]) * axis[1];
    let end = first.iter().map(project).fold(f64::NEG_INFINITY, f64::max);
    let start = second.iter().map(project).fold(f64::INFINITY, f64::min);
    start - end > 0.085 * first_span.max(second_span) * distance(a, b)
}

pub fn recognize_ink(strokes: &[Vec<Point>]) -> Fit {
    recognize_ink_selection(strokes).0
}

/// When only the outer strokes form the figure, return their indices so the
/// selector can replace those strokes while keeping the original interior ink.
pub(crate) fn recognize_ink_selection(strokes: &[Vec<Point>]) -> (Fit, Option<Vec<usize>>) {
    fit_ink_strokes(strokes, true)
}

fn fit_ink_strokes(strokes: &[Vec<Point>], consider_short_mark: bool) -> (Fit, Option<Vec<usize>>) {
    if let [stroke] = strokes
        && !stroke.is_empty()
        && stroke.iter().flatten().all(|v| v.is_finite())
    {
        let (lo, hi) = limits(stroke);
        if distance(lo, hi) < 1.5 {
            return (framed_dot(lo, hi), None);
        }
    }
    if strokes.is_empty() || strokes.len() > 96 {
        return (Fit::None, None);
    }
    let mut ends = Vec::new();
    let mut length = 0.;
    let mut has_subunit_mark = false;
    for stroke in strokes {
        let n: f64 = stroke.windows(2).map(|s| distance(s[0], s[1])).sum();
        if !n.is_finite() || n <= f64::EPSILON {
            return (Fit::None, None);
        }
        has_subunit_mark |= n < 1.;
        length += n;
        ends.push((stroke[0], stroke[stroke.len() - 1]));
    }
    if let [first, second] = strokes
        && separate_closed_loops(first, second)
    {
        return (Fit::None, None);
    }
    // Allocate samples by distance across all sides, not by pointer event count.
    let count = if strokes.len() > 4 { 384 } else { 224 };
    let mut samples = Vec::with_capacity(count + strokes.len() * 2);
    let mut runs = Vec::with_capacity(strokes.len());
    let step = length / count as f64;
    for stroke in strokes {
        let start = samples.len();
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
        runs.push(start..samples.len());
    }
    // Score the original sampled ink, including off-outline marks. Only the
    // length used to distinguish a single traversal from a retrace is debounced.
    let (lo, hi) = limits(&samples);
    let scale = (hi[0] - lo[0]).max(hi[1] - lo[1]);
    let resolution = 0.025 * scale;
    let travel = strokes.iter().map(|s| stroke_travel(s, resolution)).sum();
    if let [(start, end)] = ends.as_mut_slice()
        && distance(*start, *end) > 0.085 * scale
        && overtraced_seam(&samples, 0.045 * scale)
    {
        *end = *start;
    }
    let result = fit(&samples, Some((travel, &ends)));
    if matches!(result, Fit::Certain(Figure::DashedLine(_))) {
        return (result, None);
    }
    // A very short final dash can be real at high zoom. Other interpretations
    // retain the original minimum length for each input stroke.
    if has_subunit_mark {
        return (Fit::None, None);
    }
    if runs.len() > 1
        && let Some((figure, perimeter)) = outline_with_inner_lines(&samples, Some(&runs), &result)
    {
        return (Fit::Certain(figure), Some(perimeter));
    }
    if runs.len() == 1
        && let Some(trace) = outline_fit::trim_overrun(&samples, scale)
        && let Some(choices) = fit_trimmed_ink(&trace)
    {
        return (Fit::Candidates(choices), None);
    }
    if matches!(result, Fit::None)
        && let Some(figure) = outline_fit::regularize(&samples, &runs, scale)
    {
        return (Fit::Candidates(vec![figure]), None);
    }
    if consider_short_mark
        && matches!(result, Fit::None)
        && let Some((choices, perimeter)) = fit_beside_short_mark(&samples, &runs, scale)
    {
        return (Fit::Candidates(choices), Some(perimeter));
    }
    (result, None)
}

/// Recover the ordinary geometry first. A shortened stroke always requires
/// confirmation so the teacher can keep the full pen trace.
fn fit_trimmed_ink(trace: &[Point]) -> Option<Vec<Figure>> {
    let (lo, hi) = limits(trace);
    let scale = (hi[0] - lo[0]).max(hi[1] - lo[1]);
    let ends = [(trace[0], trace[trace.len() - 1])];
    let length = stroke_travel(trace, 0.025 * scale);
    match fit(trace, Some((length, &ends))) {
        Fit::Certain(figure) => Some(vec![figure]),
        Fit::Candidates(choices) => Some(choices),
        Fit::None => outline_fit::regularize(trace, std::slice::from_ref(&(0..trace.len())), scale)
            .map(|figure| vec![figure]),
    }
}

/// Try the outline once with a short branch left out of the fit. As an independent
/// pen stroke it remains on the board, just like a guide beside a figure.
fn fit_beside_short_mark(
    points: &[Point],
    runs: &[Range<usize>],
    scale: f64,
) -> Option<(Vec<Figure>, Vec<usize>)> {
    if runs.len() < 2 || scale < 12. {
        return None;
    }
    let (mark, _) = runs
        .iter()
        .enumerate()
        .filter_map(|(i, run)| {
            let stroke = &points[run.clone()];
            let length: f64 = stroke.windows(2).map(|s| distance(s[0], s[1])).sum();
            if length > SHORT_TAIL_FRACTION * scale {
                return None;
            }
            let miss = |point| {
                runs.iter()
                    .enumerate()
                    .filter(|(j, _)| *j != i)
                    .flat_map(|(_, run)| points[run.clone()].windows(2))
                    .map(|s| distance_to_segment(point, s[0], s[1]))
                    .fold(f64::INFINITY, f64::min)
            };
            let a = miss(stroke[0]);
            let b = miss(stroke[stroke.len() - 1]);
            (a.min(b) <= 0.02 * scale && a.max(b) > 0.03 * scale).then_some((i, a.max(b)))
        })
        .max_by(|a, b| a.1.total_cmp(&b.1))?;
    let indices: Vec<_> = (0..runs.len()).filter(|&i| i != mark).collect();
    let strokes: Vec<_> = indices
        .iter()
        .map(|&i| points[runs[i].clone()].to_vec())
        .collect();
    let (fit, perimeter) = fit_ink_strokes(&strokes, false);
    let choices = match fit {
        Fit::Certain(figure) => vec![figure],
        Fit::Candidates(choices) => choices,
        Fit::None => return None,
    };
    let perimeter = match perimeter {
        Some(perimeter) => perimeter.into_iter().map(|i| indices[i]).collect(),
        None => indices,
    };
    Some((choices, perimeter))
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
    let result = fit(points, None);
    if let Some((figure, _)) = outline_with_inner_lines(points, None, &result) {
        return Fit::Certain(figure);
    }
    result
}

/// Recover a straight-edged perimeter with pen strokes or pixels inside it.
/// The perimeter alone must support every side. A solid with identifiable inner
/// edges still goes through the full construction matcher.
fn outline_with_inner_lines(
    points: &[Point],
    runs: Option<&[Range<usize>]>,
    whole: &Fit,
) -> Option<(Figure, Vec<usize>)> {
    if points.len() < 3 || points.iter().flatten().any(|v| !v.is_finite()) {
        return None;
    }
    let h = hull(points);
    let (lo, hi) = limits(&h);
    let scale = (hi[0] - lo[0]).max(hi[1] - lo[1]);
    if scale < 4. {
        return None;
    }
    if let Some(guided) = triangle_with_altitude(points, runs, &h, scale) {
        return Some(guided);
    }
    let solid = |f: &Figure| matches!(f, Figure::School { kind, .. } if school::get(kind).is_some_and(|t| t.solid));
    if match whole {
        Fit::Certain(f) => solid(f),
        Fit::Candidates(v) => v.iter().any(solid),
        Fit::None => false,
    } {
        return None;
    }
    let corners = school_match::polygon_corners(&h, scale)?;
    let edges: Vec<_> = corners
        .iter()
        .copied()
        .zip(corners.iter().copied().cycle().skip(1))
        .map(|(a, b)| (a, b, distance(a, b)))
        .collect();
    let near_edge = |p| {
        edges
            .iter()
            .any(|&(a, b, _)| distance_to_segment(p, a, b) <= 0.035 * scale)
    };
    let inside = |p| {
        edges
            .iter()
            .all(|&(a, b, length)| cross(a, b, p) >= -0.015 * scale * length)
    };
    let mut outline = Vec::new();
    let mut perimeter = Vec::new();
    if let Some(runs) = runs {
        let mut ends = Vec::new();
        for (i, run) in runs.iter().enumerate() {
            let stroke = &points[run.clone()];
            let (a, b) = (stroke[0], stroke[stroke.len() - 1]);
            let (lo, hi) = limits(stroke);
            // Short pen lifts at a vertex can be the first dash of a guide.
            if distance(lo, hi) >= 0.10 * scale && stroke.iter().copied().all(near_edge) {
                outline.extend_from_slice(stroke);
                perimeter.push(i);
                ends.push((a, b));
            } else {
                let length = distance(a, b);
                if length < 1e-6
                    || stroke.iter().any(|&p| {
                        !inside(p) || distance_to_segment(p, a, b) > 0.10 * length + 0.003 * scale
                    })
                {
                    return None;
                }
            }
        }
        if ends.is_empty() || ends.len() == runs.len() || !loop_connected(&ends, scale * 0.065) {
            return None;
        }
    } else {
        for &p in points {
            if near_edge(p) {
                outline.push(p);
            } else if !inside(p) {
                return None;
            }
        }
        if outline.len() == points.len() {
            return None;
        }
    }
    if outline.len() < 3 {
        return None;
    }
    let model = sampled_edges(&corners, true);
    let figure = match corners.try_into() {
        Ok(triangle) => Figure::Triangle(triangle),
        Err(pts) => Figure::School {
            kind: "polygon",
            pts,
            variant: 0,
        },
    };
    let score = Scored::measure(figure, &outline, &model, scale);
    (score.rms <= 0.025 && score.worst <= 0.060).then_some((score.figure, perimeter))
}

/// A single altitude can make a freehand triangle resemble a solid template.
/// Check the three drawn corners and all sides after taking the guide out of the fit.
fn triangle_with_altitude(
    points: &[Point],
    runs: Option<&[Range<usize>]>,
    hull: &[Point],
    scale: f64,
) -> Option<(Figure, Vec<usize>)> {
    let triangle = school_match::triangle_corners(hull, scale)?;
    let model = sampled_edges(&triangle, true);
    for (i, &vertex) in triangle.iter().enumerate() {
        let a = triangle[(i + 1) % 3];
        let b = triangle[(i + 2) % 3];
        let base_position = projection_fraction(vertex, a, b);
        if !(0.10..=0.90).contains(&base_position) {
            continue;
        }
        let foot = interpolate(a, b, base_position);
        let near_guide = |p| distance_to_segment(p, vertex, foot) <= 0.028 * scale;
        let mut first = 1_f64;
        let mut last = 0_f64;
        let mut middle = false;
        let mut note_guide = |p| {
            let along = projection_fraction(p, vertex, foot);
            // Ink at the apex or base can be part of an edge. Look between them.
            if (0.12..=0.88).contains(&along) {
                first = first.min(along);
                last = last.max(along);
                middle |= (0.38..=0.62).contains(&along);
            }
        };
        let mut outline = Vec::new();
        let mut perimeter = Vec::new();
        if let Some(runs) = runs {
            let mut ends = Vec::new();
            for (i, run) in runs.iter().enumerate() {
                let stroke = &points[run.clone()];
                if stroke.iter().copied().all(near_guide) {
                    stroke.iter().copied().for_each(&mut note_guide);
                } else {
                    outline.extend_from_slice(stroke);
                    perimeter.push(i);
                    ends.push((stroke[0], stroke[stroke.len() - 1]));
                }
            }
            if ends.is_empty() || !loop_connected(&ends, 0.065 * scale) {
                continue;
            }
        } else {
            for &p in points {
                if near_guide(p) {
                    note_guide(p);
                } else {
                    outline.push(p);
                }
            }
        }
        if !middle || last - first < 0.42 || outline.len() < 3 {
            continue;
        }
        let score = Scored::measure(Figure::Triangle(triangle), &outline, &model, scale);
        if score.rms <= 0.032 && score.worst <= 0.068 {
            return Some((score.figure, perimeter));
        }
    }
    None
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

/// When individually drawn sides run past a corner, their intersection is a
/// better corner than the outermost pen tip. Require four supported sides and
/// allow a repair stroke only if it follows one of those same sides.
fn rectangle_from_pen_sides(
    points: &[Point],
    ends: &[(Point, Point)],
    scale: f64,
) -> Option<Figure> {
    if !(4..=8).contains(&ends.len()) {
        return None;
    }
    let &(origin, end) = ends
        .iter()
        .max_by(|&&(a, b), &&(c, d)| squared_distance(a, b).total_cmp(&squared_distance(c, d)))?;
    let length = distance(origin, end);
    if length < 0.25 * scale {
        return None;
    }
    let (cos, sin) = ((end[0] - origin[0]) / length, (end[1] - origin[1]) / length);
    let project = |p: Point| {
        let (x, y) = (p[0] - origin[0], p[1] - origin[1]);
        [x * cos + y * sin, y * cos - x * sin]
    };
    let mut sides: [Vec<(f64, f64)>; 2] = [Vec::new(), Vec::new()];
    for &(a, b) in ends {
        let (a, b) = (project(a), project(b));
        let span = [(b[0] - a[0]).abs(), (b[1] - a[1]).abs()];
        let normal = usize::from(span[0] >= span[1]);
        let along = span[1 - normal];
        if along < 0.07 * scale || span[normal] > 0.22 * along {
            return None;
        }
        sides[normal].push(((a[normal] + b[normal]) * 0.5, along));
    }
    let mut lo = [f64::INFINITY; 2];
    let mut hi = [f64::NEG_INFINITY; 2];
    for (i, runs) in sides.iter().enumerate() {
        for &(offset, width) in runs {
            if width >= 0.25 * scale {
                lo[i] = lo[i].min(offset);
                hi[i] = hi[i].max(offset);
            }
        }
        if hi[i] - lo[i] < 0.15 * scale
            || runs
                .iter()
                .any(|&(v, _)| (v - lo[i]).abs().min((v - hi[i]).abs()) > 0.055 * scale)
        {
            return None;
        }
    }
    let corners = [lo, [hi[0], lo[1]], hi, [lo[0], hi[1]]]
        .map(|[u, v]| [origin[0] + cos * u - sin * v, origin[1] + sin * u + cos * v]);
    let score = Scored::measure(
        Figure::Rectangle(corners),
        points,
        &sampled_edges(&corners, true),
        scale,
    );
    (score.rms <= 0.04 && score.worst <= 0.12).then_some(score.figure)
}

/// A single unfinished side can suggest a polygon if both pen ends land on that
/// side and at least half of it remains drawn. An open U lacks the whole side.
fn gap_on_drawn_side(score: &Scored, gap: (Point, Point), scale: f64) -> bool {
    let vertices: &[Point] = match &score.figure {
        Figure::Triangle(v) => v,
        Figure::Rectangle(v) => v,
        _ => return false,
    };
    if score.rms > 0.034 || score.worst > 0.12 {
        return false;
    }
    let gap_length = distance(gap.0, gap.1);
    vertices.iter().enumerate().any(|(i, &a)| {
        let b = vertices[(i + 1) % vertices.len()];
        let side = distance(a, b);
        gap_length <= 0.5 * side
            && [gap.0, gap.1]
                .into_iter()
                .all(|p| distance_to_segment(p, a, b) <= 0.035 * scale)
    })
}

/// Project each pen-down interval separately. Checking the intervals in spatial
/// order distinguishes real gaps from a retrace or a pen lift at a shared end.
fn dashed_line(points: &[Point], ends: &[(Point, Point)], span: f64) -> Option<Figure> {
    use p2d::math::Vector2;

    if ends.len() < 2 {
        return None;
    }
    // The input has already been sampled by distance, so a slow dash cannot
    // pull the fitted direction towards its own wobble.
    let origin = Vector2::from_array(points[0]);
    let center = origin
        + points
            .iter()
            .map(|&p| Vector2::from_array(p) - origin)
            .sum::<Vector2>()
            / points.len() as f64;
    let relative = |p| Vector2::from_array(p) - center;
    let moment: Vector2 = points
        .iter()
        .map(|&p| {
            let d = relative(p);
            Vector2::new(d.x * d.x - d.y * d.y, 2. * d.x * d.y)
        })
        .sum();
    let (y, x) = (0.5 * moment.y.atan2(moment.x)).sin_cos();
    // Remove small hand drift from an intended horizontal or vertical guide.
    let axis = if y.abs() < 0.045 {
        Vector2::X
    } else if x.abs() < 0.045 {
        Vector2::Y
    } else {
        Vector2::new(x, y)
    };
    if points
        .iter()
        .any(|&p| relative(p).perp_dot(axis).abs() > 0.045 * span)
    {
        return None;
    }
    let mut intervals = Vec::with_capacity(ends.len());
    let mut dashes = Vec::with_capacity(ends.len());
    for &(a, b) in ends {
        let start = relative(a).dot(axis);
        let end = relative(b).dot(axis);
        // Parallel cross-hatches are not dashes along the row that contains them.
        if (end - start).abs() <= 0.75 * distance(a, b) {
            return None;
        }
        intervals.push((start.min(end), start.max(end)));
        dashes.push([start, end].map(|t| (center + t * axis).to_array()));
    }
    intervals.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut visible_gap = false;
    for pair in intervals.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let gap = b.0 - a.1;
        let shorter = (a.1 - a.0).min(b.1 - b.0);
        // A short overrun can join two parts of one dash. Long shared spans
        // are more consistent with separate parallel strokes or retracing.
        if gap < -0.20 * shorter {
            return None;
        }
        visible_gap |= gap > 0.08 * shorter;
    }
    visible_gap.then_some(Figure::DashedLine(dashes))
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
    let span = distance(start, end);
    if ink.is_none_or(|(length, _)| length <= span * 1.22) {
        if let Some((_, ends)) = ink
            && let Some(dashes) = dashed_line(points, ends, span)
        {
            return Fit::Certain(dashes);
        }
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
    let result = school_match::classify(points, &hull, scale, ink, simple);
    if matches!(result, Fit::None)
        && let Some((_, ends)) = ink
        && let Some(rectangle) = rectangle_from_pen_sides(points, ends, scale)
    {
        return Fit::Candidates(vec![rectangle]);
    }
    result
}

fn simple_outline(
    points: &[Point],
    hull: &[Point],
    scale: f64,
    ink: Option<(f64, &[(Point, Point)])>,
) -> Fit {
    let mut gap = None;
    if let Some((length, ends)) = ink {
        let perimeter: f64 = hull
            .iter()
            .enumerate()
            .map(|(i, &a)| distance(a, hull[(i + 1) % hull.len()]))
            .sum();
        if length > 1.36 * perimeter {
            return Fit::None;
        }
        if !loop_connected(ends, scale * 0.16) {
            let &[pair] = ends else { return Fit::None };
            if distance(pair.0, pair.1) > 0.22 * scale {
                return Fit::None;
            }
            gap = Some(pair);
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
    let mut scores = if gap.is_some() {
        Vec::new()
    } else if let Some(scores) = frame.scores(points, scale) {
        scores
    } else {
        return Fit::None;
    };
    for score in [
        triangle_score(points, hull, &frame, scale),
        rectangle_score(points, hull, frame.area, scale),
    ]
    .into_iter()
    .flatten()
    {
        if gap.is_none_or(|ends| gap_on_drawn_side(&score, ends, scale)) {
            scores.push(score);
        }
    }
    choose(scores, gap.is_none())
}

#[cfg(test)]
#[path = "geometry_fit_tests.rs"]
pub(super) mod tests;
