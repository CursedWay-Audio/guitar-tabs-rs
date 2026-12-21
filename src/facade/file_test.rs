#[cfg(feature = "midi")]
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
