use super::*;

pub(in crate::pens::selector) fn reported_bowed_triangle() -> ([Vec<Point>; 3], [Vec<Point>; 7]) {
    // Centerlines sampled from the reported board. The right edge overshoots the base.
    let sides = [
        vec![
            [55., 290.],
            [57., 288.],
            [63., 280.],
            [73., 267.],
            [80., 256.],
            [97., 233.],
            [118., 207.],
            [144., 180.],
            [172., 154.],
            [204., 128.],
            [236., 104.],
            [272., 80.],
            [309., 56.],
            [323., 45.],
            [325., 43.],
        ],
        vec![
            [322., 42.],
            [329., 44.],
            [353., 56.],
            [380., 70.],
            [419., 91.],
            [447., 104.],
            [469., 114.],
            [498., 128.],
            [516., 140.],
            [531., 154.],
            [546., 168.],
            [573., 194.],
            [590., 207.],
            [623., 233.],
            [635., 244.],
            [643., 256.],
            [652., 267.],
            [664., 280.],
            [674., 290.],
            [689., 300.],
        ],
        vec![
            [55., 290.],
            [89., 290.],
            [150., 294.],
            [210., 296.],
            [270., 297.],
            [360., 297.],
            [450., 297.],
            [540., 296.],
            [600., 295.],
            [660., 295.],
            [686., 295.],
        ],
    ];
    let guide = [
        vec![[328., 45.], [327., 59.], [330., 67.]],
        vec![[332., 80.], [333., 97.], [333., 113.]],
        vec![[332., 133.], [334., 148.], [334., 162.]],
        vec![[332., 181.], [332., 198.], [330., 214.]],
        vec![[328., 225.], [327., 236.], [327., 246.]],
        vec![[322., 262.], [323., 274.], [322., 285.]],
        vec![[320., 290.], [320., 294.]],
    ];
    (sides, guide)
}

#[test]
fn a_bowed_triangle_with_dashes_and_corner_overshoot_keeps_its_three_edges() {
    let (sides, guide) = reported_bowed_triangle();
    let strokes = [&guide[..], &sides[..]].concat();
    let mut joined = [sides[0].clone(), sides[1].clone()].concat();
    joined.extend(sides[2].iter().rev().copied());
    let continuous = [&[joined][..], &guide[..]].concat();
    for (drawing, expected) in [(&strokes, vec![7, 8, 9]), (&continuous, vec![0])] {
        let (fit, perimeter) = recognize_ink_selection(drawing);
        let Fit::Certain(Figure::Triangle(corners)) = &fit else {
            panic!("expected an editable triangle from the report: {fit:?}")
        };
        for corner in [[55., 290.], [324., 43.], [688., 298.]] {
            assert!(
                corners.iter().any(|&p| distance(p, corner) < 9.),
                "{corners:?}"
            );
        }
        assert_eq!(
            perimeter,
            Some(expected),
            "all seven dashes stay on the board"
        );
    }
}

pub(in crate::pens::selector) fn reported_irregular_contour() -> Vec<Point> {
    // Trace the report's centerline. The pen ends just short of its starting point.
    vec![
        [271., 45.],
        [246., 56.],
        [210., 74.],
        [169., 95.],
        [127., 116.],
        [103., 128.],
        [86., 138.],
        [82., 146.],
        [84., 155.],
        [96., 172.],
        [115., 187.],
        [143., 202.],
        [172., 213.],
        [225., 229.],
        [278., 242.],
        [330., 254.],
        [388., 265.],
        [444., 274.],
        [501., 281.],
        [554., 285.],
        [570., 285.],
        [576., 282.],
        [577., 276.],
        [573., 246.],
        [565., 215.],
        [553., 193.],
        [532., 173.],
        [509., 154.],
        [485., 139.],
        [463., 128.],
        [452., 125.],
        [443., 128.],
        [437., 136.],
        [427., 153.],
        [417., 169.],
        [407., 183.],
        [399., 187.],
        [392., 184.],
        [381., 172.],
        [365., 153.],
        [352., 132.],
        [343., 111.],
        [338., 91.],
        [336., 70.],
        [337., 29.],
        [332., 30.],
        [313., 41.],
        [290., 48.],
        [276., 51.],
        [267., 53.],
    ]
}

#[test]
fn a_closed_ink_outline_with_curved_sides_and_a_notch_offers_a_conversion() {
    use kurbo::{ParamCurve, PathEl, PathSeg};

    let fit = recognize_ink(&[reported_irregular_contour()]);
    let Fit::Candidates(choices) = &fit else {
        panic!("the single outline should offer a conversion: {fit:?}");
    };
    let [Figure::Contour(path)] = choices.as_slice() else {
        panic!("expected a single contour: {choices:?}");
    };
    assert!(matches!(path.elements().last(), Some(PathEl::ClosePath)));
    assert!(path.segments().any(|segment| {
        let PathSeg::Line(line) = segment else {
            return false;
        };
        let (start, end) = ([line.p0.x, line.p0.y], [line.p1.x, line.p1.y]);
        distance(start, end) > 130. && distance_to_segment([169., 95.], start, end) < 5.
    }));
    assert!(
        path.segments()
            .any(|segment| matches!(segment, PathSeg::Cubic(_)))
    );
    for (feature, tolerance) in [
        ([399., 187.], 10.),
        ([330., 254.], 10.),
        ([337., 29.], 10.),
        ([82., 146.], 10.),
        ([452., 125.], 3.5), // Keep the rounded rim above the notch.
    ] {
        assert!(
            path.segments().any(|segment| (0..=60).any(|i| {
                let p = segment.eval(f64::from(i) / 60.);
                distance([p.x, p.y], feature) < tolerance
            })),
            "{feature:?} should remain close to the contour: {path:?}"
        );
    }
}

