use super::*;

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
        let Fit::Candidates(choices) = recognize_ink(&strokes) else {
            panic!("rounded outline should offer a choice without replacing the ink")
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
    assert!(matches!(fit_outline(&ring[..100]), Fit::None));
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
fn open_arcs_letters_scribbles_and_two_adjacent_loops_keep_the_original_marks() {
    let ring = oval_samples([100., 100.], [45., 45.], 0.);
    let arc = ring[12..106].to_vec();
    assert!(matches!(
        recognize_ink(std::slice::from_ref(&arc)),
        Fit::None
    ));
    assert!(matches!(fit_outline(&arc), Fit::None));
    let letter_a = [
        vec![[0., 100.], [38., 0.], [76., 100.]],
        vec![[15., 65.], [60., 65.]],
    ];
    let crossing = [vec![[5., 5.], [95., 90.], [5., 90.], [95., 5.], [5., 5.]]];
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
    assert!(matches!(fit_outline(&annotated), Fit::None));
}

// Three independently drawn sides, in drawing order and at different speeds.
#[test]
fn three_pen_strokes_form_one_triangle() {
    let ink = vec![
        vec![[12., 82.], [38., 38.], [58., 12.]],
        vec![[114., 83.], [91., 53.], [59., 13.]],
        vec![[13., 83.], [62., 83.], [113., 84.]],
    ];
    assert!(matches!(
        recognize_ink(&ink),
        Fit::Certain(Figure::Triangle(_))
    ));
}
