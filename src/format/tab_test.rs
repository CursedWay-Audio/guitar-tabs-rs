use super::*;

#[test]
fn a_track_with_six_zero_strings_is_a_percussion_staff() {
    let mut doc = crate::fixtures::drum_patterns();
    assert!(track(&doc, 0).expect("tab").tracks[0].percussion);
    doc.tracks[0].tuning = vec![0; 6];
    assert!(
        track(&doc, 0).expect("tab").tracks[0].percussion,
        "the same rule as the GP writer and the ASCII renderer"
    );
    assert!(
        !track(&crate::fixtures::power_chords(), 0)
            .expect("tab")
            .tracks[0]
            .percussion
    );
}