#[test]
fn stopping_midway_on_an_irregular_outline_regularizes_the_written_segment() {
    use kurbo::{ParamCurve, PathEl, PathSeg};

    let mut trace = reported_irregular_contour();
    trace.truncate(33);
    let start = trace[0];
    let end = *trace.last().unwrap();
    let result = recognize_ink(&[trace]);
    let Fit::Candidates(choices) = &result else {
        panic!("the open stroke should offer a conversion: {result:?}");
    };
    let [Figure::Contour(path)] = choices.as_slice() else {
        panic!("expected one open contour: {choices:?}");
    };
    assert!(!path.elements().contains(&PathEl::ClosePath));
    let first = path.segments().next().unwrap().start();
    let last = path.segments().last().unwrap().end();
    assert!(distance(start, [first.x, first.y]) < 3.);
    assert!(distance(end, [last.x, last.y]) < 3.);
    assert!(
        path.segments().any(|segment| {
            let PathSeg::Line(line) = segment else {
                return false;
            };
            let (a, b) = ([line.p0.x, line.p0.y], [line.p1.x, line.p1.y]);
            distance(a, b) > 130. && distance_to_segment([169., 95.], a, b) < 5.
        }),
        "the long diagonal should stay straight: {path:?}"
    );
    assert!(
        path.segments()
            .any(|segment| matches!(segment, PathSeg::Cubic(_)))
    );
}

#[test]
fn a_short_tail_past_where_the_pen_closed_an_irregular_outline_can_be_trimmed() {
    use kurbo::{ParamCurve, PathEl};

    let mut trace = reported_irregular_contour();
    let tip = [249., 31.];
    trace.push(tip);
    for _ in 0..2 {
        let fit = recognize_ink(std::slice::from_ref(&trace));
        let Fit::Candidates(choices) = &fit else {
            panic!("the extra ink should still offer a conversion: {fit:?}");
        };
        let [Figure::Contour(path)] = choices.as_slice() else {
            panic!("expected to recover the closed contour: {choices:?}");
        };
        assert!(path.elements().contains(&PathEl::ClosePath));
        assert!(path.segments().all(|segment| (0..=50).all(|i| {
            let p = segment.eval(f64::from(i) / 50.);
            distance(tip, [p.x, p.y]) > 14.
        })));
        trace.reverse();
    }
}

#[test]
fn a_separate_short_branch_does_not_prevent_the_triangle_outline_from_being_found() {
    let triangle = vec![
        [20., 95.],
        [65., 60.],
        [105., 33.],
        [141., 66.],
        [170., 95.],
        [107., 95.],
        [20., 95.],
    ];
    let mark = vec![[96., 95.], [94., 112.]];
    let (fit, perimeter) = recognize_ink_selection(&[triangle, mark]);
    assert!(
        matches!(&fit, Fit::Candidates(choices) if choices.iter().any(|figure| match figure {
            Figure::Triangle(_) => true,
            Figure::School { kind, .. } => kind.ends_with("_triangle"),
            _ => false,
        })),
        "{fit:?}"
    );
    assert_eq!(perimeter, Some(vec![0]), "the separate pen stroke survives");
}

#[test]
fn pen_lifts_in_one_irregular_perimeter_still_produce_a_single_outline() {
    use kurbo::PathEl;

    let trace = reported_irregular_contour();
    let runs = [
        trace[..=22].to_vec(),
        trace[44..].to_vec(),
        trace[22..=44].iter().rev().copied().collect(),
    ];
    assert!(matches!(
        recognize_ink(&runs),
        Fit::Candidates(choices) if matches!(choices.as_slice(), [Figure::Contour(_)])
    ));
    assert!(matches!(
        recognize_ink(&runs[..2]),
        Fit::Candidates(choices) if matches!(choices.as_slice(), [Figure::Contour(path)] if !path.elements().contains(&PathEl::ClosePath))
    ));
    let separate = [trace[..=7].to_vec(), trace[15..=22].to_vec()];
    assert!(matches!(recognize_ink(&separate), Fit::None));
}

#[test]
fn the_crossed_funnel_with_unequal_openings_fits_ink_and_worksheet_pixels() {
    // Centerline traced from the reported board, including the bowed diagonals.
    let outline = vec![
        [148., 53.],
        [163., 58.],
        [212., 86.],
        [258., 112.],
        [286., 127.],
        [247., 148.],
        [202., 173.],
        [148., 206.],
        [93., 245.],
        [55., 285.],
        [27., 316.],
        [21., 326.],
        [39., 333.],
        [122., 340.],
        [247., 345.],
        [328., 350.],
        [362., 350.],
        [358., 326.],
        [342., 302.],
        [302., 265.],
        [252., 221.],
        [202., 173.],
        [175., 144.],
        [165., 126.],
        [156., 89.],
        [148., 53.],
    ];
    let mut pixels = sampled_edges(&outline, false);
    pixels.sort_by(|a, b| a[1].total_cmp(&b[1]));
    for (source, fit) in [
        ("ink", recognize_ink(&[outline])),
        ("pixels", fit_outline(&pixels)),
    ] {
        let funnel = |figure: &Figure| matches!(figure, Figure::School { kind: "funnel", .. });
        assert!(
            match &fit {
                Fit::Certain(f) => funnel(f),
                Fit::Candidates(v) => v.iter().any(funnel),
                Fit::None => false,
            },
            "{source}: {fit:?}"
        );
    }
}

