use super::{
    ResizeCorner, SelectorStyle,
    geometry_fit::{self, Figure, Fit},
};

use crate::{
    Camera, Engine, StrokeStore, WidgetFlags,
    engine::EngineViewMut,
    pens::Pen,
    store::StrokeKey,
    strokes::{BitmapImage, ShapeStroke, Stroke, VectorImage, resize::ImageSizeOption},
};
use p2d::{
    bounding_volume::{Aabb, BoundingSphere, BoundingVolume},
    math::Vector2,
};
use piet::{Color, RenderContext, StrokeStyle};
use rnote_compose::{
    Style, Transformable,
    ext::{AabbExt, Vector2Ext},
    shapes::Shape,
};
use std::{sync::Arc, time::Instant};

const FRAME_COLOR: Color = Color::rgb8(0x2e, 0x8d, 0x72);
const HANDLE_COLOR: Color = Color::rgb8(0x11, 0x70, 0x56);
const HANDLE_FILL: Color = Color::rgb8(0xff, 0xfe, 0xf8);
pub(super) const HANDLE_HIT_RADIUS: f64 = 24.;
const ROTATE_OFFSET: f64 = 28.;
pub(super) const ROTATE_DRAW_EXTENT: f64 = ROTATE_OFFSET + 12.;

/// The active recognition gesture uses the same pale tint and rounded dashed frame as the classroom dock.
pub(super) fn draw_fit_frame(cx: &mut impl RenderContext, rect: kurbo::Rect, zoom: f64) {
    let rounded = rect.to_rounded_rect(4. / zoom);
    let mut outline = StrokeStyle::new();
    outline.set_dash_pattern(vec![8. / zoom, 5. / zoom]);
    cx.fill(rounded, &Color::rgba8(0x28, 0x9c, 0x79, 0x1a));
    cx.stroke_styled(rounded, &Color::rgb8(0x1b, 0x80, 0x60), 2. / zoom, &outline);
}

/// Follow the same native vertices in recognition and in the Windows selection tool.
pub(super) fn selection_handles(
    store: &StrokeStore,
    keys: &[StrokeKey],
    style: SelectorStyle,
) -> Vec<Vector2> {
    if cfg!(windows) || style == SelectorStyle::Geometry {
        handles(store, keys)
    } else {
        Vec::new()
    }
}

pub(super) fn rotation_handle(
    bounds: Aabb,
    zoom: f64,
    vertices: &[Vector2],
) -> Option<BoundingSphere> {
    // A circle exposes just its radius. Groups and the other shapes can rotate.
    (vertices.len() != 1).then(|| {
        BoundingSphere::new(
            Vector2::new(bounds.center().x, bounds.maxs.y + ROTATE_OFFSET / zoom),
            HANDLE_HIT_RADIUS / zoom,
        )
    })
}

pub(super) fn group_handles(bounds: Aabb) -> [(ResizeCorner, Vector2); 4] {
    [
        (ResizeCorner::TopLeft, bounds.mins),
        (
            ResizeCorner::TopRight,
            Vector2::new(bounds.maxs.x, bounds.mins.y),
        ),
        (
            ResizeCorner::BottomLeft,
            Vector2::new(bounds.mins.x, bounds.maxs.y),
        ),
        (ResizeCorner::BottomRight, bounds.maxs),
    ]
}

pub(super) fn group_handle_at(bounds: Aabb, point: Vector2, zoom: f64) -> Option<ResizeCorner> {
    // Keep the middle of a small object draggable when the corner hot zones overlap.
    let radius = if bounds.contains_local_point(point) {
        (HANDLE_HIT_RADIUS / zoom).min(bounds.extents().min_element() * 0.5)
    } else {
        HANDLE_HIT_RADIUS / zoom
    };
    group_handles(bounds)
        .into_iter()
        .map(|(corner, position)| (corner, position.distance(point)))
        .filter(|&(_, distance)| distance <= radius)
        .min_by(|left, right| left.1.total_cmp(&right.1))
        .map(|(corner, _)| corner)
}

pub(super) fn draw_shape_selection(
    cx: &mut impl RenderContext,
    bounds: Aabb,
    vertices: &[Vector2],
    zoom: f64,
) {
    let frame = bounds.loosened(5. / zoom);
    let mut outline = StrokeStyle::new();
    outline.set_dash_pattern(vec![7. / zoom, 6. / zoom]);
    cx.stroke_styled(frame.to_kurbo_rect(), &FRAME_COLOR, 1.5 / zoom, &outline);
    let mut draw_handle = |pos: Vector2, radius: f64, outline_width: f64| {
        let node = kurbo::Circle::new(pos.to_kurbo_point(), radius / zoom);
        cx.fill(node, &HANDLE_FILL);
        cx.stroke(node, &HANDLE_COLOR, outline_width / zoom);
    };
    if vertices.is_empty() {
        for (_, pos) in group_handles(bounds) {
            draw_handle(pos, 7., 2.);
        }
    } else {
        for &vertex in vertices {
            draw_handle(vertex, 6.8, 2.4);
        }
    }
    if let Some(handle) = rotation_handle(bounds, zoom, vertices) {
        let center = handle.center.to_kurbo_point();
        let color = Color::rgb8(0x32, 0x80, 0x66);
        cx.stroke(
            kurbo::Line::new((center.x, frame.maxs.y), center),
            &color,
            1.2 / zoom,
        );
        let node = kurbo::Circle::new(center, 10. / zoom);
        cx.fill(node, &HANDLE_FILL);
        cx.stroke(node, &color, 1.7 / zoom);
        let radius = 5. / zoom;
        let start = -std::f64::consts::FRAC_PI_4;
        let arc = kurbo::Arc::new(center, (radius, radius), start, 5.5, 0.);
        let tip = center + kurbo::Vec2::from_angle(start) * radius;
        let icon_style = StrokeStyle::new().line_cap(piet::LineCap::Round);
        cx.stroke_styled(arc, &color, 1.2 / zoom, &icon_style);
        let arrow = kurbo::BezPath::from_vec(vec![
            kurbo::PathEl::MoveTo(tip + kurbo::Vec2::new(0., -3. / zoom)),
            kurbo::PathEl::LineTo(tip),
            kurbo::PathEl::LineTo(tip + kurbo::Vec2::new(-3. / zoom, 0.)),
        ]);
        cx.stroke_styled(arrow, &color, 1.2 / zoom, &icon_style);
    }
}

