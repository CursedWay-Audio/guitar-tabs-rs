use super::*;

#[cfg(feature = "midi")]
#[test]
fn export_midi_reports_bytes_that_are_not_a_gp_file() {
    assert!(export_midi(b"not a guitar pro file").is_err());
}

#[cfg(feature = "midi")]
#[test]
fn export_midi_with_applies_the_percussion_map_to_gp_bytes() {
    let document = crate::fixtures::drum_patterns();
    let bytes = write(&document).expect("writes GP");
    let map = crate::percussion::PercussionMap {
        articulations: Default::default(),
        roles: [(crate::percussion::DrumRole::Kick, 24)].into(),
    };
    assert_eq!(
        export_midi_with(&bytes, None).expect("exports"),
        export_midi(&bytes).expect("exports")
    );
    assert_eq!(
        export_midi_with(&bytes, Some(&map)).expect("exports"),
        crate::format::midi::write_with(&read(&bytes).expect("reads"), Some(&map))
    );
    assert_ne!(
        export_midi_with(&bytes, Some(&map)).expect("exports"),
        export_midi(&bytes).expect("exports")
    );
    assert!(export_midi_with(b"not a guitar pro file", Some(&map)).is_err());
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

#[test]
fn restring_moves_a_track_to_seven_strings_in_gp_bytes() {
    use crate::facade::pitch::RestringMode;
    let bytes = write(&crate::fixtures::power_chords()).expect("write");
    let b_standard = [35, 40, 45, 50, 55, 59, 64];

    let output = restring(&bytes, 0, &b_standard, RestringMode::Transpose).expect("restring");
    assert_eq!(read(&output).expect("read").tracks[0].tuning, b_standard);

    let error = restring(&bytes, 5, &b_standard, RestringMode::Transpose).unwrap_err();
    assert!(error.to_string().contains("InvalidSelection"), "{error}");
}