#[test]
fn a_clean_tilted_funnel_straightens_without_a_confirmation() {
    let vertices = [[85., 16.], [134., 33.], [27., 112.], [151., 157.]];
    let [a, b, c, d] = vertices;
    let strokes = [vec![d, a], vec![c, b], vec![a, b], vec![d, c]];
    let fit = recognize_ink(&strokes);
    assert!(
        matches!(&fit, Fit::Certain(Figure::School { kind: "funnel", pts, .. })
            if vertices.iter().all(|&v| pts.iter().any(|&p| distance(v, p) < 3.))),
        "{fit:?}"
    );
}

#[test]
fn a_funnel_with_nearly_equal_rims_is_recognized_even_when_the_sides_bow() {
    // Trace the second funnel report, including the top-left pen overshoot.
    let sides = [
        vec![[66., 67.], [116., 69.], [186., 72.], [249., 72.]],
        vec![
            [249., 72.],
            [227., 86.],
            [201., 104.],
            [174., 132.],
            [145., 163.],
            [112., 202.],
            [89., 239.],
            [70., 281.],
            [51., 334.],
            [31., 383.],
        ],
        vec![
            [32., 379.],
            [105., 379.],
            [181., 381.],
            [224., 381.],
            [239., 379.],
        ],
        vec![
            [239., 379.],
            [241., 352.],
            [235., 322.],
            [220., 280.],
            [188., 232.],
            [164., 193.],
            [145., 163.],
            [110., 124.],
            [79., 90.],
            [66., 60.],
        ],
    ];
    let mut pixels: Vec<_> = sides
        .iter()
        .flat_map(|side| sampled_edges(side, false))
        .collect();
    pixels.sort_by(|a, b| a[1].total_cmp(&b[1]));
    let mut reordered = sides.to_vec();
    reordered.reverse();
    reordered[1].reverse();
    for (source, result) in [
        ("joined", recognize_ink(&[sides.concat()])),
        ("separate", recognize_ink(&reordered)),
        ("pixels", fit_outline(&pixels)),
    ] {
        let funnel = |f: &Figure| matches!(f, Figure::School { kind: "funnel", .. });
        assert!(
            match &result {
                Fit::Certain(f) => funnel(f),
                Fit::Candidates(choices) => choices.iter().any(funnel),
                Fit::None => false,
            },
            "{source}: {result:?}"
        );
    }
}

#[test]
fn a_symmetric_funnel_needs_ink_across_both_rims() {
    let [a, b, c, d] = [[5., 5.], [95., 5.], [5., 90.], [95., 90.]];
    let sides = [vec![a, b], vec![b, c], vec![c, d], vec![d, a]];
    let funnel = |fit: &Fit| match fit {
        Fit::Certain(Figure::School { kind: "funnel", .. }) => true,
        Fit::Candidates(v) => v
            .iter()
            .any(|f| matches!(f, Figure::School { kind: "funnel", .. })),
        _ => false,
    };
    let fit = recognize_ink(&sides);
    assert!(matches!(fit, Fit::Certain(_)) && funnel(&fit), "{fit:?}");
    for open in [&sides[1..], &[sides[1].clone(), sides[3].clone()][..]] {
        let pixels: Vec<_> = open
            .iter()
            .flat_map(|side| sampled_edges(side, false))
            .collect();
        for fit in [recognize_ink(open), fit_outline(&pixels)] {
            assert!(!funnel(&fit), "{fit:?}");
        }
    }
}

#[test]
fn a_small_bend_on_one_side_of_a_standard_triangle_is_straightened() {
    let ink = [
        vec![[20., 95.], [60., 68.], [105., 34.]],
        vec![[105., 34.], [143., 64.], [169., 96.]],
        vec![[20., 95.], [100., 94.], [168., 95.]],
    ];
    let fit = recognize_ink(&ink);
    assert!(
        matches!(&fit, Fit::Certain(Figure::School { kind, pts, .. })
            if kind.ends_with("triangle") && pts.len() == 3),
        "{fit:?}"
    );
}

#[test]
fn a_wide_scalene_triangle_with_an_altitude_fits_its_three_straight_sides() {
    // Three independently drawn sides and the separate dashes from the report.
    let sides = [
        vec![
            [67., 230.],
            [134., 191.],
            [214., 156.],
            [291., 114.],
            [358., 81.],
            [419., 51.],
            [438., 39.],
        ],
        vec![
            [441., 31.],
            [457., 52.],
            [489., 79.],
            [538., 114.],
            [577., 146.],
            [616., 183.],
            [637., 205.],
            [648., 233.],
        ],
        vec![
            [67., 230.],
            [155., 230.],
            [230., 231.],
            [303., 231.],
            [375., 229.],
            [450., 226.],
            [508., 225.],
            [569., 230.],
            [615., 231.],
            [637., 236.],
        ],
    ];
    let dashed = [
        vec![[440., 42.], [443., 56.]],
        vec![[443., 75.], [443., 86.], [446., 103.]],
        vec![[442., 123.], [442., 138.], [440., 144.]],
        vec![[435., 153.], [435., 176.]],
        vec![[434., 187.], [434., 229.]],
    ];
    let solid = [vec![
        [440., 38.],
        [443., 80.],
        [441., 124.],
        [434., 188.],
        [434., 229.],
    ]];
    for (style, altitude) in [
        ("none", &[][..]),
        ("dashed", &dashed[..]),
        ("solid", &solid[..]),
    ] {
        let strokes = [altitude, &sides].concat();
        let mut pixels: Vec<_> = strokes
            .iter()
            .flat_map(|s| sampled_edges(s, false))
            .collect();
        pixels.sort_by(|a, b| a[1].total_cmp(&b[1]));
        for (source, fit) in [
            ("ink", recognize_ink(&strokes)),
            ("pixels", fit_outline(&pixels)),
        ] {
            let corners: &[Point] = match &fit {
                Fit::Certain(Figure::Triangle(v)) => v,
                Fit::Certain(Figure::School { kind, pts, .. }) if kind.ends_with("triangle") => pts,
                _ => panic!("{style} {source}: {fit:?}"),
            };
            assert_eq!(corners.len(), 3);
            for expected in [[67., 230.], [441., 34.], [647., 235.]] {
                assert!(
                    corners.iter().any(|&p| distance(p, expected) < 16.),
                    "{style} {source}: {corners:?}"
                );
            }
        }
    }
}

