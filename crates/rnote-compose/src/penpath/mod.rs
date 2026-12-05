// Modules
mod element;
mod segment;

// Re-exports
pub use element::Element;
pub use segment::Segment;

// Imports
use crate::Transformable;
use crate::ext::{KurboShapeExt, Vector2Ext};
use crate::shapes::{CubicBezier, Line, QuadraticBezier, Shapeable};
use kurbo::{ParamCurveArclen, Shape};
use p2d::bounding_volume::{Aabb, BoundingVolume};
use p2d::math::Vector2;
use serde::{Deserialize, Serialize};
use std::ops::Range;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename = "pen_path")]
/// a pen path, consisting of segments of pen input elements
pub struct PenPath {
    /// The path start
    #[serde(rename = "start")]
    pub start: Element,
    /// The segments
    #[serde(rename = "segments")]
    pub segments: Vec<Segment>,
    #[serde(default, rename = "endTaper", skip_serializing_if = "Option::is_none")]
    end_taper: Option<EndTaper>,
}

/// Width multipliers on a suffix of the centerline. The pressure samples are kept intact.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct EndTaper {
    start_fraction: f64,
    start_scale: f64,
    end_scales: Vec<f64>,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct SegmentTaper {
    pub(crate) start_fraction: f64,
    pub(crate) start_scale: f64,
    pub(crate) end_scale: f64,
}

impl SegmentTaper {
    pub(crate) fn scale_at(self, fraction: f64) -> f64 {
        let span = (1. - self.start_fraction).max(f64::EPSILON);
        let progress = ((fraction - self.start_fraction) / span).clamp(0., 1.);
        self.start_scale + (self.end_scale - self.start_scale) * progress
    }
}

impl Shapeable for PenPath {
    fn bounds(&self) -> Aabb {
        let mut bounds = Aabb::from_points(std::iter::once(self.start.pos));

        let mut prev = self.start;
        for seg in self.segments.iter() {
            match seg {
                Segment::LineTo { end } => {
                    bounds.take_point(end.pos);

                    prev = *end;
                }
                Segment::QuadBezTo { cp, end } => {
                    let quadbez = QuadraticBezier {
                        start: prev.pos,
                        cp: *cp,
                        end: end.pos,
                    };

                    bounds.merge(&quadbez.outline_path().bounding_box().bounds_to_p2d_aabb());
                    prev = *end;
                }
                Segment::CubBezTo { cp1, cp2, end } => {
                    let cubbez = CubicBezier {
                        start: prev.pos,
                        cp1: *cp1,
                        cp2: *cp2,
                        end: end.pos,
                    };

                    bounds.merge(&cubbez.outline_path().bounding_box().bounds_to_p2d_aabb());
                    prev = *end;
                }
            }
        }

        bounds
    }

    fn hitboxes(&self) -> Vec<Aabb> {
        self.hitboxes_w_segs_indices()
            .into_iter()
            .flat_map(|(_, hb)| hb)
            .collect()
    }

    fn outline_path(&self) -> kurbo::BezPath {
        kurbo::BezPath::from_iter(self.to_kurbo_el_iter())
    }
}

impl Transformable for PenPath {
    fn translate(&mut self, offset: Vector2) {
        self.start.translate(offset);
        self.segments.iter_mut().for_each(|segment| {
            segment.translate(offset);
        });
    }

    fn rotate(&mut self, angle: f64, center: Vector2) {
        self.start.rotate(angle, center);
        self.segments.iter_mut().for_each(|segment| {
            segment.rotate(angle, center);
        });
    }

    fn scale(&mut self, scale: Vector2) {
        self.start.scale(scale);
        self.segments.iter_mut().for_each(|segment| {
            segment.scale(scale);
        });
    }
}

impl PenPath {
    /// A new pen path
    pub fn new(start: Element) -> Self {
        Self {
            start,
            segments: Vec::default(),
            end_taper: None,
        }
    }

    /// A new pen path with segments
    pub fn new_w_segments(start: Element, segments: impl IntoIterator<Item = Segment>) -> Self {
        Self {
            start,
            segments: segments.into_iter().collect(),
            end_taper: None,
        }
    }

