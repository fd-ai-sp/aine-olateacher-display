//! Classroom constructions in their own local frame. The catalog, fitter and native
//! document project these same paths; variants model conventional alternate drawings.
use super::Point;
use std::{
    f64::consts::{PI, TAU},
    sync::LazyLock,
};

pub type Paths = Vec<Vec<Point>>;

#[derive(Debug, PartialEq, Eq)]
pub enum Form {
    Polygon,
    Frame,
}

#[derive(Debug)]
pub struct Template {
    pub key: &'static str,
    pub name: &'static str,
    pub terms: &'static str,
    pub solid: bool,
    pub form: Form,
    pub aspect: f64,
    pub variants: Vec<Paths>,
    pub ratios: Vec<f64>,
}

fn close(mut vertices: Vec<Point>) -> Vec<Point> {
    vertices.push(vertices[0]);
    vertices
}

fn arc(center: Point, radii: Point, from: f64, sweep: f64) -> Vec<Point> {
    let steps = (sweep.abs() * 10.).ceil().max(2.) as usize;
    (0..=steps)
        .map(|i| {
            let (s, c) = (from + sweep * i as f64 / steps as f64).sin_cos();
            [center[0] + radii[0] * c, center[1] + radii[1] * s]
        })
        .collect()
}

fn regular(n: usize, center: Point, radii: Point, phase: f64) -> Vec<Point> {
    (0..n)
        .map(|i| {
            let (s, c) = (phase + TAU * i as f64 / n as f64).sin_cos();
            [center[0] + c * radii[0], center[1] + s * radii[1]]
        })
        .collect()
}

fn add_dashes(paths: &mut Paths, a: Point, b: Point) {
    let n = (super::distance(a, b) / 0.11).round().max(2.) as usize;
    for i in 0..n {
        let t = i as f64 / n as f64;
        paths.push(vec![
            super::interpolate(a, b, t),
            super::interpolate(a, b, t + 0.55 / n as f64),
        ]);
    }
}

fn hidden(paths: &mut Paths, line: &[Point], style: usize) {
    match style {
        0 if line.len() == 2 => add_dashes(paths, line[0], line[1]),
        0 => paths.extend(
            line.chunks(6)
                .filter(|s| s.len() >= 3)
                .map(|s| s[..s.len().min(4)].to_vec()),
        ),
        1 => (),
        _ => paths.push(line.to_vec()),
    }
}

/// Visible fronts are continuous. Each hidden edge has dashed, omitted and full-line
/// variants, because all three occur on worksheets and in freehand diagrams.
fn box_solid(width: f64, depth: Point, style: usize, skew: f64) -> Paths {
    let front = [[skew, 0.], [width + skew, 0.], [width, 1.], [0., 1.]];
    let back = front.map(|p| [p[0] + depth[0], p[1] + depth[1]]);
    let mut paths = vec![
        close(front.to_vec()),
        vec![front[0], back[0], back[1], front[1]],
        vec![back[1], back[2], front[2]],
    ];
    for j in [0, 2] {
        hidden(&mut paths, &[back[j], back[3]], style);
    }
    hidden(&mut paths, &[front[3], back[3]], style);
    paths
}

fn polyhedron(n: usize, top_scale: f64, style: usize, phase: f64) -> Paths {
    let bottom = regular(n, [0., 0.84], [0.59, 0.245], phase);
    let top: Vec<_> = bottom
        .iter()
        .map(|p| [p[0] * top_scale, (p[1] - 0.84) * top_scale + 0.12])
        .collect();
    let mut paths = Vec::new();
    if top_scale > 0. {
        paths.push(close(top.clone()));
    }
    // Positive screen y points towards the viewer. Top extrema delimit the visible base chain.
    let front: Vec<_> = (0..n)
        .map(|i| bottom[(i + 1) % n][0] < bottom[i][0] - 1e-7)
        .collect();
    for i in 0..n {
        let j = (i + 1) % n;
        let edge = [bottom[i], bottom[j]];
        if front[i] {
            paths.push(edge.to_vec())
        } else {
            hidden(&mut paths, &edge, style)
        }
        let upright = [bottom[i], top[i]];
        if front[i] || front[(i + n - 1) % n] {
            paths.push(upright.to_vec())
        } else {
            hidden(&mut paths, &upright, style)
        }
    }
    paths
}