// A teacher draws the front square, then the receding edges and back face.
// The same independent coordinates also stand for unordered worksheet pixels.
#[test]
fn a_projected_cube_keeps_its_internal_edges_in_ink_and_pixels() {
    let faces = vec![
        vec![[11., 33.], [78., 33.], [78., 99.], [11., 99.], [11., 33.]],
        vec![[11., 33.], [36., 11.], [103., 11.], [78., 33.]],
        vec![[103., 11.], [103., 77.], [78., 99.]],
    ];
    let mut pixels: Vec<_> = faces.iter().flat_map(|s| sampled_edges(s, false)).collect();
    pixels.sort_by(|a, b| a[1].total_cmp(&b[1]));
    for fit in [recognize_ink(&faces), fit_outline(&pixels)] {
        assert!(
            format!("{fit:?}").contains("\"cube\""),
            "expected a cube, got {fit:?}"
        );
    }
}

#[test]
fn two_offset_triangular_faces_joined_at_each_vertex_offer_a_prism() {
    let [a, b, c] = [[18., 99.], [54., 25.], [99., 97.]];
    let [d, e, f] = [[46., 121.], [82., 47.], [127., 119.]];
    let strokes = [
        vec![a, b, c, a],
        vec![d, e, f, d],
        vec![a, d],
        vec![b, e],
        vec![c, f],
    ];
    let prism = |figure: &Figure| {
        matches!(
            figure,
            Figure::School {
                kind: "triangular_prism",
                ..
            }
        )
    };
    let fit = recognize_ink(&strokes);
    assert!(
        match &fit {
            Fit::Certain(f) => prism(f),
            Fit::Candidates(v) => v.iter().any(prism),
            Fit::None => false,
        },
        "{fit:?}"
    );
}

// Centerline sampled from a teacher's framed, rounded outline. The flattened base
// and pointed top support a triangle as well as a round interpretation.
#[test]
fn rounded_classroom_outline_offers_both_interpretations() {
    let outline = vec![
        [178., 183.],
        [243., 137.],
        [288., 92.],
        [298., 90.],
        [309., 98.],
        [369., 190.],
        [380., 229.],
        [380., 262.],
        [367., 287.],
        [338., 303.],
        [320., 308.],
        [241., 308.],
        [191., 293.],
        [174., 280.],
        [169., 260.],
        [169., 229.],
        [178., 183.],
    ];
    // Same outline at a different zoom, split at the base, drawn in reverse order.
    let moved: Vec<_> = outline
        .iter()
        .map(|p| [p[0] * 0.38 + 510., p[1] * 0.38 - 45.])
        .collect();
    let pieces = vec![
        moved[9..].iter().rev().copied().collect(),
        moved[..=9].to_vec(),
    ];
    for strokes in [vec![outline], pieces] {
        let fit = recognize_ink(&strokes);
        let Fit::Candidates(choices) = fit else {
            panic!("rounded outline should offer a choice without replacing the ink: {fit:?}")
        };
        assert!(
            choices.iter().any(|f| matches!(f, Figure::Triangle(_))),
            "{choices:?}"
        );
        assert!(
            choices.iter().any(|f| matches!(f, Figure::Oval { .. })),
            "{choices:?}"
        );
    }
}

#[test]
fn worksheet_circle_is_positioned_from_pixels_and_incomplete_arcs_are_retained() {
    let ring: Vec<_> = (0..180)
        .map(|n| {
            let a = n as f64 * std::f64::consts::TAU / 180.;
            [(68. + 32. * a.cos()).round(), (51. + 32. * a.sin()).round()]
        })
        .collect();
    assert!(
        matches!(fit_outline(&ring), Fit::Certain(Figure::Oval { center, radii, .. })
        if distance(center,[68.,51.]) < 1.5 && (radii[0]-32.).abs() < 1.5 && radii[0] == radii[1])
    );
    let result = fit_outline(&ring[..100]);
    assert!(
        matches!(&result,Fit::Candidates(v) if v.iter().any(|f|matches!(f,Figure::School{kind:"arc",..}))),
        "{result:?}"
    );
}