    /// Copy a segment range with the original endpoint widths, including for eraser splits.
    pub fn subpath(&self, range: Range<usize>) -> Self {
        let start = self.element_at(range.start);
        let segments = self.segments[range.clone()].to_vec();
        let end_taper = self.end_taper.as_ref().and_then(|taper| {
            let offset = self.segments.len().saturating_sub(taper.end_scales.len());
            let first = range.start.saturating_sub(offset);
            let end = range.end.saturating_sub(offset);
            if first >= end {
                return None;
            }
            let first_taper = self.segment_taper(offset + first)?;
            Some(EndTaper {
                start_fraction: first_taper.start_fraction,
                start_scale: first_taper.start_scale,
                end_scales: taper.end_scales[first..end].to_vec(),
            })
        });
        Self {
            start,
            segments,
            end_taper,
        }
    }

    /// Fade the width over the end of a stroke without changing its centerline or pressures.
    pub fn taper_end(&mut self, max_length: f64, end_scale: f64) {
        const CURVE_ACCURACY: f64 = 0.05;
        let mut trailing_curves = Vec::new();
        let mut measured = 0.;
        for (index, segment) in self.segments.iter().enumerate().rev() {
            let curve = segment.to_kurbo_segment(self.element_at(index).pos);
            let length = curve.arclen(CURVE_ACCURACY);
            trailing_curves.push((curve, length));
            measured += length;
            if measured >= 2. * max_length {
                break;
            }
        }

        // Keep at least the first half of very short strokes at their original pressure width.
        let length = max_length.min(measured * 0.5);
        if length <= f64::EPSILON {
            return;
        }
        let mut covered = 0.;
        let mut end_scales = Vec::new();
        for (curve, segment_length) in trailing_curves {
            end_scales.push(end_scale + (1. - end_scale) * (covered / length));
            let remaining = length - covered;
            if segment_length >= remaining {
                let start_fraction = curve.inv_arclen(segment_length - remaining, CURVE_ACCURACY);
                end_scales.reverse();
                self.end_taper = Some(EndTaper {
                    start_fraction,
                    start_scale: 1.,
                    end_scales,
                });
                return;
            }
            covered += segment_length;
        }
    }

    pub(crate) fn segment_taper(&self, index: usize) -> Option<SegmentTaper> {
        let taper = self.end_taper.as_ref()?;
        let offset = self.segments.len().saturating_sub(taper.end_scales.len());
        let index = index.checked_sub(offset)?;
        let end_scale = taper.end_scales.get(index)?.clamp(0., 1.);
        let (start_fraction, start_scale) = if index == 0 {
            (
                taper.start_fraction.clamp(0., 1. - f64::EPSILON),
                taper.start_scale,
            )
        } else {
            (0., taper.end_scales[index - 1])
        };
        Some(SegmentTaper {
            start_fraction,
            start_scale: start_scale.clamp(0., 1.),
            end_scale,
        })
    }

    fn element_at(&self, index: usize) -> Element {
        index
            .checked_sub(1)
            .map_or(self.start, |previous| self.segments[previous].end())
    }

    /// extracts the elements from the path. the path shape will be lost, as only the actual input elements are returned.
    pub fn into_elements(self) -> Vec<Element> {
        let mut elements = vec![self.start];

        elements.extend(self.segments.into_iter().map(|seg| match seg {
            Segment::LineTo { end } => end,
            Segment::QuadBezTo { end, .. } => end,
            Segment::CubBezTo { end, .. } => end,
        }));

        elements
    }

    /// Try to create a pen path from the elements. the first element will be the start
    pub fn try_from_elements(elements_iter: impl IntoIterator<Item = Element>) -> Option<Self> {
        let mut elements_iter = elements_iter.into_iter();

        let start = elements_iter.next()?;
        let segments = elements_iter
            .map(|el| Segment::LineTo { end: el })
            .collect::<Vec<Segment>>();

        Some(Self {
            start,
            segments,
            end_taper: None,
        })
    }

    /// Checks whether bounds collide with the path. If it does, it returns the indices of the colliding segments
    ///
    /// `loosened` loosens the segments hitboxes by the value
    pub fn hittest(&self, hit: &Aabb, loosened: f64) -> Vec<usize> {
        self.hitboxes_w_segs_indices()
            .into_iter()
            .filter_map(|(i, seg_hitboxes)| {
                seg_hitboxes
                    .into_iter()
                    .any(|hitbox| hitbox.loosened(loosened).intersects(hit))
                    .then_some(i?)
            })
            .collect()
    }

