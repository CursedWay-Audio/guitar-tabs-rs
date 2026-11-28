use super::*;
use crate::fixtures;

#[test]
fn retune_rejects_a_track_outside_the_document_instead_of_panicking() {
    let tuning = fixtures::TUNING_DROP_D;
    let original = fixtures::power_chords();
    let missing = original.tracks.len();

    let mut doc = original.clone();
    let error = retune_preserve_pitch(&mut doc, missing, &tuning).unwrap_err();
    assert!(matches!(error, PitchError::InvalidSelection(_)), "{error}");
    assert_eq!(
        doc, original,
        "a rejected retune must not change the document"
    );

    let mut doc = original.clone();
    let error = retune_preserve_fingering(&mut doc, missing, &tuning).unwrap_err();
    assert!(matches!(error, PitchError::InvalidSelection(_)), "{error}");
    assert_eq!(
        doc, original,
        "a rejected retune must not change the document"
    );
}