#[test]
fn diagonal_dashes_keep_the_drawn_direction_and_retraced_solid_joins_stay_solid() {
    let drawing = [
        vec![[98., 104.], [91., 96.], [82., 86.]],
        vec![[24., 28.], [32., 37.], [40., 45.]],
        vec![[54., 59.], [62., 65.], [72., 76.]],
    ];
    let fit = recognize_ink(&drawing);
    let Fit::Certain(Figure::DashedLine(dashes)) = &fit else {
        panic!("expected diagonal dashes: {fit:?}")
    };
    assert_eq!(dashes.len(), drawing.len());
    let [a, b] = dashes[0];
    for (dash, original) in dashes.iter().zip(&drawing) {
        for (&p, &q) in dash.iter().zip([&original[0], &original[2]]) {
            assert!(cross(a, b, p).abs() < 1e-8 && distance(p, q) < 2.);
        }
    }
    let two_dashes = [vec![[10., 40.], [30., 40.]], vec![[52., 40.], [80., 40.]]];
    assert!(
        matches!(recognize_ink(&two_dashes), Fit::Certain(Figure::DashedLine(v)) if v.len() == 2)
    );
    for next_start in [48., 50., 50.5] {
        let solid = [
            vec![[10., 40.], [50., 40.]],
            vec![[next_start, 40.], [95., 40.]],
        ];
        assert!(matches!(
            recognize_ink(&solid),
            Fit::Certain(Figure::Line(_))
        ));
    }
    let parallel_ticks: Vec<_> = [10., 22., 35., 48.]
        .into_iter()
        .map(|x| vec![[x, 39.], [x + 0.5, 42.]])
        .collect();
    assert!(!matches!(
        recognize_ink(&parallel_ticks),
        Fit::Certain(Figure::DashedLine(_))
    ));
}

#[test]
fn a_short_final_dash_or_a_small_overrun_does_not_fill_the_other_gaps() {
    let (_, guide) = reported_bowed_triangle();
    let small: Vec<_> = guide
        .iter()
        .map(|stroke| stroke.iter().map(|p| [p[0] * 0.2, p[1] * 0.2]).collect())
        .collect();
    assert!(
        matches!(recognize_ink(&small), Fit::Certain(Figure::DashedLine(v)) if v.len() == 7),
        "a short last dash at high zoom is still ink"
    );
    let ink =
        [[0., 15.], [14., 26.], [34., 41.], [86., 94.]].map(|ends| ends.map(|x| [x, 50.]).to_vec());
    assert!(
        matches!(recognize_ink(&ink), Fit::Certain(Figure::DashedLine(v)) if v.len() == 4),
        "one overlapping pen lift must not fill the gaps between other dashes"
    );
}

#[test]
fn an_open_line_and_separately_drawn_rectangle_keep_their_orientation() {
    let line = vec![[12., 68.], [35., 54.], [57., 42.], [89., 23.]];
    assert!(matches!(
        recognize_ink(&[line]),
        Fit::Certain(Figure::Line(_))
    ));
    let (a, b, c, d) = ([30., 20.], [126., 48.], [112., 96.], [16., 68.]);
    let sides = [vec![a, b], vec![d, c], vec![b, c], vec![a, d]];
    let Fit::Certain(Figure::Rectangle(corners)) = recognize_ink(&sides) else {
        panic!("expected a tilted rectangle")
    };
    for expected in [a, b, c, d] {
        assert!(corners.iter().any(|&p| distance(p, expected) < 3.0));
    }
}

#[test]
fn densely_sampled_pen_jitter_does_not_disqualify_a_line_or_a_closed_outline() {
    // The centerline stays within one page unit of the intended edge. Sampling
    // the small side-to-side motion more often must not turn it into a retrace.
    let edge = |a: Point, b: Point, steps: usize| -> Vec<Point> {
        let length = distance(a, b);
        let normal = [(a[1] - b[1]) / length, (b[0] - a[0]) / length];
        (0..=steps)
            .map(|i| {
                let p = interpolate(a, b, i as f64 / steps as f64);
                let jitter = if i == 0 || i == steps {
                    0.
                } else if i % 2 == 0 {
                    0.9
                } else {
                    -0.9
                };
                [p[0] + jitter * normal[0], p[1] + jitter * normal[1]]
            })
            .collect()
    };
    let (a, b, c, d) = ([30., 20.], [180., 40.], [170., 115.], [20., 95.]);
    for samples in [40, 160] {
        let top = edge(a, b, samples);
        let line = recognize_ink(std::slice::from_ref(&top));
        assert!(
            matches!(line, Fit::Certain(Figure::Line(_))),
            "{samples} samples: {line:?}"
        );
        let sides = [
            top,
            edge(d, c, samples),
            edge(b, c, samples / 2),
            edge(a, d, samples / 2),
        ];
        let rect = recognize_ink(&sides);
        assert!(
            matches!(rect, Fit::Certain(Figure::Rectangle(_))),
            "{samples} samples: {rect:?}"
        );
    }
}

#[test]
fn stopping_short_on_a_drawn_side_offers_the_polygon_for_confirmation() {
    let rectangle = vec![[0., 0.], [150., 0.], [150., 90.], [0., 90.], [0., 30.]];
    let triangle = vec![[0., 100.], [65., 0.], [150., 100.], [30., 100.]];
    let result = recognize_ink(&[rectangle]);
    assert!(
        matches!(&result, Fit::Candidates(v) if v.iter().any(|f| matches!(f, Figure::Rectangle(_)))),
        "{result:?}"
    );
    let result = recognize_ink(&[triangle]);
    assert!(
        matches!(&result, Fit::Candidates(v) if v.iter().any(|f| matches!(f, Figure::Triangle(_)))),
        "{result:?}"
    );

    // A missing fourth side should stay open, even though the two ends are close.
    let open_u = vec![[0., 0.], [150., 0.], [150., 30.], [0., 30.]];
    let result = recognize_ink(&[open_u]);
    assert!(
        matches!(&result, Fit::Candidates(choices) if matches!(choices.as_slice(), [Figure::Contour(path)]
            if !path.elements().contains(&kurbo::PathEl::ClosePath))),
        "{result:?}"
    );
}