    fn hitboxes_w_segs_indices(&self) -> Vec<(Option<usize>, Vec<Aabb>)> {
        let mut hitboxes = Vec::with_capacity(self.segments.len());
        if self.segments.is_empty() {
            return vec![(
                None,
                vec![Aabb::from_half_extents(
                    self.start.pos,
                    Vector2::splat(self.start.pressure),
                )],
            )];
        }

        let mut prev = self.start;
        for (i, seg) in self.segments.iter().enumerate() {
            match seg {
                Segment::LineTo { end } => {
                    let n_splits = no_subsegments_for_segment_len((end.pos - prev.pos).length());
                    let line = Line {
                        start: prev.pos,
                        end: end.pos,
                    };

                    hitboxes.push((
                        Some(i),
                        line.split(n_splits)
                            .into_iter()
                            .map(|line| line.bounds())
                            .collect(),
                    ));
                    prev = *end;
                }
                Segment::QuadBezTo { cp, end } => {
                    let quadbez = QuadraticBezier {
                        start: prev.pos,
                        cp: *cp,
                        end: end.pos,
                    };

                    let n_splits =
                        no_subsegments_for_segment_len(quadbez.outline_path().perimeter(0.25));

                    hitboxes.push((
                        Some(i),
                        quadbez
                            .approx_with_lines(n_splits)
                            .into_iter()
                            .map(|line| line.bounds())
                            .collect(),
                    ));
                    prev = *end;
                }
                Segment::CubBezTo { cp1, cp2, end } => {
                    let cubbez = CubicBezier {
                        start: prev.pos,
                        cp1: *cp1,
                        cp2: *cp2,
                        end: end.pos,
                    };

                    let n_splits =
                        no_subsegments_for_segment_len(cubbez.outline_path().perimeter(0.25));

                    hitboxes.push((
                        Some(i),
                        cubbez
                            .approx_with_lines(n_splits)
                            .into_iter()
                            .map(|line| line.bounds())
                            .collect(),
                    ));
                    prev = *end;
                }
            }
        }

        hitboxes
    }

    /// Convert to [kurbo::BezPath], flattened to the given precision.
    pub fn to_kurbo_flattened(&self, tolerance: f64) -> kurbo::BezPath {
        let elements = self.to_kurbo_el_iter();

        let mut bezpath = kurbo::BezPath::new();
        kurbo::flatten(elements, tolerance, |el| bezpath.push(el));

        bezpath
    }

    fn to_kurbo_el_iter(&self) -> impl Iterator<Item = kurbo::PathEl> + '_ {
        std::iter::once(kurbo::PathEl::MoveTo(self.start.pos.to_kurbo_point())).chain(
            self.segments.iter().map(|s| match s {
                Segment::LineTo { end } => kurbo::PathEl::LineTo(end.pos.to_kurbo_point()),
                Segment::QuadBezTo { cp, end } => {
                    kurbo::PathEl::QuadTo(cp.to_kurbo_point(), end.pos.to_kurbo_point())
                }
                Segment::CubBezTo { cp1, cp2, end } => kurbo::PathEl::CurveTo(
                    cp1.to_kurbo_point(),
                    cp2.to_kurbo_point(),
                    end.pos.to_kurbo_point(),
                ),
            }),
        )
    }
}

impl Extend<Segment> for PenPath {
    fn extend<T: IntoIterator<Item = Segment>>(&mut self, iter: T) {
        self.segments.extend(iter);
    }
}

/// Calculates the number subsegment elements (for hitboxes/ flattening of bezier curve)
/// for the given segment length, capped with a maximum no of hitbox elements
pub(crate) fn no_subsegments_for_segment_len(len: f64) -> i32 {
    // Maximum hitbox diagonal ( below the threshold )
    const MAX_HITBOX_DIAGONAL: f64 = 15.0;
    const MAX_SUBSEGMENT_ELEMENTS: i32 = 5;

    if len < MAX_HITBOX_DIAGONAL * f64::from(MAX_SUBSEGMENT_ELEMENTS) {
        ((len / MAX_HITBOX_DIAGONAL).ceil() as i32).max(1)
    } else {
        // capping the no of elements for bigger len's,
        // avoiding huge amounts of hitboxes for large strokes that are drawn when zoomed out
        MAX_SUBSEGMENT_ELEMENTS
    }
}
