//! Regularize one closed hand-drawn outline into joined lines and Bézier curves.
use super::{
    Figure, Point, Scored, cross, distance, distance_to_segment, interpolate,
    school_match::{intersecting_sides, simplify_chain},
};
use kurbo::{
    BezPath, CubicBez, ParamCurve, PathEl,
    simplify::{SimplifyOptions, simplify_bezpath},
};
use p2d::math::Vector2;
use rnote_compose::{ext::Vector2Ext, shapes::CubicBezier};
use std::ops::Range;

/// Join near pen lifts in traversal order and weld each small gap at its midpoint.
fn closed_trace(points: &[Point], runs: &[Range<usize>], gap: f64) -> Option<Vec<Point>> {
    let (first, rest) = runs.split_first()?;
    let mut trace = points[first.clone()].to_vec();
    let mut rest: Vec<_> = rest.iter().map(|run| &points[run.clone()]).collect();
    while !rest.is_empty() {
        let end = *trace.last()?;
        let (index, reverse, miss) = rest
            .iter()
            .enumerate()
            .flat_map(|(i, run)| {
                [
                    (i, false, distance(end, run[0])),
                    (i, true, distance(end, run[run.len() - 1])),
                ]
            })
            .min_by(|a, b| a.2.total_cmp(&b.2))?;
        if miss > gap {
            return None;
        }
        let run = rest.swap_remove(index);
        // A separate closed stroke has no two distinct ends to join into this loop.
        if distance(run[0], run[run.len() - 1]) <= gap {
            return None;
        }
        let last = trace.last_mut()?;
        if reverse {
            *last = interpolate(*last, run[run.len() - 1], 0.5);
            trace.extend(run.iter().rev().skip(1).copied());
        } else {
            *last = interpolate(*last, run[0], 0.5);
            trace.extend_from_slice(&run[1..]);
        }
    }
    let first = trace[0];
    let last = trace.last_mut()?;
    if distance(*last, first) > gap {
        return None;
    }
    let seam = interpolate(first, *last, 0.5);
    *last = seam;
    trace[0] = seam;
    trace.dedup();
    (trace.len() >= 5).then_some(trace)
}

/// A regularized outline must keep a single loop, including when the pen paused
/// or a fitted curve approaches another part of the outline.
fn simple_loop(trace: &[Point], scale: f64) -> bool {
    let edges = trace.windows(2);
    let twice_area: f64 = edges
        .clone()
        .map(|edge| cross(trace[0], edge[0], edge[1]))
        .sum();
    twice_area.abs() > 0.06 * scale * scale
        && edges.clone().enumerate().all(|(i, a)| {
            edges.clone().enumerate().skip(i + 2).all(|(j, b)| {
                (i == 0 && j + 2 == trace.len()) || !intersecting_sides(a[0], a[1], b[0], b[1])
            })
        })
}

/// Seed the curve fit with smooth segments between measured knots.
/// One-sided tangents keep a real corner sharp. Short control arms prevent a
/// long straight edge from pulling an adjacent short curve out of the outline.
fn spline(knots: &[Point], scale: f64) -> BezPath {
    let points: Vec<_> = knots.iter().copied().map(Vector2::from_array).collect();
    let count = points.len();
    let corner = |a: Vector2, b: Vector2, c: Vector2| {
        let incoming = b - a;
        let outgoing = c - b;
        let lengths = incoming.length() * outgoing.length();
        lengths > (0.012 * scale).powi(2) && incoming.dot(outgoing) < 0.55 * lengths
    };
    let mut path = BezPath::new();
    path.move_to(points[0].to_kurbo_point());
    for i in 0..count {
        let prev = points[(i + count - 1) % count];
        let start = points[i];
        let end = points[(i + 1) % count];
        let next = points[(i + 2) % count];
        let Some(cubic) = CubicBezier::new_w_catmull_rom(prev, start, end, next) else {
            continue;
        };
        let arm = start.distance(end) / 3.;
        let control = |from: Vector2, to: Vector2, control: Vector2, at_corner| {
            if at_corner {
                from.lerp(to, 1. / 3.)
            } else {
                let tangent = control - from;
                from + tangent * (arm / tangent.length().max(arm))
            }
        };
        path.curve_to(
            control(start, end, cubic.cp1, corner(prev, start, end)).to_kurbo_point(),
            control(end, start, cubic.cp2, corner(start, end, next)).to_kurbo_point(),
            end.to_kurbo_point(),
        );
    }
    path.close_path();
    path
}

/// Fit a fallback only to one coherent, curved enclosure. Preserve the measured
/// corner positions and require the rendered path to match the ink in both directions.
pub(super) fn regularize(points: &[Point], runs: &[Range<usize>], scale: f64) -> Option<Figure> {
    if !scale.is_finite() || scale < 12. {
        return None;
    }
    let trace = closed_trace(points, runs, 0.035 * scale)?;
    if !simple_loop(&trace, scale) {
        return None;
    }
    let far = (1..trace.len() - 1)
        .max_by(|&a, &b| distance(trace[0], trace[a]).total_cmp(&distance(trace[0], trace[b])))?;
    let mut knots = Vec::new();
    simplify_chain(&trace[..=far], 0.003 * scale, &mut knots);
    simplify_chain(&trace[far..], 0.003 * scale, &mut knots);
    knots.dedup();
    if knots.len() < 3 {
        return None;
    }
    let raw = spline(&knots, scale);

    let fitted = simplify_bezpath(
        raw.iter(),
        0.009 * scale,
        &SimplifyOptions::default().angle_thresh(0.8),
    );
    let mut path = BezPath::new();
    let mut previous = kurbo::Point::ORIGIN;
    for element in fitted.iter() {
        match element {
            PathEl::MoveTo(p) | PathEl::LineTo(p) => {
                previous = p;
                path.push(element);
            }
            PathEl::CurveTo(a, b, end) => {
                let curve = CubicBez::new(previous, a, b, end);
                let straight = (1..8).all(|i| {
                    let p = curve.eval(f64::from(i) / 8.);
                    distance_to_segment([p.x, p.y], [previous.x, previous.y], [end.x, end.y])
                        <= 0.009 * scale
                });
                if straight {
                    path.line_to(end);
                } else {
                    path.push(element);
                }
                previous = end;
            }
            _ => path.push(element),
        }
    }
    if path.elements().len() > 18
        || !path
            .elements()
            .iter()
            .any(|el| matches!(el, PathEl::CurveTo(..) | PathEl::QuadTo(..)))
    {
        return None;
    }
    let mut model: Vec<Point> = path
        .segments()
        .flat_map(|segment| {
            (0..=24).map(move |i| {
                let p = segment.eval(i as f64 / 24.);
                [p.x, p.y]
            })
        })
        .collect();
    model.dedup();
    if !model.iter().flatten().all(|v| v.is_finite()) || !simple_loop(&model, scale) {
        return None;
    }
    let result = Scored::measure(Figure::Contour(path), points, &model, scale);
    (result.rms <= 0.021 && result.worst <= 0.038).then_some(result.figure)
}
