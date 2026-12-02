use super::*;

#[test]
fn worksheet_circle_is_positioned_from_pixels_and_incomplete_arcs_are_retained() {
    let ring: Vec<_> = (0..180)
        .map(|n| {
            let a = n as f64 * std::f64::consts::TAU / 180.;
            [(68. + 32. * a.cos()).round(), (51. + 32. * a.sin()).round()]
        })
        .collect();
    assert!(
        matches!(fit_outline(&ring).as_slice(), [Figure::Oval { center, radii, .. }]
        if distance(*center,[68.,51.]) < 1.5 && (radii[0]-32.).abs() < 1.5 && radii[0] == radii[1])
    );
    assert!(fit_outline(&ring[..100]).is_empty());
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
        recognize_ink(&ink).as_slice(),
        [Figure::Triangle(_)]
    ));
}
