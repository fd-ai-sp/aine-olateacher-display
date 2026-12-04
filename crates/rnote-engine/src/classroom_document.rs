//! Store the classroom scene and its independently editable Rnote objects in one atomic file.
use crate::{
    Document, Engine, WidgetFlags,
    document::{Background, Layout, background::PatternStyle},
    engine::EngineSnapshot,
    fileformats::{FileFormatLoader, FileFormatSaver, rnoteformat::RnoteFile},
    pens::selector::geometry_fit::school,
    store::{StrokeKey, chrono_comp::StrokeLayer},
    strokes::{
        BitmapImage, BrushStroke, Content, ShapeStroke, Stroke, TextStroke, VectorImage,
        resize::ImageSizeOption,
        textstroke::{FontStyle, RangedTextAttribute, TextAlignment, TextAttribute, TextStyle},
    },
};
use anyhow::{Context, Result, bail, ensure};
use p2d::{bounding_volume::Aabb, glamx::DAffine2, math::Vector2};
use rnote_compose::{
    Color, Constraints, PenEvent, Style, Transformable,
    builders::{PenPathBuilderType, buildable::BuilderProgress},
    penpath::{Element, PenPath},
    shapes::{
        Arrow, CubicBezier, Ellipse, Line, Polygon, Polyline, QuadraticBezier, Rectangle, Shape,
        Shapeable,
    },
    style::{
        PressureCurve,
        rough::{RoughOptions, roughoptions::FillStyle},
        smooth::{LineCap, LineStyle, SmoothOptions},
        textured::{TexturedDotsDistribution, TexturedOptions},
    },
};
use serde::Deserialize;
use serde_json::Value;
use std::{
    collections::HashMap,
    io::Write,
    path::Path,
    sync::LazyLock,
    time::{Duration, Instant},
};

#[derive(Deserialize)]
struct Scene {
    pages: Vec<Page>,
    page: usize,
}
#[derive(Deserialize)]
struct Page {
    items: Vec<Item>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Item {
    #[serde(rename = "type")]
    ty: String,
    #[serde(default)]
    kind: String,
    #[serde(default)]
    color: String,
    // Erased contours become independent ink strokes and keep the source outline width.
    #[serde(default)]
    width: Option<f64>,
    #[serde(default)]
    brush: String,
    builder: Option<PenPathBuilderType>,
    pressure_curve: Option<PressureCurve>,
    density: Option<f64>,
    distribution: Option<TexturedDotsDistribution>,
    seed: Option<u64>,
    #[serde(default)]
    shape_style: String,
    line_style: Option<LineStyle>,
    line_cap: Option<LineCap>,
    fill: Option<String>,
    #[serde(default)]
    cutouts: Vec<Vec<[f64; 2]>>,
    cut_frame: Option<[f64; 6]>,
    #[serde(default)]
    segments: Vec<[[f64; 2]; 2]>,
    opacity: Option<f64>,
    fill_style: Option<FillStyle>,
    hachure_angle: Option<f64>,
    #[serde(default)]
    text: String,
    #[serde(default)]
    text_style: ClassroomText,
    #[serde(default)]
    asset: String,
    #[serde(default)]
    angle: f64,
    #[serde(default)]
    variant: usize,
    pts: Vec<Point>,
}
#[derive(Deserialize)]
struct Point {
    x: f64,
    y: f64,
    pressure: Option<f64>,
    time: Option<f64>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct ClassroomText {
    family: String,
    size: Option<f64>,
    bold: bool,
    italic: bool,
    underline: bool,
    strike: bool,
    align: Option<TextAlignment>,
}

fn color(hex: &str, alpha: f64) -> Result<Color> {
    let rgb = u32::from_str_radix(hex.trim_start_matches('#'), 16)?;
    let channel = |n: u32| ((rgb >> n) & 255) as f64 / 255.;
    Ok(Color::new(channel(16), channel(8), channel(0), alpha))
}

impl Item {
    fn style(&self) -> Result<Style> {
        let width = self
            .width
            .unwrap_or(if self.kind == "grid" { 2.3 } else { 4.1 });
        ensure!(width > 0. && width.is_finite(), "板书线宽必须为正数");
        let marker = self.brush == "marker";
        let pressure = if marker {
            PressureCurve::Const
        } else {
            self.pressure_curve.unwrap_or_default()
        };
        let mut style = if self.brush == "textured" {
            Style::Textured(TexturedOptions {
                density: self
                    .density
                    .unwrap_or(5.)
                    .clamp(TexturedOptions::DENSITY_MIN, TexturedOptions::DENSITY_MAX),
                distribution: self.distribution.unwrap_or_default(),
                pressure_curve: pressure,
                seed: self.seed,
                ..Default::default()
            })
        } else if self.shape_style == "rough" {
            Style::Rough(RoughOptions {
                seed: self.seed,
                fill_style: self.fill_style.unwrap_or_default(),
                hachure_angle: self.hachure_angle.unwrap_or(-41.0_f64.to_radians()),
                ..Default::default()
            })
        } else {
            let mut smooth = SmoothOptions {
                pressure_curve: pressure,
                ..Default::default()
            };
            smooth.update_line_cap(self.line_cap.unwrap_or(LineCap::Rounded));
            smooth.update_line_style(self.line_style.unwrap_or_default());
            Style::Smooth(smooth)
        };
        let alpha = self
            .opacity
            .unwrap_or(if marker { 0.43 } else { 1. })
            .clamp(0., 1.);
        style.set_stroke_color(color(&self.color, alpha)?);
        style.set_stroke_width(width);
        if let Some(fill) = &self.fill {
            style.set_fill_color(color(fill, alpha)?);
        }
        Ok(style)
    }

