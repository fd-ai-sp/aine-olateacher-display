use super::geometry_fit::{self, Figure, Fit};

use crate::{
    Camera, Engine, StrokeStore, WidgetFlags,
    engine::EngineViewMut,
    pens::Pen,
    store::StrokeKey,
    strokes::{BitmapImage, ShapeStroke, Stroke},
};
use p2d::{bounding_volume::Aabb, math::Vector2};
use rnote_compose::{Style, shapes::Shape};
use std::{sync::Arc, time::Instant};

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
    // A second frame around an existing native figure selects its handles, including after reopen.
    if !handles(view.store, &keys).is_empty() {
        return keys;
    }
    let mut ink = vec![];
    let mut originals = vec![];
    let mut style = Style::default();
    for key in keys {
        if let Some(Stroke::BrushStroke(brush)) = view.store.get_stroke_ref(key) {
            if originals.is_empty() {
                style = brush.style.clone();
            }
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
        (geometry_fit::recognize_ink(&ink), originals.clone())
    };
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
        Fit::None => vec![],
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
    let (kind, pts, angle, variant) = match figure {
        Figure::School { kind, pts, variant } => (kind, pts, 0., variant),
        Figure::Line(v) => ("line", v.to_vec(), 0., 0),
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
    };
    let pts: Vec<_> = pts.into_iter().map(Vector2::from_array).collect();
    let shapes = crate::classroom_document::component_shapes(kind, &pts, angle, variant)?;
    store.set_trashed_keys(originals, true);
    let keys = shapes
        .into_iter()
        .map(|shape| {
            let key = store.insert_stroke(
                Stroke::ShapeStroke(ShapeStroke::new(shape, style.clone())),
                None,
            );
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
    if let Some(Stroke::ShapeStroke(s)) = view.store.get_stroke_mut(key) {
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
                } else {
                    e.radii[handle] = local[handle].abs().max(1.);
                }
            }
            _ => return,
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
        drag(&mut reopened, old[0], new_pos);
        assert_eq!(
            handles(&reopened.store, &keys),
            vec![new_pos, old[1], old[2]]
        );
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