/// Sample only the framed part of the original bitmap. The affine is also used when
/// drawing the bitmap, so a moved, scaled or rotated image stays aligned with its overlay.
pub fn bitmap_outline(bitmap: &BitmapImage, area: Aabb) -> Fit {
    let image = &bitmap.image;
    let w = image.pixel_width as usize;
    let h = image.pixel_height as usize;
    if w == 0 || h == 0 || w.checked_mul(h).and_then(|n| n.checked_mul(4)) != Some(image.data.len())
    {
        return Fit::None;
    }
    let rect = &bitmap.rectangle;
    let half = rect.cuboid.half_extents;
    if half.min_element() <= 0. || rect.affine.matrix2.determinant().abs() < 1e-12 {
        return Fit::None;
    }
    let pixels = Vector2::new(w as f64, h as f64);
    let inverse = rect.affine.inverse();
    let corners = [
        area.mins,
        area.maxs,
        Vector2::new(area.mins.x, area.maxs.y),
        Vector2::new(area.maxs.x, area.mins.y),
    ];
    let corners =
        corners.map(|p| (inverse.transform_point2(p) / half + Vector2::ONE) * 0.5 * pixels);
    let lo = corners
        .iter()
        .copied()
        .fold(pixels, Vector2::min)
        .max(Vector2::ZERO);
    let hi = corners
        .iter()
        .copied()
        .fold(Vector2::ZERO, Vector2::max)
        .min(pixels);
    let size = area.maxs - area.mins;
    if size.min_element() <= 0. {
        return Fit::None;
    }
    let stride = ((hi - lo).max_element() / 1200.).ceil().max(1.) as usize;
    let mut cells = vec![None; 64 * 64];
    let mut dot_lo = Vector2::splat(f64::INFINITY);
    let mut dot_hi = Vector2::splat(f64::NEG_INFINITY);
    let mut dark = 0usize;
    for y in (lo.y as usize..hi.y.ceil() as usize).step_by(stride) {
        for x in (lo.x as usize..hi.x.ceil() as usize).step_by(stride) {
            let i = (y * w + x) * 4;
            let rgba = &image.data[i..i + 4];
            // Rnote stores premultiplied RGBA. Composite on the white paper before thresholding.
            let light =
                (77 * u32::from(rgba[0]) + 150 * u32::from(rgba[1]) + 29 * u32::from(rgba[2]))
                    / 256
                    + 255
                    - u32::from(rgba[3]);
            if light > 155 {
                continue;
            }
            let p = rect.affine.transform_point2(
                ((Vector2::new(x as f64 + 0.5, y as f64 + 0.5) / pixels) * 2. - Vector2::ONE)
                    * half,
            );
            let unit = (p - area.mins) / size;
            if (0.0..1.0).contains(&unit.x) && (0.0..1.0).contains(&unit.y) {
                cells[(unit.y * 64.) as usize * 64 + (unit.x * 64.) as usize] = Some(p.to_array());
                dot_lo = dot_lo.min(p);
                dot_hi = dot_hi.max(p);
                dark += 1;
            }
        }
    }
    // A dot can occupy one sampling cell inside a generous selection. Keep its actual
    // extent before binning, and require several source pixels in both dimensions.
    let span = dot_hi - dot_lo;
    if dark >= 3 && span.max_element() <= 6. && span.min_element() >= 0.6 * span.max_element() {
        return geometry_fit::framed_dot(dot_lo.to_array(), dot_hi.to_array());
    }
    geometry_fit::fit_outline(&cells.into_iter().flatten().collect::<Vec<_>>())
}

/// A proposed fit is bound to the exact objects used to produce it. A late
/// response can never replace ink that has since been modified or reopened.
#[derive(Clone, Debug)]
pub struct GeometryChoices {
    input: Vec<(StrokeKey, Arc<Stroke>)>,
    originals: Vec<StrokeKey>,
    figures: Vec<Figure>,
    style: Style,
}

impl GeometryChoices {
    pub fn figures(&self) -> &[Figure] {
        &self.figures
    }
}

impl Engine {
    pub fn take_classroom_geometry_choices(&mut self) -> Option<GeometryChoices> {
        match self.penholder.current_pen_mut() {
            Pen::Selector(selector) => selector.geometry_choices.take(),
            _ => None,
        }
    }

    pub fn apply_classroom_geometry_choice(
        &mut self,
        choices: GeometryChoices,
        index: usize,
    ) -> anyhow::Result<WidgetFlags> {
        let figure = choices
            .figures
            .into_iter()
            .nth(index)
            .ok_or_else(|| anyhow::anyhow!("未选择有效的候选图形"))?;
        anyhow::ensure!(
            choices.input.iter().all(|(key, original)| {
                self.store.trashed(*key) == Some(false)
                    && self
                        .store
                        .get_stroke_arc(*key)
                        .is_some_and(|stroke| Arc::ptr_eq(&stroke, original))
            }),
            "板书已变动，请重新框选"
        );
        let mut flags = WidgetFlags::default();
        commit(
            figure,
            &choices.originals,
            &choices.style,
            &mut self.store,
            &self.camera,
            &mut flags,
        )?;
        Ok(flags | self.current_pen_update_state())
    }
}

/// Commit a unique result immediately. Ambiguous results leave the source
/// untouched until the teacher chooses from the fitter's existing candidates.
pub(super) fn convert(
    area: Aabb,
    view: &mut EngineViewMut,
    flags: &mut WidgetFlags,
    pending: &mut Option<GeometryChoices>,
) -> Vec<StrokeKey> {
    let keys = view
        .store
        .strokes_hitboxes_contained_in_aabb(area, view.camera.viewport());
    // Reframing editable geometry, including a row of dashes, selects it as drawn.
    if !keys.is_empty()
        && keys
            .iter()
            .all(|&key| matches!(view.store.get_stroke_ref(key), Some(Stroke::ShapeStroke(_))))
    {
        return keys;
    }
    let mut ink = vec![];
    let mut originals = vec![];
    let mut lines = vec![];
    let mut has_other_shape = false;
    for &key in &keys {
        match view.store.get_stroke_ref(key) {
            Some(Stroke::BrushStroke(brush)) => {
                ink.push(
                    brush
                        .path
                        .clone()
                        .into_elements()
                        .into_iter()
                        .map(|e| e.pos.to_array())
                        .collect(),
                );
                originals.push(key);
            }
            Some(Stroke::ShapeStroke(shape)) => match &shape.shape {
                Shape::Line(line) => {
                    lines.push((key, [line.start.to_array(), line.end.to_array()]))
                }
                _ => has_other_shape = true,
            },
            _ => (),
        }
    }
    let (fit, inputs) = if originals.is_empty() {
        let bitmap = view
            .store
            .stroke_keys_as_rendered_intersecting_bounds(area)
            .into_iter()
            .rev()
            .find_map(|key| match view.store.get_stroke_ref(key)? {
                Stroke::BitmapImage(bitmap) => Some((bitmap_outline(bitmap, area), vec![key])),
                _ => None,
            });
        bitmap.unwrap_or_default()
    } else {
        let brush_count = ink.len();
        for (key, ends) in lines {
            ink.push(ends.to_vec());
            originals.push(key);
        }
        let (mut fit, mut outline) = geometry_fit::recognize_ink_selection(&ink);
        if ink.len() > brush_count
            && !matches!(fit, Fit::Certain(Figure::DashedLine(_)))
            && outline
                .as_ref()
                .is_none_or(|perimeter| perimeter.iter().any(|&i| i >= brush_count))
        {
            // Only use a previously straightened line as a guide or a dash.
            // An unrelated native line must not change how other ink is fitted.
            originals.truncate(brush_count);
            (fit, outline) = geometry_fit::recognize_ink_selection(&ink[..brush_count]);
        }
        if has_other_shape && matches!(fit, Fit::Certain(Figure::DashedLine(_))) {
            // Selecting a finished triangle and its altitude selects the diagram.
            // The teacher can straighten just the altitude with a narrower frame.
            return keys;
        }
        let inputs = originals.clone();
        if let Some(outline) = outline {
            originals = outline.into_iter().map(|i| inputs[i]).collect();
        }
        (fit, inputs)
    };
    // A guide drawn first may have a different color or width from the outline.
    let style = originals
        .first()
        .and_then(|&key| match view.store.get_stroke_ref(key) {
            Some(Stroke::BrushStroke(brush)) => Some(brush.style.clone()),
            _ => None,
        })
        .unwrap_or_default();
    match fit {
        Fit::Certain(figure) => {
            commit(figure, &originals, &style, view.store, view.camera, flags).unwrap_or_default()
        }
        Fit::Candidates(figures) => {
            let input = inputs
                .into_iter()
                .filter_map(|key| Some((key, view.store.get_stroke_arc(key)?)))
                .collect();
            *pending = Some(GeometryChoices {
                input,
                originals,
                figures,
                style,
            });
            vec![]
        }
        Fit::None => {
            *pending = Some(GeometryChoices {
                input: Vec::new(),
                originals: Vec::new(),
                figures: Vec::new(),
                style,
            });
            vec![]
        }
    }
}

