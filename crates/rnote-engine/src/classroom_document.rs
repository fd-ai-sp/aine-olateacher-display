//! Store the classroom scene and its independently editable Rnote objects in one atomic file.
use crate::{
    Engine,
    engine::EngineSnapshot,
    fileformats::{FileFormatLoader, FileFormatSaver, rnoteformat::RnoteFile},
    pens::selector::geometry_fit::school,
    store::StrokeKey,
    strokes::{
        BitmapImage, BrushStroke, ShapeStroke, Stroke, VectorImage, resize::ImageSizeOption,
    },
};
use anyhow::{Context, Result, bail, ensure};
use p2d::{glamx::DAffine2, math::Vector2};
use rnote_compose::{
    Color, Style,
    penpath::{Element, PenPath},
    shapes::{
        Arrow, CubicBezier, Ellipse, Line, Polygon, Polyline, QuadraticBezier, Rectangle, Shape,
    },
};
use serde::Deserialize;
use serde_json::Value;
use std::{collections::HashMap, io::Write, path::Path, sync::LazyLock};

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
}

const WIDTH: f64 = 1200.;
const HEIGHT: f64 = 560.;
const SCENE_KEY: &str = "olaClassroomV1";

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
    let mut style = Style::default();
    let rgb = u32::from_str_radix(item.color.trim_start_matches('#'), 16)?;
    let channel = |n: u32| ((rgb >> n) & 255) as f64 / 255.;
    style.set_stroke_color(Color::new(channel(16), channel(8), channel(0), 1.));
    let width = item
        .width
        .unwrap_or(if item.kind == "grid" { 2.3 } else { 4.1 });
    ensure!(width.is_finite() && width > 0., "板书线宽必须为正数");
    style.set_stroke_width(width);
    if item.ty == "ink" {
        let path = PenPath::try_from_elements(pts.into_iter().map(|p| Element::new(p, 1.)))
            .context("空笔迹")?;
        return Ok(vec![Stroke::BrushStroke(BrushStroke::from_penpath(
            path, style,
        ))]);
    }
    ensure!(item.ty == "shape", "未知板书对象");
    Ok(
        component_shapes(&item.kind, &pts, item.angle, item.variant)?
            .into_iter()
            .map(|shape| Stroke::ShapeStroke(ShapeStroke::new(shape, style.clone())))
            .collect(),
    )
}

pub fn save(
    path: &Path,
    scene: &Value,
    lessons: &[Option<String>],
    image: &impl Fn(&str) -> Result<Vec<u8>>,
) -> Result<()> {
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
            for object in strokes(item, top, image)? {
                let key = engine.store.insert_stroke(object, None);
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
    let bytes = RnoteFile {
        engine_snapshot: snapshot,
    }
    .save_as_bytes("随堂板书.rnote")?;
    let mut tmp = tempfile::NamedTempFile::new_in(path.parent().context("保存目录不存在")?)?;
    tmp.write_all(&bytes)?;
    tmp.as_file().sync_all()?;
    tmp.persist(path)?;
    Ok(())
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