#[test]
fn a_single_stroke_with_a_deep_notch_keeps_its_ordered_editable_corners() {
    // Looking from the middle of this U, one ray crosses several edges.
    let corners = [
        [20., 22.],
        [61., 24.],
        [60., 99.],
        [108., 98.],
        [110., 24.],
        [150., 21.],
        [151., 140.],
        [19., 138.],
    ];
    let mut outline = corners.to_vec();
    outline.push(corners[0]);
    for _ in 0..2 {
        let fit = recognize_ink(std::slice::from_ref(&outline));
        let Fit::Candidates(choices) = &fit else {
            panic!("expected an editable polygon choice: {fit:?}")
        };
        assert!(choices.iter().any(|f| matches!(f, Figure::School { kind: "polygon", pts, .. }
            if pts.len() == corners.len() && corners.iter().all(|&c| pts.iter().any(|&p| distance(p,c) < 4.)))), "{fit:?}");
        outline.reverse();
    }
}

// Exercise the public ink and unordered-pixel entry points. Per-point distortion,
// translation, raster quantization and reversed stroke order are independent of fitting.
#[test]
fn every_school_figure_has_a_fit_from_both_sources() {
    let mut failures = Vec::new();
    for t in school::CATALOG.iter() {
        let width = if t.key == "point" {
            1.
        } else {
            150. * t.aspect.min(1.7)
        };
        let height = width / t.aspect;
        let mut strokes: Vec<Vec<Point>> = t.variants[0]
            .iter()
            .map(|line| {
                let mut s: Vec<_> = line
                    .windows(2)
                    .flat_map(|v| {
                        let a = [110. + width * v[0][0], 75. + height * v[0][1]];
                        let b = [110. + width * v[1][0], 75. + height * v[1][1]];
                        let n = (distance(a, b) / 5.).ceil().max(1.) as usize;
                        (0..n).map(move |j| interpolate(a, b, j as f64 / n as f64))
                    })
                    .collect();
                let p = line.last().unwrap();
                s.push([110. + width * p[0], 75. + height * p[1]]);
                for p in &mut s {
                    p[0] += (p[1] * 0.092).sin() * 0.75;
                    p[1] += (p[0] * 0.067).cos() * 0.63
                }
                s
            })
            .collect();
        strokes.reverse();
        let mut pixels: Vec<_> = strokes
            .iter()
            .flatten()
            .map(|p| [p[0].round(), p[1].round()])
            .collect();
        pixels.sort_by(|a, b| a[1].total_cmp(&b[1]));
        for (source, fit) in [
            ("ink", recognize_ink(&strokes)),
            ("pixels", fit_outline(&pixels)),
        ] {
            let contains = |f: &Figure| matches!(f,Figure::School{kind,..} if *kind==t.key);
            let found = match &fit {
                Fit::Certain(f) => contains(f),
                Fit::Candidates(v) => v.iter().any(contains),
                _ => false,
            };
            if !found {
                failures.push(format!("{} {source}: {fit:?}", t.key));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn squared_and_parallel_constructions_snap_to_the_constraints_they_are_named_for() {
    let ink = vec![vec![
        [10., 15.],
        [108., 16.],
        [110., 113.],
        [9., 114.],
        [10., 15.],
    ]];
    let Fit::Certain(Figure::School {
        kind: "square",
        pts,
        ..
    }) = recognize_ink(&ink)
    else {
        panic!("square expected")
    };
    let sides: Vec<_> = (0..4).map(|i| distance(pts[i], pts[(i + 1) % 4])).collect();
    assert!(
        sides.iter().all(|s| (s - sides[0]).abs() < 1e-6),
        "a recognized square must have four equal sides"
    );
    let dot = (pts[1][0] - pts[0][0]) * (pts[2][0] - pts[1][0])
        + (pts[1][1] - pts[0][1]) * (pts[2][1] - pts[1][1]);
    assert!(dot.abs() < 1e-6);
    let trap = vec![vec![
        [0., 106.],
        [38., 5.],
        [117., 7.],
        [136., 102.],
        [0., 106.],
    ]];
    let Fit::Certain(Figure::School {
        kind: "trapezoid",
        pts,
        ..
    }) = recognize_ink(&trap)
    else {
        panic!("trapezoid expected")
    };
    let e = |i: usize| {
        [
            pts[(i + 1) % 4][0] - pts[i][0],
            pts[(i + 1) % 4][1] - pts[i][1],
        ]
    };
    let parallel = |a: Point, b: Point| (a[0] * b[1] - a[1] * b[0]).abs() < 1e-6;
    assert!(parallel(e(0), e(2)) || parallel(e(1), e(3)));
}

#[test]
fn an_unmarked_angle_with_unequal_arms_and_an_irregular_concave_polygon_are_editable() {
    // Measured in document space, with no guide arc or right-angle box.
    let angle = vec![[23., 16.], [90., 74.], [49., 81.]];
    let concave = vec![
        [17., 9.],
        [119., 18.],
        [66., 54.],
        [114., 106.],
        [20., 92.],
        [17., 9.],
    ];
    for (v, key) in [(angle, "acute_angle"), (concave, "polygon")] {
        let mut pixels = sampled_edges(&v, false);
        pixels.sort_by(|a, b| a[0].total_cmp(&b[0]));
        for fit in [recognize_ink(&[v.clone()]), fit_outline(&pixels)] {
            let has = |f: &Figure| matches!(f,Figure::School{kind,..}if *kind==key);
            assert!(
                match &fit {
                    Fit::Certain(f) => has(f),
                    Fit::Candidates(v) => v.iter().any(has),
                    _ => false,
                },
                "{key}: {fit:?}"
            );
        }
    }
}

#[test]
fn a_rounded_triangle_with_no_internal_edges_is_never_auto_converted_to_a_solid() {
    let vertices = [[25., 150.], [111., 17.], [211., 154.]];
    let mut stroke = Vec::new();
    for i in 0..3 {
        let (p, q, r) = (vertices[i], vertices[(i + 1) % 3], vertices[(i + 2) % 3]);
        let a = interpolate(p, r, 0.16);
        let b = interpolate(p, q, 0.16);
        for j in 0..10 {
            let t = j as f64 / 10.;
            stroke.push(interpolate(interpolate(a, p, t), interpolate(p, b, t), t));
        }
        for j in 0..12 {
            stroke.push(interpolate(b, interpolate(q, p, 0.16), j as f64 / 12.));
        }
    }
    stroke.push(stroke[0]);
    let check = |f: &Figure| {
        matches!(f, Figure::Triangle(_))
            || matches!(f,Figure::School{kind,..}if kind.ends_with("triangle"))
    };
    for fit in [recognize_ink(&[stroke.clone()]), fit_outline(&stroke)] {
        assert!(
            match &fit {
                Fit::Certain(f) => check(f),
                Fit::Candidates(v) => v.iter().any(check),
                Fit::None => false,
            },
            "{fit:?}"
        );
    }
}

#[test]
fn a_scalene_teaching_triangle_keeps_the_three_labeled_vertices() {
    let vertices = [[891., 100.], [757., 395.], [1065., 395.]];
    let paths = (0..3)
        .map(|i| vec![vertices[i], vertices[(i + 1) % 3]])
        .collect::<Vec<_>>();
    let fit = recognize_ink(&paths);
    assert!(
        matches!(&fit,Fit::Certain(Figure::School{kind:"acute_triangle",pts,..}) if vertices.iter().all(|&v|pts.iter().any(|&p|distance(v,p)<1.))),
        "{fit:?}"
    );
}

#[test]
fn a_spheres_equator_determines_its_orientation_when_the_silhouette_is_round() {
    let t = school::get("sphere").unwrap();
    let (s, c) = (-0.25_f64).sin_cos();
    let strokes: Vec<Vec<_>> = t.variants[2]
        .iter()
        .map(|path| {
            path.iter()
                .map(|[u, v]| {
                    let (x, y) = ((u - 0.5) * 160., (v - 0.5) * 160.);
                    [
                        320. + x * c - y * s + (0.08 * y).sin() * 1.1,
                        215. + x * s + y * c + (0.10 * x).cos() * 0.9,
                    ]
                })
                .collect()
        })
        .collect();
    let fit = recognize_ink(&strokes);
    let sphere = |f: &Figure| matches!(f, Figure::School { kind: "sphere", .. });
    assert!(
        match &fit {
            Fit::Certain(f) => sphere(f),
            Fit::Candidates(v) => v.iter().any(sphere),
            _ => false,
        },
        "{fit:?}"
    );
}

#[test]
fn mirrored_solids_with_an_omitted_back_edge_keep_their_interpretations() {
    let (s, c) = 0.20_f64.sin_cos();
    for t in school::CATALOG.iter().filter(|t| t.solid) {
        let variant = 1;
        let project = |[u, v]: Point| {
            let (x, y) = ((0.5 - u) * 160. * t.ratios[variant], (v - 0.5) * 160.);
            [
                320. + x * c - y * s + (0.08 * y).sin() * 1.1,
                215. + x * s + y * c + (0.10 * x).cos() * 0.9,
            ]
        };
        let paths: Vec<Vec<_>> = t.variants[variant]
            .iter()
            .map(|line| {
                let mut p: Vec<_> = line
                    .windows(2)
                    .flat_map(|pair| {
                        let n = (distance(project(pair[0]), project(pair[1])) / 3.)
                            .ceil()
                            .max(1.) as usize;
                        (0..n).map(move |i| {
                            project(interpolate(pair[0], pair[1], i as f64 / n as f64))
                        })
                    })
                    .collect();
                p.push(project(*line.last().unwrap()));
                p
            })
            .collect();
        let mut pixels: Vec<_> = paths
            .iter()
            .flatten()
            .map(|p| [p[0].round(), p[1].round()])
            .collect();
        pixels.sort_by(|a, b| a[1].total_cmp(&b[1]));
        for fit in [recognize_ink(&paths), fit_outline(&pixels)] {
            let correct = |f: &Figure| match f {
                // With all back edges omitted in this view the tetrahedron consists
                // of exactly three perimeter segments; only a triangle is observable.
                Figure::School { kind, .. } => {
                    *kind == t.key || (t.key == "triangular_pyramid" && kind.ends_with("triangle"))
                }
                Figure::Triangle(_) => t.key == "triangular_pyramid",
                _ => false,
            };
            assert!(
                match &fit {
                    Fit::Certain(f) => correct(f),
                    Fit::Candidates(v) => v.iter().any(correct),
                    _ => false,
                },
                "{}: {fit:?}",
                t.key
            );
        }
    }
}

fn oval_samples(center: Point, radii: Point, angle: f64) -> Vec<Point> {
    let (sn, cs) = angle.sin_cos();
    (0..=120)
        .map(|i| {
            let (s, c) = (std::f64::consts::TAU * i as f64 / 120.).sin_cos();
            [
                center[0] + cs * radii[0] * c - sn * radii[1] * s,
                center[1] + sn * radii[0] * c + cs * radii[1] * s,
            ]
        })
        .collect()
}

#[test]
fn a_tilted_ellipse_keeps_its_axes_and_a_near_circle_offers_two_distinct_fits() {
    let ellipse = oval_samples([200., 80.], [70., 33.], 0.62);
    let Fit::Certain(Figure::Oval {
        center,
        radii,
        angle,
    }) = recognize_ink(&[ellipse])
    else {
        panic!("expected an ellipse");
    };
    assert!(
        distance(center, [200., 80.]) < 1.
            && distance(radii, [70., 33.]) < 1.
            && (angle - 0.62).sin().abs() < 0.03
    );
    let near_circle = oval_samples([400., 220.], [100., 89.], 0.28);
    let Fit::Candidates(v) = recognize_ink(&[near_circle]) else {
        panic!("expected a circle and an ellipse");
    };
    assert!(
        v.iter()
            .any(|f| matches!(f,Figure::Oval{radii,..} if radii[0]==radii[1]))
    );
    assert!(
        v.iter()
            .any(|f| matches!(f,Figure::Oval{radii,..} if radii[0]-radii[1]>8.))
    );
}

#[test]
fn a_complete_loop_with_a_short_overtraced_seam_still_offers_a_circle() {
    let mut circle = oval_samples([140., 95.], [65., 65.], 0.);
    circle.extend_from_within(1..14);
    for _ in 0..2 {
        let fit = recognize_ink(std::slice::from_ref(&circle));
        let round =
            |figure: &Figure| matches!(figure, Figure::Oval { radii, .. } if radii[0] == radii[1]);
        assert!(
            match &fit {
                Fit::Certain(f) => round(f),
                Fit::Candidates(v) => v.iter().any(round),
                Fit::None => false,
            },
            "{fit:?}"
        );
        circle.reverse();
    }
}

#[test]
fn open_arcs_letters_scribbles_and_two_adjacent_loops_keep_the_original_marks() {
    let ring = oval_samples([100., 100.], [45., 45.], 0.);
    let arc = ring[12..106].to_vec();
    for fit in [recognize_ink(std::slice::from_ref(&arc)), fit_outline(&arc)] {
        assert!(
            matches!(fit,Fit::Candidates(ref choices) if choices.iter().any(|f|matches!(f,Figure::School{kind:"arc",..}))),
            "{fit:?}"
        );
    }
    let letter_a = [
        vec![[0., 100.], [38., 0.], [76., 100.]],
        vec![[15., 65.], [60., 65.]],
    ];
    let crossing = [vec![[5., 5.], [95., 90.]], vec![[5., 90.], [95., 5.]]];
    let double_lap = [ring.iter().chain(ring.iter()).copied().collect()];
    for strokes in [&letter_a[..], &crossing[..], &double_lap[..]] {
        assert!(matches!(recognize_ink(strokes), Fit::None));
    }
    let other = oval_samples([194., 100.], [43., 41.], 0.);
    let two = [ring.clone(), other];
    assert!(matches!(recognize_ink(&two), Fit::None));
    assert!(matches!(fit_outline(&two.concat()), Fit::None));
    let mut annotated = ring;
    annotated.extend((0..40).map(|i| [80. + i as f64, 100.]));
    let result = fit_outline(&annotated);
    assert!(matches!(result, Fit::None), "{result:?}");
}

#[test]
fn two_separate_closed_boxes_do_not_suggest_a_solid() {
    let left = vec![[5., 38.], [52., 39.], [52., 96.], [5., 95.], [5., 38.]];
    let right = vec![[91., 36.], [140., 38.], [139., 96.], [90., 95.], [91., 36.]];
    let fit = recognize_ink(&[left, right]);
    assert!(matches!(fit, Fit::None), "{fit:?}");
}

#[test]
fn four_overshot_sides_and_a_short_repair_stroke_offer_one_rectangle() {
    let mut strokes = vec![
        vec![
            [10., 30.],
            [41., 27.],
            [74., 31.],
            [106., 28.],
            [133., 33.],
            [163., 34.],
        ],
        vec![
            [149., 23.],
            [156., 52.],
            [151., 72.],
            [155., 108.],
            [157., 132.],
        ],
        vec![
            [164., 115.],
            [132., 122.],
            [99., 118.],
            [72., 124.],
            [42., 118.],
            [9., 115.],
        ],
        vec![[24., 129.], [18., 99.], [24., 70.], [20., 49.], [26., 22.]],
        vec![[109., 28.], [119., 32.], [132., 30.], [146., 35.]],
    ];
    let fit = recognize_ink(&strokes);
    assert!(
        matches!(&fit, Fit::Candidates(v) if v.iter().any(|f| matches!(f, Figure::Rectangle(_)))),
        "{fit:?}"
    );
    // A separate mark in the middle is part of the selection and must survive.
    strokes.push(vec![[58., 75.], [97., 76.]]);
    let fit = recognize_ink(&strokes);
    assert!(matches!(fit, Fit::None), "{fit:?}");
}

// Three independently drawn sides, in drawing order and at different speeds.
#[test]
fn three_pen_strokes_form_one_triangle() {
    let ink = vec![
        vec![[12., 82.], [38., 38.], [58., 12.]],
        vec![[114., 83.], [91., 53.], [59., 13.]],
        vec![[13., 83.], [62., 83.], [113., 84.]],
    ];
    let fit = recognize_ink(&ink);
    assert!(
        matches!(&fit,Fit::Certain(Figure::School{kind,pts,..}) if kind.ends_with("triangle") && pts.len()==3),
        "{fit:?}"
    );
}