fn commit(
    figure: Figure,
    originals: &[StrokeKey],
    style: &Style,
    store: &mut StrokeStore,
    camera: &Camera,
    flags: &mut WidgetFlags,
) -> anyhow::Result<Vec<StrokeKey>> {
    let strokes = figure_strokes(figure, style, originals, store)?;
    store.set_trashed_keys(originals, true);
    let keys = strokes
        .into_iter()
        .map(|stroke| {
            let key = store.insert_stroke(stroke, None);
            store.set_selected(key, true);
            store.regenerate_rendering_for_stroke(key, camera.viewport(), camera.image_scale());
            key
        })
        .collect();
    *flags |= store.record(Instant::now());
    flags.store_modified = true;
    flags.deselect_color_setters = true;
    Ok(keys)
}

fn figure_strokes(
    figure: Figure,
    style: &Style,
    originals: &[StrokeKey],
    store: &StrokeStore,
) -> anyhow::Result<Vec<Stroke>> {
    let (kind, pts, angle, variant) = match figure {
        Figure::School { kind, pts, variant } => (kind, pts, 0., variant),
        Figure::Line(v) => ("line", v.to_vec(), 0., 0),
        Figure::DashedLine(dashes) => {
            // Each lifted mark keeps its own pen settings, including when a
            // teacher changes color or width partway along the guide.
            return Ok(dashes
                .into_iter()
                .enumerate()
                .map(|(i, dash)| {
                    let style = match originals.get(i).and_then(|&key| store.get_stroke_ref(key)) {
                        Some(Stroke::BrushStroke(brush)) => &brush.style,
                        Some(Stroke::ShapeStroke(shape)) => &shape.style,
                        _ => style,
                    };
                    let [start, end] = dash.map(Vector2::from_array);
                    let line = Shape::Line(rnote_compose::shapes::Line::new(start, end));
                    Stroke::ShapeStroke(ShapeStroke::new(line, style.clone()))
                })
                .collect());
        }
        Figure::Rectangle(v) => ("rect", v.to_vec(), 0., 0),
        Figure::Triangle(v) => ("triangle", v.to_vec(), 0., 0),
        Figure::Oval {
            center,
            radii,
            angle,
        } => (
            "ellipse",
            vec![center, [center[0] + radii[0], center[1] + radii[1]]],
            angle,
            0,
        ),
        Figure::Contour(path) => {
            return Ok(vec![Stroke::VectorImage(contour_image(&path, style)?)]);
        }
    };
    let pts: Vec<_> = pts.into_iter().map(Vector2::from_array).collect();
    Ok(
        crate::classroom_document::component_shapes(kind, &pts, angle, variant)?
            .into_iter()
            .map(|shape| Stroke::ShapeStroke(ShapeStroke::new(shape, style.clone())))
            .collect(),
    )
}

/// A single vector path keeps the connected outline together after a board is saved.
fn contour_image(path: &kurbo::BezPath, style: &Style) -> anyhow::Result<VectorImage> {
    use kurbo::Shape as _;

    let width = style.stroke_width();
    let bounds = path.bounding_box().inflate(width, width);
    let color = style
        .stroke_color()
        .unwrap_or(rnote_compose::Color::TRANSPARENT);
    let svg = svg::Document::new()
        .set("width", bounds.width())
        .set("height", bounds.height())
        .set(
            "viewBox",
            (bounds.x0, bounds.y0, bounds.width(), bounds.height()),
        )
        .add(
            svg::node::element::Path::new()
                .set("d", path.to_svg())
                .set("fill", "none")
                .set("stroke", color.to_css_color_attr())
                .set("stroke-width", width)
                .set("stroke-linejoin", "round"),
        );
    VectorImage::from_svg_str(
        &svg.to_string(),
        Vector2::new(bounds.x0, bounds.y0),
        ImageSizeOption::RespectOriginalSize,
    )
}

/// Existing native shapes use the same handles after a save and reopen.
pub(super) fn handles(store: &StrokeStore, keys: &[StrokeKey]) -> Vec<Vector2> {
    if let [key] = keys
        && let Some(Stroke::ShapeStroke(s)) = store.get_stroke_ref(*key)
    {
        match &s.shape {
            Shape::Line(l) => return vec![l.start, l.end],
            Shape::Rectangle(r) => {
                return r.outline_lines().iter().map(|line| line.start).collect();
            }
            Shape::Polygon(p) if p.path.len() == 2 => return vec![p.start, p.path[0], p.path[1]],
            Shape::Ellipse(e) => {
                let mut points = vec![e.affine.transform_point2(Vector2::new(e.radii.x, 0.))];
                if e.radii.x != e.radii.y {
                    points.push(e.affine.transform_point2(Vector2::new(0., e.radii.y)));
                }
                return points;
            }
            _ => {}
        }
    }
    vec![]
}

