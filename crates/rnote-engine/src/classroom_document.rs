//! Store the classroom scene and its independently editable Rnote objects in one atomic file.
use crate::{
    Engine,
    engine::EngineSnapshot,
    fileformats::{FileFormatLoader, FileFormatSaver, rnoteformat::RnoteFile},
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
    shapes::{Ellipse, Line, Polygon, Shape},
};
use serde::Deserialize;
use serde_json::Value;
use std::{collections::HashMap, io::Write, path::Path};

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
    #[serde(default)]
    asset: String,
    #[serde(default)]
    angle: f64,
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

fn stroke(item: &Item, top: f64, image: &impl Fn(&str) -> Result<Vec<u8>>) -> Result<Stroke> {
    let pts: Vec<_> = item
        .pts
        .iter()
        .map(|p| Vector2::new(p.x, p.y + top))
        .collect();
    ensure!(pts.len() >= 2, "板书对象缺少端点");
    let (a, b) = (pts[0], pts[1]);
    if item.ty == "image" {
        let bytes = image(&item.asset)?;
        return Ok(Stroke::BitmapImage(BitmapImage::from_image_bytes(
            &bytes,
            a.min(b),
            ImageSizeOption::ImposeSize((b - a).abs()),
        )?));
    }
    let mut style = Style::default();
    let rgb = u32::from_str_radix(item.color.trim_start_matches('#'), 16)?;
    let channel = |n: u32| ((rgb >> n) & 255) as f64 / 255.;
    style.set_stroke_color(Color::new(channel(16), channel(8), channel(0), 1.));
    style.set_stroke_width(4.1);
    if item.ty == "ink" {
        let path = PenPath::try_from_elements(pts.into_iter().map(|p| Element::new(p, 1.)))
            .context("空笔迹")?;
        return Ok(Stroke::BrushStroke(BrushStroke::from_penpath(path, style)));
    }
    ensure!(item.ty == "shape", "未知板书对象");
    let shape = match item.kind.as_str() {
        "line" => Shape::Line(Line { start: a, end: b }),
        "triangle" | "rect" => Shape::Polygon(Polygon {
            start: a,
            path: pts[1..].to_vec(),
        }),
        "circle" | "ellipse" => Shape::Ellipse(Ellipse {
            radii: (b - a).abs(),
            affine: DAffine2::from_angle_translation(item.angle, a),
        }),
        _ => bail!("无法保存的图形"),
    };
    Ok(Stroke::ShapeStroke(ShapeStroke::new(shape, style)))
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
            let object = stroke(item, top, image)?;
            let key = engine.store.insert_stroke(object, None);
            if item.ty == "image" {
                bitmaps.insert(item.asset.clone(), key);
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