    // Replay sampled points through the same path builder as the native Rnote brush.
    fn pen_path(&self, pts: &[Vector2]) -> Result<PenPath> {
        let elements: Vec<_> = pts
            .iter()
            .zip(&self.pts)
            .map(|(p, sample)| Element::new(*p, sample.pressure.unwrap_or(1.).clamp(0., 1.)))
            .collect();
        let Some(kind) = self
            .builder
            .filter(|b| !matches!(b, PenPathBuilderType::Simple))
        else {
            return PenPath::try_from_elements(elements.into_iter()).context("空笔迹");
        };
        let start = Instant::now();
        let mut builder = crate::pens::brush::new_builder(kind, elements[0], start);
        let mut path = PenPath {
            start: elements[0],
            segments: Vec::new(),
        };
        let mut elapsed = 0.;
        for (i, &element) in elements.iter().enumerate().skip(1) {
            elapsed = self.pts[i]
                .time
                .unwrap_or(i as f64 * 8.)
                .clamp(0., 86400000.)
                .max(elapsed + 0.1);
            let now = start + Duration::from_secs_f64(elapsed / 1000.);
            let modifier_keys = Default::default();
            let event = if i + 1 == elements.len() {
                PenEvent::Up {
                    element,
                    modifier_keys,
                }
            } else {
                PenEvent::Down {
                    element,
                    modifier_keys,
                }
            };
            match builder
                .handle_event(event, now, Constraints::default())
                .progress
            {
                BuilderProgress::EmitContinue(segs) | BuilderProgress::Finished(segs) => {
                    path.segments.extend(segs)
                }
                BuilderProgress::InProgress => {}
            }
        }
        if path.segments.is_empty() {
            return PenPath::try_from_elements(elements.into_iter()).context("空笔迹");
        }
        Ok(path)
    }
    fn text_stroke(&self, a: Vector2, b: Vector2) -> Result<Stroke> {
        let s = &self.text_style;
        let mut style = TextStyle::default();
        if !s.family.is_empty() {
            style.font_family.clone_from(&s.family);
        }
        style.font_size = s.size.unwrap_or(28.).clamp(1., 512.);
        style.font_weight = if s.bold { 700 } else { 400 };
        style.font_style = if s.italic {
            FontStyle::Italic
        } else {
            FontStyle::Regular
        };
        style.alignment = s.align.unwrap_or(TextAlignment::Start);
        style.color = color(&self.color, 1.)?;
        style.set_max_width(Some((b.x - a.x).abs().max(1.)));
        for (on, attribute) in [
            (s.underline, TextAttribute::Underline(true)),
            (s.strike, TextAttribute::Strikethrough(true)),
        ] {
            if on {
                style.ranged_text_attributes.push(RangedTextAttribute {
                    range: 0..self.text.len(),
                    attribute,
                });
            }
        }
        Ok(Stroke::TextStroke(TextStroke::new(
            self.text.clone(),
            a.min(b),
            style,
        )))
    }
}

const WIDTH: f64 = 1200.;
const HEIGHT: f64 = 560.;
const SCENE_KEY: &str = "olaClassroomV1";

/// The standard classroom paper is also available as a regular Rnote background.
pub fn classroom_paper() -> Background {
    Background {
        color: Color::new(252. / 255., 250. / 255., 243. / 255., 1.),
        pattern: PatternStyle::Dots,
        pattern_color: Color::new(189. / 255., 201. / 255., 183. / 255., 0.55),
        pattern_size: Vector2::splat(22.),
    }
}

struct PageLayout<'a> {
    origin: f64,
    height: f64,
    regular: i32,
    appended: &'a [f64],
}

impl<'a> PageLayout<'a> {
    fn new(doc: &'a Document) -> Self {
        let height = doc.config.format.height().max(1.);
        if doc.config.layout == Layout::Infinite {
            Self {
                origin: 0.,
                height,
                regular: doc.classroom_page_count.unwrap_or(1).max(1),
                appended: &doc.classroom_page_starts,
            }
        } else {
            Self {
                origin: doc.y,
                height,
                regular: (doc.height / height).ceil().max(1.) as i32,
                appended: &[],
            }
        }
    }

