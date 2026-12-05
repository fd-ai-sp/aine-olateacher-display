//! Regularize a hand-drawn path into joined lines and Bézier curves.
use super::{
    Figure, Point, SHORT_TAIL_FRACTION, Scored, cross, distance, distance_to_segment, interpolate,
    school_match::{intersecting_sides, simplify_chain},
};
use kurbo::{
    BezPath, CubicBez, Line, ParamCurve, PathEl, PathSeg,
    simplify::{SimplifyOptions, simplify_bezpath},
};
use p2d::math::Vector2;
use rnote_compose::{ext::Vector2Ext, shapes::CubicBezier};
use std::ops::Range;

/// Recover a join actually drawn near both ends of a stroke. Limit the removed
/// length to a small part of the outline, measured along the pen trace.
pub(super) fn trim_overrun(trace: &[Point], scale: f64) -> Option<Vec<Point>> {
    let [first, ..] = trace else { return None };
    if scale < 12. || !scale.is_finite() {
        return None;
    }
    let max_tail = SHORT_TAIL_FRACTION * scale;
    let endpoint_gap = distance(*first, *trace.last()?);
    if endpoint_gap > max_tail || endpoint_gap < 0.006 * scale {
        return None;
    }
    let mut travel = vec![0.];
    let mut total = 0.;
    let mut previous = *first;
    for &point in &trace[1..] {
        total += distance(previous, point);
        travel.push(total);
        previous = point;
    }
    if total < 1.8 * scale {
        return None;
    }
    let line = |edge: &[Point]| Line::new((edge[0][0], edge[0][1]), (edge[1][0], edge[1][1]));
    let edges = trace.windows(2).enumerate();
    let mut best: Option<(f64, usize, usize, Point)> = None;
    for (i, head) in edges.clone().take_while(|(i, _)| travel[*i] <= max_tail) {
        for (j, tail) in edges
            .clone()
            .rev()
            .take_while(|(j, _)| total - travel[*j + 1] <= max_tail)
        {
            let intersections = PathSeg::Line(line(tail)).intersect_line(line(head));
            let Some(hit) = intersections.first() else {
                continue;
            };
            let seam = interpolate(head[0], head[1], hit.line_t);
            let excess = travel[i]
                + distance(head[0], seam)
                + distance(seam, tail[1])
                + (total - travel[j + 1]);
            if excess <= max_tail && best.is_none_or(|(shortest, ..)| excess < shortest) {
                best = Some((excess, i, j, seam));
            }
        }
    }
    let (excess, i, j, seam) = best?;
    if excess < 0.006 * scale {
        return None;
    }
    let mut closed = Vec::with_capacity(j - i + 2);
    closed.push(seam);
    closed.extend_from_slice(&trace[i + 1..=j]);
    closed.push(seam);
    closed.dedup();
    Some(closed)
}

