use super::*;

#[cfg(feature = "midi")]
#[test]
fn export_midi_reports_bytes_that_are_not_a_gp_file() {
    assert!(export_midi(b"not a guitar pro file").is_err());
}

#[test]
fn transpose_with_retunes_a_drop_b_file_that_cannot_follow_down_a_tone() {
    use crate::facade::pitch::{self, OffFretboard};
    let mut document = crate::fixtures::power_chords();
    pitch::retune_preserve_fingering(&mut document, 0, "Drop B").expect("drop B");
    let bytes = write(&document).expect("write");

    let error = transpose_with(&bytes, -2, OffFretboard::Strict).unwrap_err();
    assert!(error.to_string().contains("Unplayable"), "{error}");

    let (output, retuned) = transpose_with(&bytes, -2, OffFretboard::Retune).expect("retune");
    assert_eq!(retuned, vec![0]);
    let transposed = read(&output).expect("read");
    assert_eq!(
        pitch::preset_name_for_tuning(&transposed.tracks[0].tuning),
        Some("Drop A")
    );
}