    fn count(&self) -> i32 {
        self.regular + self.appended.len() as i32
    }

    fn start(&self, page: i32) -> f64 {
        if page < self.regular {
            self.origin + f64::from(page) * self.height
        } else {
            self.appended[(page - self.regular) as usize]
        }
    }

    fn page_at(&self, viewport_top: f64) -> i32 {
        let y = viewport_top + self.height * 0.2;
        let appended = self.appended.partition_point(|&start| start <= y);
        if appended > 0 {
            self.regular + appended as i32 - 1
        } else {
            (((y - self.origin) / self.height).floor() as i32).clamp(0, self.regular - 1)
        }
    }
}

/// Return the visible page index and the total shown in the classroom toolbar.
pub fn page_counts(engine: &Engine) -> (i32, i32) {
    let pages = PageLayout::new(&engine.document);
    (
        pages.page_at(engine.camera.viewport().mins.y),
        pages.count(),
    )
}

/// Append one blank page without moving the camera.
pub fn add_page(engine: &mut Engine) -> WidgetFlags {
    let mut flags = match engine.document.config.layout {
        Layout::Infinite => {
            let pages = PageLayout::new(&engine.document);
            let content_bottom = engine
                .store
                .bounds_for_strokes(&engine.store.stroke_keys_as_rendered())
                .map_or(0., |bounds| bounds.maxs.y + 8.);
            // Keep free-form ink and the current viewport on their existing page.
            // Record just the new start rather than counting the distance as more pages.
            let start = (pages.start(pages.count() - 1) + pages.height)
                .max(content_bottom)
                .max(engine.camera.viewport().maxs.y + pages.height * 0.2);
            engine.document.classroom_page_starts.push(start);
            WidgetFlags::default()
        }
        Layout::FixedSize => engine.doc_add_page_fixed_size(),
        _ => return WidgetFlags::default(),
    };
    flags.store_modified = true;
    flags
}

/// Scroll to the page without changing the zoom or constraining a free-form board.
pub fn go_to_page(engine: &mut Engine, page: i32) -> WidgetFlags {
    let doc = &mut engine.document;
    let pages = PageLayout::new(doc);
    let page_top = pages.start(page.clamp(0, pages.count() - 1));
    let infinite = doc.config.layout == Layout::Infinite;
    let zoom = engine.camera.total_zoom();
    let offset = page_top * zoom - if infinite { 0. } else { 8. };
    let mut flags = WidgetFlags::default();
    if infinite {
        // The saved page may be empty, so expand to the target viewport before clamping the camera.
        let top = doc.y.min(page_top);
        let end = doc.y + doc.height;
        let bottom = end.max(page_top + engine.camera.size().y / zoom);
        if top < doc.y || bottom > end {
            doc.y = top;
            doc.height = bottom - top;
            flags.resize = true;
        }
    }
    flags | engine.camera_set_offset(Vector2::new(engine.camera.offset().x, offset))
}

/// Clear the current classroom page in one undo step. An object crossing a page
/// break belongs to the page containing its center.
pub fn clear_page_content(engine: &mut Engine, page: i32) -> WidgetFlags {
    let doc = &engine.document;
    let infinite = doc.config.layout == Layout::Infinite;
    let pages = PageLayout::new(doc);
    let count = pages.count();
    let page = page.clamp(0, count - 1);
    let keys = if infinite && count == 1 {
        engine.store.stroke_keys_as_rendered()
    } else {
        let start = pages.start(page);
        let top = if infinite && page == 0 { doc.y } else { start };
        let bottom = if page + 1 < count {
            pages.start(page + 1)
        } else if infinite {
            (doc.y + doc.height).max(start + pages.height)
        } else {
            start + pages.height
        };
        let bounds = Aabb::new(
            Vector2::new(doc.x, top),
            Vector2::new(doc.x + doc.width, bottom),
        );
        engine
            .store
            .stroke_keys_as_rendered_intersecting_bounds(bounds)
            .into_iter()
            .filter(|key| {
                engine
                    .store
                    .get_stroke_ref(*key)
                    .is_some_and(|stroke| (top..bottom).contains(&stroke.bounds().center().y))
            })
            .collect()
    };
    if keys.is_empty() {
        return WidgetFlags::default();
    }
    engine.store.set_trashed_keys(&keys, true);
    let mut flags = engine.current_pen_update_state()
        | engine.record(Instant::now())
        | engine.update_content_rendering_current_viewport();
    flags.store_modified = true;
    flags.redraw = true;
    flags
}

/// Older classroom files displayed the themed paper in the shell and stored
/// default Rnote paper settings in the snapshot. Restore that appearance on import.
pub(crate) fn restore_classroom_paper(data: &ijson::IValue, snapshot: &mut EngineSnapshot) {
    if !data
        .as_object()
        .is_some_and(|object| object.contains_key(SCENE_KEY))
    {
        return;
    }
    let config = &mut snapshot.document.config;
    let default = Background::default();
    let background = &config.background;
    if background.color == default.color
        && background.pattern == default.pattern
        && background.pattern_color == default.pattern_color
        && background.pattern_size == default.pattern_size
    {
        config.background = classroom_paper();
        config.format.show_borders = false;
        config.format.show_origin_indicator = false;
    }
}

/// The WebView previews and the native document use the same line segments for grids and axes.
pub const FRAME_TEMPLATES: &str = include_str!("classroom_frames.json");
type FrameTemplates = HashMap<String, Vec<[[f64; 2]; 2]>>;
static FRAMES: LazyLock<FrameTemplates> = LazyLock::new(|| {
    serde_json::from_str(FRAME_TEMPLATES).expect("invalid classroom frame templates")
});

/// Translate the placement frame, including its rotation, into editable Rnote lines.
/// The scene keeps the frame as a single classroom selection and undo operation.
pub(crate) fn component_shapes(
    kind: &str,
    pts: &[Vector2],
    angle: f64,
    variant: usize,
) -> Result<Vec<Shape>> {
    if let Some(t) = school::get(kind).filter(|t| t.key != "polyline") {
        if t.form == school::Form::Polygon {
            let [start, tail @ ..] = pts else {
                bail!("多边形缺少顶点")
            };
            ensure!(tail.len() >= 2, "多边形缺少顶点");
            return Ok(vec![Shape::Polygon(Polygon {
                start: *start,
                path: tail.to_vec(),
            })]);
        }
        let [a, b, _, d] = pts else {
            bail!("课堂图形缺少边框点")
        };
        let paths = t.variants.get(variant).context("课堂图形视图不存在")?;
        let project = |p: &[f64; 2]| *a + (*b - *a) * p[0] + (*d - *a) * p[1];
        return Ok(paths
            .iter()
            .map(|path| match path.as_slice() {
                [u, v] => Shape::Line(Line {
                    start: project(u),
                    end: project(v),
                }),
                [u, tail @ ..] => Shape::Polyline(Polyline {
                    start: project(u),
                    path: tail.iter().map(project).collect(),
                }),
                [] => unreachable!("empty school construction"),
            })
            .collect());
    }
    if let Some(segments) = FRAMES.get(kind) {
        let [origin, right, _, bottom] = pts else {
            bail!("坐标网格缺少边框点")
        };
        let project = |[x, y]: [f64; 2]| {
            *origin + (*right - *origin) * (x / 100.) + (*bottom - *origin) * (y / 64.)
        };
        return Ok(segments
            .iter()
            .map(|[a, b]| {
                Shape::Line(Line {
                    start: project(*a),
                    end: project(*b),
                })
            })
            .collect());
    }
    let shape = match (kind, pts) {
        ("line", &[start, end]) => Shape::Line(Line { start, end }),
        ("arrow", &[start, tip]) => Shape::Arrow(Arrow { start, tip }),
        ("quadbez", &[start, cp, end]) => {
            Shape::QuadraticBezier(QuadraticBezier { start, cp, end })
        }
        ("cubbez", &[start, cp1, cp2, end]) => Shape::CubicBezier(CubicBezier {
            start,
            cp1,
            cp2,
            end,
        }),
        ("polyline", [start, tail @ ..]) if !tail.is_empty() => Shape::Polyline(Polyline {
            start: *start,
            path: tail.to_vec(),
        }),
        ("triangle" | "polygon", [start, tail @ ..]) if tail.len() >= 2 => {
            Shape::Polygon(Polygon {
                start: *start,
                path: tail.to_vec(),
            })
        }
        // Older scenes can store an axis-aligned rectangle as two opposite corners.
        ("rect", &[a, b]) => Shape::Rectangle(Rectangle::from_corners(a, b)),
        ("rect", &[a, b, c, d]) => {
            let edge = b - a;
            let center = (a + c) * 0.5;
            let mut rect = Rectangle::from_half_extents(
                center,
                Vector2::new(edge.length(), (d - a).length()) * 0.5,
            );
            rect.affine = DAffine2::from_angle_translation(edge.y.atan2(edge.x), center);
            Shape::Rectangle(rect)
        }
        ("circle" | "ellipse", &[center, corner]) => {
            let radii = (corner - center).abs();
            Shape::Ellipse(Ellipse {
                radii: if kind == "circle" {
                    Vector2::splat(radii.x)
                } else {
                    radii
                },
                affine: DAffine2::from_angle_translation(angle, center),
            })
        }
        ("foci_ellipse", &[a, b, point]) => {
            // Match the visible minimum radius even when a handle is dragged across a focus.
            let axis = b - a;
            let focal_distance = axis.length() * 0.5;
            let major = ((point.distance(a) + point.distance(b)) * 0.5).max(focal_distance + 0.05);
            let minor = (major * major - focal_distance * focal_distance)
                .max(0.)
                .sqrt()
                .max(0.2);
            Shape::Ellipse(Ellipse {
                radii: Vector2::new(major, minor),
                affine: DAffine2::from_angle_translation(axis.y.atan2(axis.x), (a + b) * 0.5),
            })
        }
        _ => bail!("无法保存图形 {kind}，请检查控制点"),
    };
    Ok(vec![shape])
}

/// Build the same native geometry for the catalog preview and on-canvas placement.
pub fn classroom_component_shapes(key: &str, center: Vector2, width: f64) -> Result<Vec<Shape>> {
    let point = |x: f64, y: f64| center + Vector2::new(x, y) * width;
    let frame = |aspect: f64| {
        let y = 0.5 / aspect;
        vec![
            point(-0.5, -y),
            point(0.5, -y),
            point(0.5, y),
            point(-0.5, y),
        ]
    };
    let (kind, points) = match key {
        "line" | "arrow" => (key, vec![point(-0.5, 0.25), point(0.5, -0.25)]),
        "rect" => (key, frame(1.6)),
        "square" => ("rect", frame(1.)),
        "circle" => (key, vec![center, point(0.5, 0.5)]),
        "ellipse" => (key, vec![center, point(0.5, 0.3)]),
        "triangle" => (
            key,
            vec![point(0., -0.4), point(0.5, 0.35), point(-0.5, 0.35)],
        ),
        "polyline" => (
            key,
            vec![
                point(-0.5, 0.3),
                point(-0.2, -0.2),
                point(0.2, 0.2),
                point(0.5, -0.3),
            ],
        ),
        "polygon" => (
            key,
            vec![
                point(-0.5, 0.),
                point(-0.2, -0.35),
                point(0.25, -0.3),
                point(0.5, 0.1),
                point(0., 0.35),
            ],
        ),
        "foci_ellipse" => (key, vec![point(-0.3, 0.), point(0.3, 0.), point(0., -0.32)]),
        "quadbez" => (
            key,
            vec![point(-0.5, 0.3), point(-0.1, -0.45), point(0.5, 0.2)],
        ),
        "cubbez" => (
            key,
            vec![
                point(-0.5, 0.25),
                point(-0.2, -0.5),
                point(0.2, 0.5),
                point(0.5, -0.25),
            ],
        ),
        _ if FRAMES.contains_key(key) => (key, frame(100. / 64.)),
        _ => {
            let template = school::get(key).context("找不到课堂组件")?;
            let points = if template.form == school::Form::Polygon {
                let polygon = &template.variants[0][0];
                let end = polygon.len() - usize::from(polygon.first() == polygon.last());
                polygon[..end]
                    .iter()
                    .map(|p| point(p[0] - 0.5, (p[1] - 0.5) / template.aspect))
                    .collect()
            } else {
                frame(template.aspect)
            };
            (key, points)
        }
    };
    component_shapes(kind, &points, 0., 0)
}

impl Engine {
    /// Add the component as native shapes in a single undoable insertion.
    pub fn insert_classroom_component(
        &mut self,
        key: &str,
        center: Vector2,
        width: f64,
    ) -> Result<crate::WidgetFlags> {
        let preview = self.prepare_classroom_component(key, width)?;
        Ok(self.insert_prepared_classroom_component(preview, center))
    }