fn round_solid(key: &str, style: usize, depth: f64) -> Paths {
    let base = |y, rx, ry, from, sweep| arc([0., y], [rx, ry], from, sweep);
    let mut p = Vec::new();
    if key == "sphere" || key == "hemisphere" {
        p.push(base(
            0.,
            0.5,
            0.5,
            PI,
            if key == "sphere" { TAU } else { PI },
        ));
        p.push(base(0., 0.5, depth, 0., PI));
        hidden(&mut p, &base(0., 0.5, depth, PI, PI), style);
        return p;
    }
    let upper = match key {
        "cylinder" => 0.5,
        "cone" => 0.,
        _ => 0.29,
    };
    if upper > 0. {
        p.push(base(0., upper, depth * upper * 2., 0., TAU));
    }
    p.push(vec![[-upper, 0.], [-0.5, 0.79]]);
    p.push(vec![[upper, 0.], [0.5, 0.79]]);
    p.push(base(0.79, 0.5, depth, 0., PI));
    hidden(&mut p, &base(0.79, 0.5, depth, PI, PI), style);
    p
}

fn angles(degrees: f64, marked: bool) -> Paths {
    let a = degrees.to_radians();
    let origin = [0., 0.];
    let end = [a.cos(), -a.sin()];
    let mut p = vec![vec![[1., 0.], origin, end]];
    if !marked {
        return p;
    }
    if degrees == 90. {
        p.push(vec![[0.20, 0.], [0.20, -0.20], [0., -0.20]]);
    } else {
        p.push(arc(origin, [0.3, 0.3], 0., -a));
        if degrees >= 180. {
            let (s, c) = (-a).sin_cos();
            p.push(vec![
                [0.35 * c - 0.06 * s, 0.35 * s + 0.06 * c],
                [0.30 * c, 0.30 * s],
                [0.25 * c - 0.06 * s, 0.25 * s + 0.06 * c],
            ]);
        }
    }
    p
}

pub const ARC_SWEEPS: &[f64] = &[
    110., 30., 40., 50., 60., 70., 80., 90., 100., 120., 130., 140., 150., 160., 170., 180., 190.,
    200., 210., 220., 230., 240., 250., 260., 270., 280., 290., 300., 310., 320.,
];

fn circular(key: &str, degrees: f64) -> Paths {
    let a = degrees.to_radians();
    let mut line = arc([0., 0.], [1., 1.], -a, a);
    match key {
        "sector" => {
            line.push([0., 0.]);
            line.push(line[0]);
        }
        "semicircle" | "circular_segment" => line.push(line[0]),
        _ => (),
    }
    vec![line]
}

fn normalize(paths: &mut Paths) -> f64 {
    let p: Vec<_> = paths.iter().flatten().copied().collect();
    let (lo, hi) = super::limits(&p);
    let (w, h) = ((hi[0] - lo[0]).max(1e-8), (hi[1] - lo[1]).max(1e-8));
    for v in paths.iter_mut().flatten() {
        *v = [(v[0] - lo[0]) / w, (v[1] - lo[1]) / h];
    }
    w / h
}