/// Join near pen lifts in traversal order and weld each small gap at its midpoint.
fn joined_trace(points: &[Point], runs: &[Range<usize>], gap: f64) -> Option<Vec<Point>> {
    let (first, rest) = runs.split_first()?;
    let mut trace = points[first.clone()].to_vec();
    let mut rest: Vec<_> = rest.iter().map(|run| &points[run.clone()]).collect();
    while !rest.is_empty() {
        let [head, tail] = [trace[0], *trace.last()?];
        let (index, at_head, reverse, miss) = rest
            .iter()
            .enumerate()
            .flat_map(|(i, run)| {
                let [start, end] = [run[0], run[run.len() - 1]];
                [
                    (i, false, false, distance(tail, start)),
                    (i, false, true, distance(tail, end)),
                    (i, true, false, distance(head, start)),
                    (i, true, true, distance(head, end)),
                ]
            })
            .min_by(|a, b| a.3.total_cmp(&b.3))?;
        if miss > gap {
            return None;
        }
        let run = rest.swap_remove(index);
        // A separate closed stroke has no two distinct ends to join into this path.
        if distance(run[0], run[run.len() - 1]) <= gap {
            return None;
        }
        if at_head {
            trace.reverse();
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
    Some(trace)
}

/// Accept a continuous, non-crossing path. A closed path needs a visible enclosed area.
fn simple_trace(trace: &[Point], closed: bool, scale: f64) -> bool {
    let edges = trace.windows(2);
    (!closed
        || edges
            .clone()
            .map(|edge| cross(trace[0], edge[0], edge[1]))
            .sum::<f64>()
            .abs()
            > 0.06 * scale * scale)
        && edges.clone().enumerate().all(|(i, a)| {
            edges.clone().enumerate().skip(i + 2).all(|(j, b)| {
                (closed && i == 0 && j + 2 == trace.len())
                    || !intersecting_sides(a[0], a[1], b[0], b[1])
            })
        })
}

/// Seed the curve fit with smooth segments between measured knots.
/// One-sided tangents keep a real corner sharp. Short control arms prevent a
/// long straight edge from pulling an adjacent short curve out of the outline.
fn spline(knots: &[Point], closed: bool, scale: f64) -> BezPath {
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
    for i in 0..count - usize::from(!closed) {
        let start = points[i];
        let end = points[(i + 1) % count];
        let length = start.distance(end);
        // These widely spaced knots already agree with a straight chord within
        // the input simplification tolerance. Keep the adjoining bend separate.
        if !closed && length > 0.25 * scale {
            path.line_to(end.to_kurbo_point());
            continue;
        }
        // Extend the first and last chords only to compute open-end tangents.
        let prev = if !closed && i == 0 {
            start + (start - end)
        } else {
            points[(i + count - 1) % count]
        };
        let next = if !closed && i + 2 == count {
            end + (end - start)
        } else {
            points[(i + 2) % count]
        };
        let Some(cubic) = CubicBezier::new_w_catmull_rom(prev, start, end, next) else {
            continue;
        };
        let arm = length / 3.;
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
    if closed {
        path.close_path();
    }
    path
}

/// Fit runs of curves between the straight portions identified in the ink.
fn fit_spline(raw: &BezPath, scale: f64) -> BezPath {
    let options = SimplifyOptions::default().angle_thresh(0.8);
    let append_curves = |path: &mut BezPath, run: &[PathEl]| {
        let curves = simplify_bezpath(run.iter().copied(), 0.009 * scale, &options);
        path.extend(curves.iter().skip(1));
    };
    let mut fitted = BezPath::new();
    let mut elements = raw.iter();
    let first = elements.next().unwrap();
    fitted.push(first);
    let mut run = vec![first];
    for element in elements {
        if let PathEl::LineTo(end) = element {
            append_curves(&mut fitted, &run);
            fitted.line_to(end);
            run.clear();
            run.push(PathEl::MoveTo(end));
        } else {
            run.push(element);
        }
    }
    append_curves(&mut fitted, &run);
    fitted
}

/// Preserve pen endpoints for open paths and require the rendered path to match
/// the measured ink in both directions.
pub(super) fn regularize(points: &[Point], runs: &[Range<usize>], scale: f64) -> Option<Figure> {
    if !scale.is_finite() || scale < 12. {
        return None;
    }
    let gap = 0.035 * scale;
    let mut trace = joined_trace(points, runs, gap)?;
    let first = trace[0];
    let last = trace.last_mut()?;
    let closed = distance(first, *last) <= gap;
    if closed {
        let seam = interpolate(first, *last, 0.5);
        *last = seam;
        trace[0] = seam;
    }
    trace.dedup();
    let min_len = if closed { 5 } else { 3 };
    if trace.len() < min_len || !simple_trace(&trace, closed, scale) {
        return None;
    }
    let mut knots = Vec::new();
    if closed {
        // Split at a distant point so both parts of the loop have distinct ends.
        let far = (1..trace.len() - 1).max_by(|&a, &b| {
            distance(trace[0], trace[a]).total_cmp(&distance(trace[0], trace[b]))
        })?;
        simplify_chain(&trace[..=far], 0.003 * scale, &mut knots);
        simplify_chain(&trace[far..], 0.003 * scale, &mut knots);
    } else {
        simplify_chain(&trace, 0.003 * scale, &mut knots);
        knots.push(*trace.last()?);
    }
    if knots.len() < 3 {
        return None;
    }
    let raw = spline(&knots, closed, scale);

    let fitted = fit_spline(&raw, scale);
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
        || closed
            && !path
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
    if !model.iter().flatten().all(|v| v.is_finite()) || !simple_trace(&model, closed, scale) {
        return None;
    }
    let result = Scored::measure(Figure::Contour(path), points, &model, scale);
    (result.rms <= 0.021 && result.worst <= 0.038).then_some(result.figure)
}