    /// Prepare the native strokes at the origin so a placement preview and its
    /// final insertion share one geometry, style and texture seed.
    pub fn prepare_classroom_component(&self, key: &str, width: f64) -> Result<Vec<ShapeStroke>> {
        let shapes = classroom_component_shapes(key, Vector2::ZERO, width)?;
        let style = {
            let mut shaper = self.config.read().pens_config.shaper_config.clone();
            shaper.new_style_seeds();
            shaper.gen_style_for_current_options()
        };
        Ok(shapes
            .into_iter()
            .map(|shape| ShapeStroke::new(shape, style.clone()))
            .collect())
    }

    pub fn insert_prepared_classroom_component(
        &mut self,
        prepared: Vec<ShapeStroke>,
        center: Vector2,
    ) -> crate::WidgetFlags {
        let strokes = prepared
            .into_iter()
            .map(|mut stroke| {
                stroke.shape.translate(center);
                (
                    Stroke::ShapeStroke(ShapeStroke::new(stroke.shape, stroke.style)),
                    None,
                )
            })
            .collect();
        self.import_generated_content(strokes, false)
    }
}

fn strokes(item: &Item, top: f64, image: &impl Fn(&str) -> Result<Vec<u8>>) -> Result<Vec<Stroke>> {
    let pts: Vec<_> = item
        .pts
        .iter()
        .map(|p| Vector2::new(p.x, p.y + top))
        .collect();
    ensure!(pts.len() >= 2, "板书对象缺少端点");
    let (a, b) = (pts[0], pts[1]);
    if item.ty == "image" {
        let bytes = image(&item.asset)?;
        return Ok(vec![Stroke::BitmapImage(BitmapImage::from_image_bytes(
            &bytes,
            a.min(b),
            ImageSizeOption::ImposeSize((b - a).abs()),
        )?)]);
    }
    if item.ty == "text" {
        return Ok(vec![item.text_stroke(a, b)?]);
    }
    let style = item.style()?;
    if item.ty == "ink" {
        let path = item.pen_path(&pts)?;
        return Ok(vec![Stroke::BrushStroke(BrushStroke::from_penpath(
            path, style,
        ))]);
    }
    ensure!(item.ty == "shape", "未知板书对象");
    if !item.segments.is_empty() {
        ensure!(
            FRAMES.contains_key(&item.kind) && pts.len() == 4,
            "网格或坐标系的边框无效"
        );
        let project = |[u, v]: [f64; 2]| pts[0] + (pts[1] - pts[0]) * u + (pts[3] - pts[0]) * v;
        return Ok(item
            .segments
            .iter()
            .map(|&[a, b]| {
                Stroke::ShapeStroke(ShapeStroke::new(
                    Shape::Line(Line {
                        start: project(a),
                        end: project(b),
                    }),
                    style.clone(),
                ))
            })
            .collect());
    }
    Ok(
        component_shapes(&item.kind, &pts, item.angle, item.variant)?
            .into_iter()
            .map(|shape| Stroke::ShapeStroke(ShapeStroke::new(shape, style.clone())))
            .collect(),
    )
}

/// Render pressure, texture and rough geometry with the same engine used to save the file.
/// One SVG image isolates Cairo glyph/clip IDs from other objects in the WebView.
pub fn render_tool_item(value: &Value) -> Result<Value> {
    let item: Item = serde_json::from_value(value.clone())?;
    ensure!(
        matches!(item.ty.as_str(), "ink" | "shape"),
        "无效的预览对象"
    );
    let strokes = strokes(&item, 0., &|_| bail!("无效的预览对象"))?;
    // Hit-testing a modeled brush uses its rendered centerline, including interpolated pressure.
    let mut centerline = Vec::new();
    if let [Stroke::BrushStroke(ink)] = strokes.as_slice()
        && matches!(
            item.builder,
            Some(PenPathBuilderType::Curved | PenPathBuilderType::Modeled)
        )
    {
        let mut start = ink.path.start;
        centerline
            .push(serde_json::json!({"x":start.pos.x,"y":start.pos.y,"pressure":start.pressure}));
        for &seg in &ink.path.segments {
            let end = seg.end();
            let flattened = PenPath {
                start,
                segments: vec![seg],
            }
            .to_kurbo_flattened(0.35);
            let points: Vec<_> = flattened
                .elements()
                .iter()
                .filter_map(|el| match el {
                    kurbo::PathEl::LineTo(p) => Some(*p),
                    _ => None,
                })
                .collect();
            let mut prev = kurbo::Point::new(start.pos.x, start.pos.y);
            let mut length = 0.;
            let lengths: Vec<_> = points
                .iter()
                .map(|&p| {
                    length += prev.distance(p);
                    prev = p;
                    length
                })
                .collect();
            for (p, along) in points.iter().zip(lengths) {
                let pressure =
                    start.pressure + (end.pressure - start.pressure) * (along / length.max(1e-8));
                centerline.push(serde_json::json!({"x":p.x,"y":p.y,"pressure":pressure}));
            }
            start = end;
        }
    }
    let mut images = strokes.iter().map(|s| s.gen_svg());
    let mut svg = images.next().context("空图形")??;
    for image in images {
        svg.merge([image?]);
    }
    let b = svg.bounds;
    Ok(
        serde_json::json!({"svg":svg.to_document(),"x":b.mins.x,"y":b.mins.y,"w":b.extents().x,"h":b.extents().y,"centerline":centerline}),
    )
}

pub fn save(
    path: &Path,
    scene: &Value,
    lessons: &[Option<String>],
    image: &impl Fn(&str) -> Result<Vec<u8>>,
) -> Result<()> {
    let bytes = encode(scene, lessons, image)?;
    let mut tmp = tempfile::NamedTempFile::new_in(path.parent().context("保存目录不存在")?)?;
    tmp.write_all(&bytes)?;
    tmp.as_file().sync_all()?;
    tmp.persist(path)?;
    Ok(())
}

/// Local files and cloud copies carry the same editable pages and embedded images.
pub fn encode(
    scene: &Value,
    lessons: &[Option<String>],
    image: &impl Fn(&str) -> Result<Vec<u8>>,
) -> Result<Vec<u8>> {
    let doc: Scene = serde_json::from_value(scene.clone())?;
    ensure!(
        doc.page < doc.pages.len() && lessons.len() == doc.pages.len(),
        "白板页码无效"
    );
    let mut engine = Engine::default();
    engine.document.config.format.set_width(WIDTH);
    engine.document.config.format.set_height(HEIGHT);
    engine.document.config.layout = crate::document::Layout::FixedSize;
    engine.document.width = WIDTH;
    engine.document.height = HEIGHT * doc.pages.len() as f64;
    let mut bitmaps = HashMap::new();
    for (index, page) in doc.pages.iter().enumerate() {
        let top = HEIGHT * index as f64;
        if let Some(svg) = &lessons[index] {
            let lesson = VectorImage::from_svg_str(
                svg,
                Vector2::new(0., top),
                ImageSizeOption::ImposeSize(Vector2::new(WIDTH, HEIGHT)),
            )?;
            engine
                .store
                .insert_stroke(Stroke::VectorImage(lesson), None);
        }
        for item in &page.items {
            for mut object in strokes(item, top, image)? {
                if !item.cutouts.is_empty() {
                    object = masked_fill(item, object, top)?;
                }
                let layer = (item.brush == "marker").then_some(StrokeLayer::Highlighter);
                let key = engine.store.insert_stroke(object, layer);
                if item.ty == "image" {
                    bitmaps.insert(item.asset.clone(), key);
                }
            }
        }
    }
    let mut snapshot = ijson::to_value(engine.take_snapshot())?;
    snapshot
        .as_object_mut()
        .context("白板快照无效")?
        .insert(SCENE_KEY, ijson::to_value((scene, bitmaps))?);
    RnoteFile {
        engine_snapshot: snapshot,
    }
    .save_as_bytes("随堂板书.rnote")
}

// A native shape cannot contain arbitrary holes. Preserve the clipped vector and keep the
// editable source geometry and local cut coordinates in the classroom scene beside it.
fn masked_fill(item: &Item, object: Stroke, top: f64) -> Result<Stroke> {
    ensure!(
        item.ty == "shape" && item.fill.is_some(),
        "擦除区域缺少原图形"
    );
    let [a, b, c, d, e, f] = item.cut_frame.context("擦除区域缺少坐标系")?;
    let mut image = object.gen_svg()?;
    let bounds = image.bounds;
    let (w, h) = (bounds.extents().x, bounds.extents().y);
    let (x, y) = (bounds.mins.x, bounds.mins.y);
    let holes: String = item
        .cutouts
        .iter()
        .map(|poly| {
            let points = poly
                .iter()
                .map(|[u, v]| format!("{u},{v}"))
                .collect::<Vec<_>>()
                .join(" ");
            format!(r#"<polygon points="{points}" fill="black"/>"#)
        })
        .collect();
    let f = f + top;
    image.svg_data = format!(
        r##"<defs><mask id="cut" maskUnits="userSpaceOnUse" x="{x}" y="{y}" width="{w}" height="{h}"><rect x="{x}" y="{y}" width="{w}" height="{h}" fill="white"/><g transform="matrix({a} {b} {c} {d} {e} {f})">{holes}</g></mask></defs><g mask="url(#cut)">{}</g>"##,
        image.svg_data
    );
    Ok(Stroke::VectorImage(VectorImage::from_svg_str(
        &image.to_document(),
        bounds.mins,
        ImageSizeOption::ImposeSize(bounds.extents()),
    )?))
}

/// Preserve the original editor for existing Rnote files without classroom scene metadata.
pub fn is_classroom_file(path: &Path) -> bool {
    std::fs::read(path)
        .ok()
        .and_then(|b| RnoteFile::load_from_bytes(&b).ok())
        .is_some_and(|f| {
            f.engine_snapshot
                .as_object()
                .is_some_and(|s| s.get(SCENE_KEY).is_some())
        })
}

// Retrieve embedded bitmap pixels from their native strokes, even on a different computer.
pub fn open(path: &Path) -> Result<(Value, HashMap<String, Vec<u8>>)> {
    let file = RnoteFile::load_from_bytes(&std::fs::read(path)?)?;
    let meta = file
        .engine_snapshot
        .as_object()
        .and_then(|v| v.get(SCENE_KEY))
        .context("此文件没有课堂页面信息")?;
    let (scene, keys): (Value, HashMap<String, StrokeKey>) = ijson::from_value(meta)?;
    let mut images = HashMap::new();
    if !keys.is_empty() {
        let snapshot: EngineSnapshot = ijson::from_value(&file.engine_snapshot)?;
        for (id, key) in keys {
            let Some(Stroke::BitmapImage(bitmap)) =
                snapshot.stroke_components.get(key).map(|s| s.as_ref())
            else {
                bail!("板书中的图片缺失");
            };
            images.insert(
                id,
                bitmap
                    .image
                    .clone()
                    .into_encoded_bytes(image::ImageFormat::Png, None)?,
            );
        }
    }
    Ok((scene, images))
}

#[cfg(test)]
#[path = "classroom_document_tests.rs"]
mod tests;