pub static CATALOG: LazyLock<Vec<Template>> = LazyLock::new(|| {
    let mut all = Vec::new();
    let mut add = |key, name, terms, solid, form, mut variants: Vec<Paths>| {
        let ratios: Vec<_> = variants.iter_mut().map(normalize).collect();
        all.push(Template {
            key,
            name,
            terms,
            solid,
            form,
            aspect: ratios[0],
            variants,
            ratios,
        });
    };
    let polygons: &[(&str, &str, &str, &[Point])] = &[
        (
            "funnel",
            "漏斗",
            "漏斗 交叉 沙漏 funnel",
            &[[-0.26, 0.], [0.26, 0.], [-0.5, 0.78], [0.5, 0.78]],
        ),
        (
            "acute_triangle",
            "锐角三角形",
            "三角形 三个锐角",
            &[[0., 0.70], [0.38, 0.], [1.30, 0.70]],
        ),
        (
            "obtuse_triangle",
            "钝角三角形",
            "三角形 一个钝角",
            &[[0., 0.5], [0.31, 0.], [1.52, 0.5]],
        ),
        (
            "isosceles_triangle",
            "等腰三角形",
            "三角形 两腰相等",
            &[[0., 0.], [0.50, -1.05], [1., 0.]],
        ),
        (
            "right_triangle",
            "直角三角形",
            "勾股 三角形",
            &[[0., 0.], [0., 0.65], [1., 0.65]],
        ),
        (
            "quadrilateral",
            "四边形",
            "不规则四边形",
            &[[0., 0.63], [0.19, 0.11], [0.78, 0.], [1., 0.79]],
        ),
        (
            "parallelogram",
            "平行四边形",
            "对边平行",
            &[[0., 0.68], [0.34, 0.], [1.38, 0.], [1.04, 0.68]],
        ),
        (
            "rhombus",
            "菱形",
            "钻石形 等边四边形",
            &[[0., 0.4], [0.7, 0.], [1.4, 0.4], [0.7, 0.8]],
        ),
        (
            "kite",
            "筝形",
            "风筝形 鸢形",
            &[[0., 0.34], [0.43, 0.], [0.86, 0.34], [0.43, 1.12]],
        ),
        (
            "trapezoid",
            "梯形",
            "四边形 一组对边平行",
            &[[0., 0.65], [0.38, 0.], [0.98, 0.], [1.12, 0.65]],
        ),
        (
            "isosceles_trapezoid",
            "等腰梯形",
            "对称梯形",
            &[[0., 0.7], [0.32, 0.], [0.98, 0.], [1.3, 0.7]],
        ),
        (
            "right_trapezoid",
            "直角梯形",
            "梯形 直角",
            &[[0., 0.7], [0., 0.], [0.72, 0.], [1.18, 0.7]],
        ),
        (
            "isosceles_right_triangle",
            "等腰直角三角形",
            "三角板 45度",
            &[[0., 0.], [0., 1.], [1., 1.]],
        ),
        (
            "pentagon",
            "五边形",
            "一般五边形",
            &[
                [0., 0.42],
                [0.23, 0.],
                [0.9, 0.11],
                [1.12, 0.74],
                [0.40, 0.91],
            ],
        ),
        (
            "hexagon",
            "六边形",
            "一般六边形",
            &[
                [0., 0.55],
                [0.15, 0.13],
                [0.56, 0.],
                [1.1, 0.23],
                [1.02, 0.81],
                [0.29, 0.90],
            ],
        ),
        (
            "square",
            "正方形",
            "正四边形 方形",
            &[[0., 0.], [1., 0.], [1., 1.], [0., 1.]],
        ),
    ];
    for &(key, name, terms, v) in polygons {
        add(
            key,
            name,
            terms,
            false,
            Form::Polygon,
            vec![vec![close(v.to_vec())]],
        );
    }
    for (n, key, name) in [
        (3, "equilateral_triangle", "等边三角形"),
        (5, "regular_pentagon", "正五边形"),
        (6, "regular_hexagon", "正六边形"),
        (7, "regular_heptagon", "正七边形"),
        (8, "regular_octagon", "正八边形"),
        (9, "regular_nonagon", "正九边形"),
        (10, "regular_decagon", "正十边形"),
    ] {
        add(
            key,
            name,
            if n == 3 {
                "正三角形 正多边形"
            } else {
                "正多边形 等边等角"
            },
            false,
            Form::Polygon,
            vec![vec![close(regular(n, [0., 0.], [1., 1.], -PI / 2.))]],
        );
    }
    let star = regular(10, [0., 0.], [1., 1.], -PI / 2.)
        .into_iter()
        .enumerate()
        .map(|(i, p)| {
            if i % 2 == 0 {
                p
            } else {
                [0.382 * p[0], 0.382 * p[1]]
            }
        })
        .collect();
    let pentagon = regular(5, [0., 0.], [1., 1.], -PI / 2.);
    add(
        "five_point_star",
        "五角星",
        "星形 五芒星 凹多边形",
        false,
        Form::Frame,
        vec![
            vec![close(star)],
            vec![close((0..5).map(|i| pentagon[2 * i % 5]).collect())],
        ],
    );
    add(
        "point",
        "点",
        "顶点 单点",
        false,
        Form::Frame,
        vec![vec![arc([0., 0.], [1., 1.], 0., TAU)]],
    );
    for (key, name, both) in [("ray", "射线", false), ("straight_line", "直线", true)] {
        let mut paths = vec![
            vec![[0., 0.], [1., 0.]],
            vec![[0.87, -0.07], [1., 0.], [0.87, 0.07]],
        ];
        if both {
            paths.push(vec![[0.13, -0.07], [0., 0.], [0.13, 0.07]]);
        } else {
            paths.push(arc([0., 0.], [0.025, 0.025], 0., TAU));
        }
        add(key, name, "直线 方向 线", false, Form::Frame, vec![paths]);
    }
    for (key, name, paths) in [
        (
            "parallel_lines",
            "平行线",
            vec![vec![[0., 0.], [1., 0.]], vec![[0., 0.42], [1., 0.42]]],
        ),
        (
            "perpendicular_lines",
            "垂线",
            vec![vec![[0., 0.], [1., 0.]], vec![[0.43, -0.46], [0.43, 0.46]]],
        ),
        (
            "intersecting_lines",
            "相交线",
            vec![vec![[0., 0.], [1., 0.]], vec![[0.19, 0.37], [0.78, -0.37]]],
        ),
    ] {
        add(key, name, "直线位置关系", false, Form::Frame, vec![paths]);
    }
    for (key, name, values) in [
        ("acute_angle", "锐角", &[45., 28., 60., 75.][..]),
        ("right_angle", "直角", &[90.]),
        ("obtuse_angle", "钝角", &[125., 105., 145., 160.]),
        ("straight_angle", "平角", &[180.]),
        ("reflex_angle", "优角", &[245., 210., 285., 315.]),
        ("full_angle", "周角", &[360.]),
    ] {
        let mut vs = Vec::new();
        for &a in values {
            vs.push(angles(a, true));
            if a < 180. {
                vs.push(angles(a, false))
            }
        }
        add(key, name, "角 劣角 旋转角", false, Form::Frame, vs);
    }
    for (key, name, vals) in [
        ("arc", "圆弧", ARC_SWEEPS),
        ("semicircle", "半圆", &[180.]),
        ("sector", "扇形", &[75., 45., 90., 120., 155., 230., 270.]),
        ("circular_segment", "弓形", &[110., 70., 145., 230.]),
    ] {
        add(
            key,
            name,
            "圆 曲线 弧 扇",
            false,
            Form::Frame,
            vals.iter().map(|&d| circular(key, d)).collect(),
        );
    }
    add(
        "annulus",
        "圆环",
        "同心圆 环形",
        false,
        Form::Frame,
        [0.60, 0.40, 0.77]
            .map(|r| {
                vec![
                    arc([0., 0.], [1., 1.], 0., TAU),
                    arc([0., 0.], [r, r], 0., TAU),
                ]
            })
            .to_vec(),
    );
    add(
        "parabola",
        "抛物线",
        "二次函数 圆锥曲线",
        false,
        Form::Frame,
        vec![vec![
            (0..=52)
                .map(|i| {
                    let x = i as f64 / 26. - 1.;
                    [x, -x * x]
                })
                .collect(),
        ]],
    );
    add(
        "hyperbola",
        "双曲线",
        "两支 圆锥曲线",
        false,
        Form::Frame,
        vec![
            [-1., 1.]
                .iter()
                .map(|sign| {
                    (0..=52)
                        .map(|i| {
                            let t = (i as f64 / 26. - 1.) * 1.3;
                            [sign * 0.5 * t.cosh(), t.sinh() * 0.55]
                        })
                        .collect()
                })
                .collect(),
        ],
    );
    add(
        "polyline",
        "折线",
        "开折线 多段线",
        false,
        Form::Frame,
        vec![vec![vec![[0., 0.75], [0.28, 0.12], [0.62, 0.66], [1., 0.]]]],
    );
    for (key, name, w, skew) in [
        ("cube", "正方体", 1., 0.),
        ("cuboid", "长方体", 1.72, 0.),
        ("parallelepiped", "平行六面体", 1.38, 0.30),
    ] {
        let mut vs = Vec::new();
        for d in [[0.36, -0.32], [0.22, -0.21], [0.52, -0.40]] {
            for s in 0..3 {
                vs.push(box_solid(w, d, s, skew));
            }
        }
        add(key, name, "立方体 四棱柱 空间几何体", true, Form::Frame, vs);
    }
    for (n, items) in [
        (
            3,
            [
                ("triangular_prism", "三棱柱"),
                ("triangular_pyramid", "三棱锥"),
                ("triangular_frustum", "三棱台"),
            ],
        ),
        (
            4,
            [
                ("square_prism", "四棱柱"),
                ("square_pyramid", "四棱锥"),
                ("square_frustum", "四棱台"),
            ],
        ),
        (
            5,
            [
                ("pentagonal_prism", "五棱柱"),
                ("pentagonal_pyramid", "五棱锥"),
                ("pentagonal_frustum", "五棱台"),
            ],
        ),
        (
            6,
            [
                ("hexagonal_prism", "六棱柱"),
                ("hexagonal_pyramid", "六棱锥"),
                ("hexagonal_frustum", "六棱台"),
            ],
        ),
    ] {
        for ((key, name), scale) in items.into_iter().zip([1., 0., 0.53]) {
            let mut vs = Vec::new();
            for phase in [-PI / 2. + 0.17, -PI / 2. + PI / n as f64 + 0.17] {
                for s in 0..3 {
                    vs.push(polyhedron(n, scale, s, phase));
                }
            }
            if key == "triangular_prism" {
                let front = [[0., 0.78], [0.27, 0.20], [0.55, 0.78]];
                let back = front.map(|p| [p[0] + 0.65, p[1] - 0.19]);
                for style in 0..3 {
                    let mut p = vec![
                        close(front.to_vec()),
                        vec![front[1], back[1], back[2], front[2]],
                    ];
                    hidden(&mut p, &[back[1], back[0]], style);
                    hidden(&mut p, &[back[0], back[2]], style);
                    hidden(&mut p, &[front[0], back[0]], style);
                    vs.push(p);
                }
                // A short down-right projection shows both triangular faces and
                // their three joining edges. Append it to preserve saved variant indices.
                let back = front.map(|[x, y]| [x + 0.25, y + 0.20]);
                let mut wireframe = vec![close(front.to_vec()), close(back.to_vec())];
                wireframe.extend(front.into_iter().zip(back).map(|(a, b)| vec![a, b]));
                vs.push(wireframe);
            }
            add(
                key,
                name,
                if key == "triangular_pyramid" {
                    "四面体 正四面体 棱锥"
                } else {
                    "棱柱 棱锥 棱台 空间几何体"
                },
                true,
                Form::Frame,
                vs,
            );
        }
    }
    let mut octahedra = Vec::new();
    for style in 0..3 {
        let belt = [[0., 0.51], [0.42, 0.34], [1., 0.48], [0.57, 0.67]];
        let mut paths = vec![vec![belt[0], belt[3], belt[2]]];
        for apex in [[0.48, 0.], [0.48, 1.]] {
            for j in [0, 2, 3] {
                paths.push(vec![apex, belt[j]]);
            }
            hidden(&mut paths, &[apex, belt[1]], style);
        }
        hidden(&mut paths, &belt[0..2], style);
        hidden(&mut paths, &belt[1..3], style);
        octahedra.push(paths);
    }
    add(
        "octahedron",
        "正八面体",
        "双四棱锥 正多面体",
        true,
        Form::Frame,
        octahedra,
    );
    for (key, name) in [
        ("cylinder", "圆柱"),
        ("cone", "圆锥"),
        ("conical_frustum", "圆台"),
        ("sphere", "球"),
        ("hemisphere", "半球"),
    ] {
        let mut vs = Vec::new();
        for dep in [0.15, 0.095, 0.215] {
            for s in 0..3 {
                vs.push(round_solid(key, s, dep));
            }
        }
        add(
            key,
            name,
            if key == "sphere" {
                "球体 球面 赤道"
            } else {
                "旋转体 上下底 圆柱体 圆锥体 半球体"
            },
            true,
            Form::Frame,
            vs,
        );
    }
    all
});

pub fn get(key: &str) -> Option<&'static Template> {
    CATALOG.iter().find(|t| t.key == key)
}