pub(super) fn drag_handle(view: &mut EngineViewMut, key: StrokeKey, handle: usize, pos: Vector2) {
    let lock_ratio = view
        .config
        .pens_config
        .selector_config
        .resize_lock_aspectratio;
    let uniform_resize = if lock_ratio {
        let vertices = handles(view.store, &[key]);
        if vertices.len() > 2
            && let Some(vertex) = vertices.get(handle)
        {
            let anchor = vertices[(handle + vertices.len() / 2) % vertices.len()];
            let scale = pos.distance(anchor) / vertex.distance(anchor).max(0.01);
            Some((anchor, scale.max(0.05)))
        } else {
            None
        }
    } else {
        None
    };
    if let Some(Stroke::ShapeStroke(s)) = view.store.get_stroke_mut(key) {
        if let Some((anchor, scale)) = uniform_resize {
            s.shape.translate(-anchor);
            s.shape.scale(Vector2::splat(scale));
            s.shape.translate(anchor);
        } else {
            match &mut s.shape {
                Shape::Line(l) if handle < 2 => {
                    if handle == 0 {
                        l.start = pos;
                    } else {
                        l.end = pos;
                    }
                }
                Shape::Rectangle(r) if handle < 4 => {
                    let other = r.outline_lines()[(handle + 2) % 4].start;
                    let local = r.affine.inverse();
                    r.cuboid.half_extents =
                        ((local.transform_point2(pos) - local.transform_point2(other)).abs() * 0.5)
                            .max(Vector2::splat(1.));
                    r.affine.translation = (pos + other) * 0.5;
                }
                Shape::Polygon(p) if p.path.len() == 2 => match handle {
                    0 => p.start = pos,
                    1 | 2 => p.path[handle - 1] = pos,
                    _ => return,
                },
                Shape::Ellipse(e) if handle < 2 => {
                    let local = e.affine.inverse().transform_point2(pos);
                    if e.radii.x == e.radii.y {
                        e.radii = Vector2::splat(local.length().max(1.));
                    } else if lock_ratio {
                        e.radii *= local[handle].abs().max(1.) / e.radii[handle];
                    } else {
                        e.radii[handle] = local[handle].abs().max(1.);
                    }
                }
                _ => return,
            }
        }
        view.store.update_geometry_for_stroke(key);
        view.store.regenerate_rendering_for_stroke(
            key,
            view.camera.viewport(),
            view.camera.image_scale(),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        Engine,
        engine::EngineSnapshot,
        strokes::{BrushStroke, resize::ImageSizeOption},
    };
    use futures::executor::block_on;
    use rnote_compose::{
        ext::AabbExt,
        penpath::{Element, PenPath},
    };

    fn drag(engine: &mut Engine, start: Vector2, end: Vector2) {
        use rnote_compose::penevent::PenEvent;
        for event in [
            PenEvent::Down {
                element: Element::new(start, 0.7),
                modifier_keys: Default::default(),
            },
            PenEvent::Down {
                element: Element::new(end, 0.7),
                modifier_keys: Default::default(),
            },
            PenEvent::Up {
                element: Element::new(end, 0.),
                modifier_keys: Default::default(),
            },
        ] {
            let _ = engine.handle_pen_event(event, None, Instant::now());
        }
    }

    fn select_figure(engine: &mut Engine, area: Aabb) -> Vec<StrokeKey> {
        let _ = engine.deselect_all_strokes();
        engine.config.write().pens_config.selector_config.style =
            crate::pens::pensconfig::selectorconfig::SelectorStyle::Geometry;
        drag(engine, area.mins, area.maxs);
        engine.store.selection_keys_as_rendered()
    }

    fn frame() -> Aabb {
        Aabb::new_positive(Vector2::new(8., 8.), Vector2::new(180., 160.))
    }

    fn draw_ink(engine: &mut Engine, points: &[[f64; 2]], style: &Style) -> StrokeKey {
        let path = PenPath::try_from_elements(
            points
                .iter()
                .map(|&p| Element::new(Vector2::from_array(p), 0.6)),
        )
        .unwrap();
        engine.store.insert_stroke(
            Stroke::BrushStroke(BrushStroke::from_penpath(path, style.clone())),
            None,
        )
    }

    #[cfg(windows)]
    #[test]
    fn classroom_grid_selection_draws_and_moves_the_visible_handles() {
        use crate::{DrawableOnDoc, Image, engine::EngineView, pens::PenStyle};

        let mut engine = Engine::default();
        engine.camera = engine.camera.with_offset(Vector2::ZERO);
        let _ = engine.change_pen_style(PenStyle::Selector);
        let _ = engine
            .insert_classroom_component("grid", Vector2::new(135., 135.), 130.)
            .unwrap();
        let keys = engine.store.selection_keys_as_rendered();
        assert!(keys.len() > 1);
        let Some(bounds) = engine.store.bounds_for_strokes(&keys) else {
            panic!("the inserted grid must have bounds");
        };
        let Pen::Selector(selector) = engine.penholder.current_pen_mut() else {
            panic!("the selected grid uses the selector");
        };
        let selector = selector.clone();
        let image = {
            let view = EngineView {
                tasks_tx: engine.engine_tasks_tx(),
                config: &engine.config.read(),
                document: &engine.document,
                store: &engine.store,
                camera: &engine.camera,
                animation: &engine.animation,
            };
            let area = Aabb::new_positive(Vector2::ZERO, Vector2::splat(300.));
            Image::gen_with_piet(|cx| selector.draw_on_doc(cx, &view), area, 1.).unwrap()
        };
        let pixels = image.data.as_ref();
        assert!(
            pixels
                .chunks_exact(4)
                .any(|p| p[3] > 180 && p[1] > p[2] && p[2] > p[0]),
            "grid selection must paint the same green as individual figures"
        );
        assert!(
            !pixels
                .chunks_exact(4)
                .any(|p| p[3] > 70 && p[2] > p[1].saturating_add(20)),
            "grid selection must avoid the blue native highlight"
        );
        drag(
            &mut engine,
            bounds.maxs,
            bounds.maxs + Vector2::new(40., 35.),
        );
        let grown = engine.store.bounds_for_strokes(&keys).unwrap();
        assert!(grown.extents().x > bounds.extents().x + 20.);
        assert!(grown.mins.distance(bounds.mins) < 1.);
        let center = grown.center();
        let grip = Vector2::new(center.x, grown.maxs.y + 28.);
        drag(
            &mut engine,
            grip,
            center + Vector2::new(-(grip.y - center.y), 0.),
        );
        let rotated = engine.store.bounds_for_strokes(&keys).unwrap();
        assert!(rotated.extents().x < grown.extents().x);
        assert!(rotated.extents().y > grown.extents().y);
    }

    #[test]
    fn geometry_marquee_has_the_classroom_tint_and_dashed_outline() {
        use crate::pens::pensconfig::selectorconfig::SelectorStyle;
        use crate::pens::selector::{Selector, SelectorState};
        use crate::{DrawableOnDoc, Image, engine::EngineView};

        let engine = Engine::default();
        engine.config.write().pens_config.selector_config.style = SelectorStyle::Geometry;
        let selector = Selector {
            state: SelectorState::Selecting {
                path: vec![
                    Element::new(Vector2::new(20., 20.), 1.),
                    Element::new(Vector2::new(100., 90.), 1.),
                ],
            },
            ..Default::default()
        };
        let area = Aabb::new_positive(Vector2::ZERO, Vector2::splat(120.));
        let view = EngineView {
            tasks_tx: engine.engine_tasks_tx(),
            config: &engine.config.read(),
            document: &engine.document,
            store: &engine.store,
            camera: &engine.camera,
            animation: &engine.animation,
        };
        let image = Image::gen_with_piet(|cx| selector.draw_on_doc(cx, &view), area, 1.).unwrap();
        let pixel = |x: usize, y: usize| {
            let offset = (y * image.pixel_width as usize + x) * 4;
            &image.data.as_ref()[offset..offset + 4]
        };
        let tint = pixel(50, 40);
        assert_eq!(tint[3], 26, "the temporary frame keeps the ink visible");
        assert!(tint[1] > tint[2] && tint[2] > tint[0]);
        assert!((30..90).any(|x| pixel(x, 20)[3] < 70));
        assert!((30..90).any(|x| pixel(x, 20)[3] > 150 && pixel(x, 20)[1] > pixel(x, 20)[2]));
    }

    #[test]
    fn textured_ink_fits_a_visible_triangle_with_the_same_color_and_width() {
        use crate::{Drawable, Image};
        use rnote_compose::{Color, shapes::Shapeable, style::textured::TexturedOptions};

        let mut engine = Engine::default();
        engine.camera = engine.camera.with_offset(Vector2::ZERO);
        let a = Vector2::new(25., 125.);
        let b = Vector2::new(79., 22.);
        let c = Vector2::new(145., 126.);
        let color = Color::new(0.18, 0.33, 0.62, 0.72);
        let width = 4.;
        let ink_style = Style::Textured(TexturedOptions {
            stroke_color: Some(color),
            stroke_width: width,
            ..Default::default()
        });
        for (start, end) in [(a, b), (c, b), (a, c)] {
            let path =
                PenPath::try_from_elements([Element::new(start, 0.6), Element::new(end, 0.6)])
                    .unwrap();
            engine.store.insert_stroke(
                Stroke::BrushStroke(BrushStroke::from_penpath(path, ink_style.clone())),
                None,
            );
        }
        let _ = engine.record(Instant::now());
        let keys = select_figure(&mut engine, frame());
        assert_eq!(keys.len(), 1);
        let Some(Stroke::ShapeStroke(shape)) = engine.store.get_stroke_ref(keys[0]) else {
            panic!("the fitted triangle must be a native editable shape");
        };
        let raster = Image::gen_with_piet(|cx| shape.draw(cx, 1.), shape.bounds(), 1.).unwrap();
        assert!(raster.data.as_ref().chunks_exact(4).any(|px| px[3] > 0));
        assert_eq!(shape.style.stroke_color(), Some(color));
        assert_eq!(shape.style.stroke_width(), width);
        let _ = engine.undo(Instant::now());
        assert_eq!(engine.store.stroke_keys_as_rendered().len(), 3);
    }

    #[test]
    fn framing_handwritten_dashes_keeps_visible_gaps_and_each_pen_style() {
        use rnote_compose::Color;

        let mut engine = Engine::default();
        engine.camera = engine.camera.with_offset(Vector2::ZERO);
        // Separate pen lifts, with the third dash drawn backwards and out of order.
        let strokes = [
            [[20., 60.], [33., 61.], [45., 60.]],
            [[52., 61.], [68., 59.], [80., 60.]],
            [[156., 60.], [142., 62.], [129., 61.]],
            [[89., 60.], [103., 58.], [120., 60.]],
        ];
        let mut styles = Vec::new();
        for (i, stroke) in strokes.iter().enumerate() {
            let mut style = Style::default();
            style.set_stroke_width(2. + i as f64);
            style.set_stroke_color(if i == 2 { Color::RED } else { Color::BLACK });
            draw_ink(&mut engine, stroke, &style);
            styles.push(style);
        }
        let _ = engine.record(Instant::now());
        let before = engine.store.stroke_keys_as_rendered();
        let keys = select_figure(&mut engine, frame());
        assert_eq!(keys.len(), 4, "four disjoint dashes must remain visible");
        let verify = |engine: &Engine, keys: &[StrokeKey]| {
            let mut levels = Vec::new();
            for ((&key, original), style) in keys.iter().zip(&strokes).zip(&styles) {
                let Some(Stroke::ShapeStroke(shape)) = engine.store.get_stroke_ref(key) else {
                    panic!("a straightened dash should remain editable");
                };
                let Shape::Line(line) = &shape.shape else {
                    panic!("expected a line segment")
                };
                let ends = [line.start, line.end];
                for p in [original[0], original[2]] {
                    assert!(
                        ends.iter().any(|q| (p[0] - q.x).abs() < 1.),
                        "original gap moved"
                    );
                }
                levels.extend(ends.map(|p| p.y));
                assert_eq!(shape.style.stroke_width(), style.stroke_width());
                assert_eq!(shape.style.stroke_color(), style.stroke_color());
            }
            assert!(levels.iter().all(|y| (y - levels[0]).abs() < 0.01));
        };
        verify(&engine, &keys);
        let _ = engine.undo(Instant::now());
        assert_eq!(engine.store.stroke_keys_as_rendered(), before);
        let _ = engine.redo(Instant::now());
        assert_eq!(engine.store.stroke_keys_as_rendered(), keys);
        let data = block_on(engine.save_as_rnote_bytes("虚线.olabn".into()))
            .unwrap()
            .unwrap();
        let mut reopened = Engine::default();
        let _ =
            reopened.load_snapshot(block_on(EngineSnapshot::load_from_rnote_bytes(data)).unwrap());
        let saved = reopened.store.stroke_keys_as_rendered();
        assert_eq!(saved.len(), keys.len());
        verify(&reopened, &saved);
    }

    #[test]
    fn framing_a_triangle_preserves_the_drawn_dashes_and_undoes_the_outline_together() {
        check_triangle_with_guides(
            &[
                vec![[20., 95.], [60., 68.], [105., 34.]],
                vec![[105., 34.], [143., 64.], [169., 96.]],
                vec![[20., 95.], [100., 94.], [168., 95.]],
            ],
            &[
                vec![[105., 36.], [105., 42.]],
                vec![[105., 50.], [106., 60.]],
                vec![[105., 68.], [105., 79.]],
                vec![[105., 87.], [105., 94.]],
            ],
            frame(),
        );
    }

    #[test]
    fn framing_the_reported_bowed_triangle_keeps_all_seven_dashes() {
        let (sides, guides) = geometry_fit::tests::reported_bowed_triangle();
        let area = Aabb::new_positive(Vector2::new(35., 20.), Vector2::new(712., 320.));
        check_triangle_with_guides(&sides, &guides, area);
    }

    #[test]
    fn framing_just_the_altitude_and_the_whole_triangle_works_in_either_order() {
        let (sides, guides) = geometry_fit::tests::reported_bowed_triangle();
        let narrow = Aabb::new_positive(Vector2::new(310., 35.), Vector2::new(345., 305.));
        let whole = Aabb::new_positive(Vector2::new(35., 20.), Vector2::new(712., 320.));
        for dashes_first in [true, false] {
            let mut engine = Engine::default();
            engine.camera = engine.camera.with_offset(Vector2::ZERO);
            let guides: Vec<_> = guides
                .iter()
                .map(|s| draw_ink(&mut engine, s, &Style::default()))
                .collect();
            let sides: Vec<_> = sides
                .iter()
                .map(|s| draw_ink(&mut engine, s, &Style::default()))
                .collect();
            let _ = engine.record(Instant::now());
            let (mut dashes, mut triangle) = (vec![], None);
            for area in if dashes_first {
                [narrow, whole]
            } else {
                [whole, narrow]
            } {
                let selected = select_figure(&mut engine, area);
                if area == narrow {
                    assert_eq!(
                        selected.len(),
                        7,
                        "only the altitude should be straightened"
                    );
                    let mut column = None;
                    for &key in &selected {
                        let Some(Stroke::ShapeStroke(s)) = engine.store.get_stroke_ref(key) else {
                            panic!("missing dash")
                        };
                        let Shape::Line(line) = &s.shape else {
                            panic!("missing straight dash")
                        };
                        let x = *column.get_or_insert(line.start.x);
                        assert!((line.start.x - x).abs() < 1e-6 && (line.end.x - x).abs() < 1e-6);
                    }
                    if triangle.is_none() {
                        assert!(
                            sides
                                .iter()
                                .all(|k| engine.store.stroke_keys_as_rendered().contains(k))
                        );
                    }
                    assert_eq!(
                        select_figure(&mut engine, narrow),
                        selected,
                        "a second frame should select the same dashes"
                    );
                    dashes = selected;
                } else {
                    assert!(
                        matches!(selected.as_slice(), [key] if matches!(engine.store.get_stroke_ref(*key),
                        Some(Stroke::ShapeStroke(s)) if matches!(&s.shape, Shape::Polygon(p) if p.path.len() == 2))),
                        "expected a direct triangle conversion"
                    );
                    triangle = Some(selected[0]);
                    if dashes.is_empty() {
                        let before = engine.store.stroke_keys_as_rendered();
                        assert!(guides.iter().all(|k| before.contains(k)));
                        let _ = select_figure(&mut engine, whole);
                        assert_eq!(
                            engine.store.stroke_keys_as_rendered(),
                            before,
                            "framing the whole native triangle must leave its guide alone"
                        );
                    }
                }
            }
            let rendered = engine.store.stroke_keys_as_rendered();
            assert_eq!(rendered.len(), 8);
            assert!(
                rendered.contains(&triangle.unwrap())
                    && dashes.iter().all(|k| rendered.contains(k))
            );
        }
    }

    fn check_triangle_with_guides(sides: &[Vec<[f64; 2]>], guides: &[Vec<[f64; 2]>], area: Aabb) {
        use rnote_compose::{Color, style::textured::TexturedOptions};

        let mut engine = Engine::default();
        engine.camera = engine.camera.with_offset(Vector2::ZERO);
        let guide_style = Style::Textured(TexturedOptions {
            stroke_color: Some(Color::new(0.18, 0.33, 0.62, 0.72)),
            ..Default::default()
        });
        let outline_style = Style::default();
        // The guide can be drawn first and touch both the apex and the base.
        let guide_keys: Vec<_> = guides
            .iter()
            .map(|s| draw_ink(&mut engine, s, &guide_style))
            .collect();
        for side in sides {
            draw_ink(&mut engine, side, &outline_style);
        }
        let original_guides: Vec<_> = guide_keys
            .iter()
            .map(|&key| engine.store.get_stroke_arc(key).unwrap())
            .collect();
        let _ = engine.record(Instant::now());
        let before = engine.store.stroke_keys_as_rendered();
        let keys = select_figure(&mut engine, area);
        let &[triangle] = keys.as_slice() else {
            panic!("expected a direct triangle conversion: {keys:?}")
        };
        let Some(Stroke::ShapeStroke(shape)) = engine.store.get_stroke_ref(triangle) else {
            panic!("expected an editable outline")
        };
        assert!(matches!(&shape.shape, Shape::Polygon(p) if p.path.len() == 2));
        let rendered = engine.store.stroke_keys_as_rendered();
        assert_eq!(rendered.len(), guides.len() + 1);
        for (key, original) in guide_keys.iter().zip(&original_guides) {
            assert!(rendered.contains(key));
            assert!(Arc::ptr_eq(
                &engine.store.get_stroke_arc(*key).unwrap(),
                original
            ));
        }
        assert_eq!(shape.style.stroke_color(), outline_style.stroke_color());
        let _ = engine.undo(Instant::now());
        assert_eq!(engine.store.stroke_keys_as_rendered(), before);
        let _ = engine.redo(Instant::now());
        assert_eq!(engine.store.stroke_keys_as_rendered(), rendered);
    }

    #[test]
    fn framing_a_bowed_funnel_offers_an_editable_shape_and_can_be_undone() {
        let mut engine = Engine::default();
        engine.camera = engine.camera.with_offset(Vector2::ZERO);
        let outline = [
            [66., 67.],
            [160., 71.],
            [249., 72.],
            [201., 104.],
            [145., 163.],
            [89., 239.],
            [63., 300.],
            [31., 383.],
            [32., 379.],
            [181., 381.],
            [239., 379.],
            [241., 352.],
            [235., 322.],
            [220., 280.],
            [188., 232.],
            [145., 163.],
            [79., 90.],
            [66., 60.],
        ];
        let path = PenPath::try_from_elements(outline.map(|point| {
            Element::new(Vector2::from_array(point) * 0.36 + Vector2::splat(12.), 0.6)
        }))
        .unwrap();
        let ink = engine.store.insert_stroke(
            Stroke::BrushStroke(BrushStroke::from_penpath(path, Style::default())),
            None,
        );
        let _ = engine.record(Instant::now());
        let _ = select_figure(&mut engine, frame());
        let choices = engine
            .take_classroom_geometry_choices()
            .expect("funnel choice");
        let index = choices
            .figures()
            .iter()
            .position(|figure| matches!(figure, Figure::School { kind: "funnel", .. }))
            .expect("the crossed outline should offer a funnel");
        assert_eq!(engine.store.stroke_keys_as_rendered(), vec![ink]);
        let _ = engine
            .apply_classroom_geometry_choice(choices, index)
            .unwrap();
        let keys = engine.store.stroke_keys_as_rendered();
        assert_eq!(keys.len(), 1);
        assert!(matches!(
            engine.store.get_stroke_ref(keys[0]),
            Some(Stroke::ShapeStroke(shape)) if matches!(&shape.shape, Shape::Polygon(p) if p.path.len() == 3)
        ));
        let _ = engine.undo(Instant::now());
        assert_eq!(engine.store.stroke_keys_as_rendered(), vec![ink]);
    }

    #[cfg(windows)]
    #[test]
    fn applying_an_irregular_outline_preserves_the_pen_style_and_reopens_as_one_vector() {
        use crate::{Drawable, Image};
        use rnote_compose::{Color, shapes::Shapeable, style::smooth::SmoothOptions};

        let mut engine = Engine::default();
        engine.camera = engine.camera.with_offset(Vector2::ZERO);
        let points = geometry_fit::tests::reported_irregular_contour();
        let path = PenPath::try_from_elements(points.into_iter().map(|point| {
            Element::new(Vector2::from_array(point) * 0.28 + Vector2::splat(12.), 0.6)
        }))
        .unwrap();
        let style = Style::Smooth(SmoothOptions {
            stroke_color: Some(Color::new(0.18, 0.33, 0.62, 0.72)),
            stroke_width: 4.,
            ..Default::default()
        });
        let ink = engine.store.insert_stroke(
            Stroke::BrushStroke(BrushStroke::from_penpath(path, style)),
            None,
        );
        let _ = engine.record(Instant::now());

        assert!(select_figure(&mut engine, frame()).is_empty());
        let choices = engine.take_classroom_geometry_choices().unwrap();
        assert!(matches!(choices.figures(), [Figure::Contour(_)]));
        assert_eq!(engine.store.stroke_keys_as_rendered(), vec![ink]);
        let _ = engine.apply_classroom_geometry_choice(choices, 0).unwrap();
        let keys = engine.store.stroke_keys_as_rendered();
        assert_eq!(keys.len(), 1);
        assert_eq!(engine.store.selection_keys_as_rendered(), keys);
        let _ = engine.undo(Instant::now());
        assert_eq!(engine.store.stroke_keys_as_rendered(), vec![ink]);
        let _ = engine.redo(Instant::now());
        assert_eq!(engine.store.stroke_keys_as_rendered(), keys);

        let data = block_on(engine.save_as_rnote_bytes("规整轮廓.rnote".into()))
            .unwrap()
            .unwrap();
        let mut reopened = Engine::default();
        let _ =
            reopened.load_snapshot(block_on(EngineSnapshot::load_from_rnote_bytes(data)).unwrap());
        let keys = reopened.store.stroke_keys_as_rendered();
        assert_eq!(keys.len(), 1);
        let Some(Stroke::VectorImage(outline)) = reopened.store.get_stroke_ref(keys[0]) else {
            panic!("the fitted outline must reopen as a single vector stroke");
        };
        let raster = Image::gen_with_piet(|cx| outline.draw(cx, 1.), outline.bounds(), 1.).unwrap();
        let mut pixels = raster.data.as_ref().chunks_exact(4);
        assert!(
            pixels
                .clone()
                .any(|p| p[3] >= 170 && p[3] <= 188 && p[2] > p[1])
        );
        assert!(pixels.all(|p| p[3] <= 188));
    }

    #[test]
    fn ambiguous_native_frame_offers_choices_before_replacing_ink() {
        let mut engine = Engine::default();
        engine.camera = engine.camera.with_offset(Vector2::ZERO);
        let path = PenPath::try_from_elements((0..=128).map(|n| {
            let a = std::f64::consts::TAU * f64::from(n) / 128.;
            let (sin, cos) = a.sin_cos();
            let xy = Vector2::new(100. * cos, 89. * sin);
            let (tilt_sin, tilt_cos) = 0.28_f64.sin_cos();
            Element::new(
                Vector2::new(
                    400. + xy.x * tilt_cos - xy.y * tilt_sin,
                    220. + xy.x * tilt_sin + xy.y * tilt_cos,
                ),
                0.6,
            )
        }))
        .unwrap();
        let ink = engine.store.insert_stroke(
            Stroke::BrushStroke(BrushStroke::from_penpath(path, Style::default())),
            None,
        );
        let _ = engine.record(Instant::now());
        let area = Aabb::new_positive(Vector2::new(270., 100.), Vector2::new(530., 340.));
        assert!(select_figure(&mut engine, area).is_empty());
        assert_eq!(engine.store.stroke_keys_as_rendered(), vec![ink]);
        let choices = engine
            .take_classroom_geometry_choices()
            .expect("native candidates");
        let circle = choices
            .figures()
            .iter()
            .position(|figure| matches!(figure, Figure::Oval { radii, .. } if radii[0] == radii[1]))
            .expect("circle candidate");
        let _ = engine
            .apply_classroom_geometry_choice(choices, circle)
            .unwrap();
        let keys = engine.store.stroke_keys_as_rendered();
        assert_eq!(keys.len(), 1);
        assert!(
            matches!(engine.store.get_stroke_ref(keys[0]), Some(Stroke::ShapeStroke(s))
            if matches!(&s.shape, Shape::Ellipse(e) if e.radii.x == e.radii.y))
        );
        let _ = engine.undo(Instant::now());
        assert_eq!(engine.store.stroke_keys_as_rendered(), vec![ink]);
    }

    #[test]
    fn three_brush_strokes_undo_together_and_the_native_triangle_reopens_with_editable_vertices() {
        let mut engine = Engine::default();
        engine.camera = engine.camera.with_offset(Vector2::ZERO);
        let a = Vector2::new(25., 125.);
        let b = Vector2::new(79., 22.);
        let c = Vector2::new(145., 126.);
        for (start, end) in [(a, b), (c, b), (a, c)] {
            let path =
                PenPath::try_from_elements([Element::new(start, 0.6), Element::new(end, 0.6)])
                    .unwrap();
            engine.store.insert_stroke(
                Stroke::BrushStroke(BrushStroke::from_penpath(path, Style::default())),
                None,
            );
        }
        let _ = engine.record(Instant::now());
        let keys = select_figure(&mut engine, frame());
        assert_eq!(keys.len(), 1);
        assert_eq!(engine.store.stroke_keys_as_rendered().len(), 1);
        let _ = engine.undo(Instant::now());
        assert_eq!(engine.store.stroke_keys_as_rendered().len(), 3);
        let _ = engine.redo(Instant::now());
        assert_eq!(engine.store.stroke_keys_as_rendered().len(), 1);
        let data = block_on(engine.save_as_rnote_bytes("几何题.rnote".into()))
            .unwrap()
            .unwrap();
        let mut reopened = Engine::default();
        let _ =
            reopened.load_snapshot(block_on(EngineSnapshot::load_from_rnote_bytes(data)).unwrap());
        let keys = reopened.store.stroke_keys_as_rendered();
        let old = handles(&reopened.store, &keys);
        assert_eq!(old.len(), 3);
        let new_pos = Vector2::new(43., 111.);
        assert_eq!(select_figure(&mut reopened, frame()), keys);
        #[cfg(windows)]
        {
            // The Windows classroom returns to the regular selection tool after fitting.
            reopened.config.write().pens_config.selector_config.style =
                crate::pens::pensconfig::selectorconfig::SelectorStyle::Rectangle;
        }
        drag(&mut reopened, old[0], new_pos);
        assert_eq!(
            handles(&reopened.store, &keys),
            vec![new_pos, old[1], old[2]]
        );
        #[cfg(windows)]
        {
            let bounds = reopened.store.bounds_for_strokes(&keys).unwrap();
            let center = bounds.center();
            let handle = Vector2::new(center.x, bounds.maxs.y + 28.);
            let delta = handle - center;
            drag(
                &mut reopened,
                handle,
                center + Vector2::new(-delta.y, delta.x),
            );
            let rotated = handles(&reopened.store, &keys);
            for (point, before) in rotated.iter().zip([new_pos, old[1], old[2]]) {
                let point_from_center = before - center;
                assert!(
                    point
                        .distance(center + Vector2::new(-point_from_center.y, point_from_center.x))
                        < 1e-6,
                    "dragging the visible handle below the figure rotates its vertices"
                );
            }
            reopened
                .config
                .write()
                .pens_config
                .selector_config
                .resize_lock_aspectratio = true;
            let anchor = rotated[1];
            drag(
                &mut reopened,
                rotated[0],
                anchor + (rotated[0] - anchor) * 1.25,
            );
            for (point, before) in handles(&reopened.store, &keys).iter().zip(rotated) {
                assert!(
                    point.distance(anchor + (before - anchor) * 1.25) < 1e-6,
                    "lock aspect ratio must scale all vertices from the fixed corner"
                );
            }
        }
    }

    #[test]
    fn school_catalog_diagrams_are_recognized_from_cropped_png_pixels() {
        use image::{ImageBuffer, ImageFormat, Rgba};
        let mut misses = Vec::new();
        for t in geometry_fit::school::CATALOG.iter() {
            let w = if t.key == "point" {
                3.
            } else {
                184. * t.aspect.min(1.)
            };
            let h = w / t.aspect;
            let mut raster = ImageBuffer::from_pixel(240, 240, Rgba::<u8>([255, 255, 255, 255]));
            for line in &t.variants[0] {
                for edge in line.windows(2) {
                    let a = [22. + edge[0][0] * w, 25. + edge[0][1] * h];
                    let b = [22. + edge[1][0] * w, 25. + edge[1][1] * h];
                    let n = ((b[0] - a[0]).hypot(b[1] - a[1]) * 2.).ceil().max(1.) as usize;
                    for i in 0..=n {
                        let k = i as f64 / n as f64;
                        let x = (a[0] + (b[0] - a[0]) * k).round() as u32;
                        let y = (a[1] + (b[1] - a[1]) * k).round() as u32;
                        for dx in 0..2 {
                            for dy in 0..2 {
                                raster.put_pixel(x + dx, y + dy, Rgba([22, 44, 34, 255]));
                            }
                        }
                    }
                }
            }
            let mut bytes = std::io::Cursor::new(Vec::new());
            raster.write_to(&mut bytes, ImageFormat::Png).unwrap();
            let bmp = BitmapImage::from_image_bytes(
                bytes.get_ref(),
                Vector2::ZERO,
                ImageSizeOption::ImposeSize(Vector2::splat(240.)),
            )
            .unwrap();
            let fit = bitmap_outline(
                &bmp,
                Aabb::new_positive(Vector2::new(15., 18.), Vector2::new(31. + w, 34. + h)),
            );
            let found = |f: &Figure| matches!(f,Figure::School{kind,..} if *kind==t.key);
            let ok = match &fit {
                Fit::Certain(f) => found(f),
                Fit::Candidates(v) => v.iter().any(found),
                Fit::None => false,
            };
            if !ok {
                misses.push(format!("{}: {fit:?}", t.key))
            }
        }
        assert!(misses.is_empty(), "{}", misses.join("\n"));
    }

    #[test]
    fn a_local_crop_of_a_scaled_png_leaves_the_source_intact_after_converting_and_undoing() {
        use image::{ImageBuffer, ImageFormat, Rgba};
        let pixels = ImageBuffer::from_fn(180, 100, |x, y| {
            let d = (x as f64 - 55.).hypot(y as f64 - 50.);
            let dark = (d - 29.).abs() <= 1.2 || (x > 130 && y > 40 && y < 45);
            Rgba::<u8>(if dark {
                [15, 15, 15, 255]
            } else {
                [255, 255, 255, 255]
            })
        });
        let mut encoded = std::io::Cursor::new(vec![]);
        pixels.write_to(&mut encoded, ImageFormat::Png).unwrap();
        let pos = Vector2::new(40., 60.);
        let bmp = BitmapImage::from_image_bytes(
            encoded.get_ref(),
            pos,
            ImageSizeOption::ImposeSize(Vector2::new(360., 200.)),
        )
        .unwrap();
        let mut engine = Engine::default();
        let original = engine.store.insert_stroke(Stroke::BitmapImage(bmp), None);
        let _ = engine.record(Instant::now());
        let area = Aabb::new_positive(Vector2::new(83., 94.), Vector2::new(217., 225.));
        let keys = select_figure(&mut engine, area);
        assert_eq!(keys.len(), 1);
        let Some(Stroke::ShapeStroke(s)) = engine.store.get_stroke_ref(keys[0]) else {
            panic!("missing native shape")
        };
        let Shape::Ellipse(e) = &s.shape else {
            panic!("expected circle")
        };
        assert!(e.affine.translation.distance(Vector2::new(150., 160.)) < 3.);
        assert!((e.radii.x - 58.).abs() < 4. && e.radii.x == e.radii.y);
        let handle = handles(&engine.store, &keys)[0];
        drag(&mut engine, handle, Vector2::new(230., 160.));
        assert!(handles(&engine.store, &keys)[0].distance(Vector2::new(230., 160.)) < 3.);
        let _ = engine.undo(Instant::now()); // radius adjustment
        let _ = engine.undo(Instant::now()); // conversion
        assert_eq!(engine.store.stroke_keys_as_rendered(), vec![original]);
    }
}
