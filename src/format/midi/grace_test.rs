use super::prior_grace_span;

#[test]
fn a_chord_grace_uses_its_time_span_once() {
    let positions = [100, 160, 100, 160];

    assert_eq!(
        prior_grace_span(&[(0, 1), (2, 3)], |index| positions[index]),
        60
    );
}

#[test]
fn consecutive_graces_include_their_gapless_total_span() {
    let positions = [40, 100, 100, 160];

    assert_eq!(
        prior_grace_span(&[(0, 1), (2, 3)], |index| positions[index]),
        120
    );
}
