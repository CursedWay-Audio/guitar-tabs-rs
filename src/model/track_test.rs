use super::super::*;

fn drum_note(articulation: Option<i32>, midi: Option<i32>) -> Note {
    Note {
        origin: None,
        id: 0,
        midi,
        string: None,
        fret: None,
        articulation,
        techniques: Vec::new(),
    }
}

/// The drum fixture's track with a file kit: slot 70 sounds the bass drum.
fn kit_track() -> Track {
    let mut track = crate::fixtures::drum_patterns().tracks[0].clone();
    track.percussion_articulations = crate::percussion::articulation(70, 36)
        .into_iter()
        .collect();
    track
}

#[test]
fn a_track_with_no_tuning_or_an_all_zero_tuning_is_percussion() {
    let mut track = crate::fixtures::drum_patterns().tracks[0].clone();
    assert!(track.tuning.is_empty());
    assert!(track.is_percussion());
    track.tuning = vec![0; 6];
    assert!(track.is_percussion(), "six zero strings are a drum staff");
    let guitar = &crate::fixtures::power_chords().tracks[0];
    assert!(!guitar.is_percussion());
    let mut one_open_string = guitar.clone();
    one_open_string.tuning[0] = 0;
    assert!(!one_open_string.is_percussion(), "only an all-zero tuning");
}

#[test]
fn a_mapped_kit_index_sounds_its_mapping() {
    let track = kit_track();
    assert_eq!(track.drum_key(&drum_note(Some(70), None)), Some(36));
    // The kit wins over a stale pitch on the note.
    assert_eq!(track.drum_key(&drum_note(Some(70), Some(38))), Some(36));
}

#[test]
fn an_unmapped_index_on_a_track_with_a_kit_is_not_a_general_midi_key() {
    let track = kit_track();
    // 38 is a kit slot of this track, not the GM snare: the kit does not say what it plays.
    assert_eq!(track.drum_key(&drum_note(Some(38), None)), None);
    // The note's own pitch still names the drum.
    assert_eq!(track.drum_key(&drum_note(Some(38), Some(42))), Some(42));
}

#[test]
fn an_index_on_a_track_without_a_kit_is_its_general_midi_key() {
    let track = crate::fixtures::drum_patterns().tracks[0].clone();
    assert!(track.percussion_articulations.is_empty());
    assert_eq!(track.drum_key(&drum_note(Some(38), None)), Some(38));
    assert_eq!(track.drum_key(&drum_note(Some(38), Some(40))), Some(40));
    // Outside the General MIDI percussion keys an index names no drum.
    assert_eq!(track.drum_key(&drum_note(Some(90), None)), None);
    assert_eq!(track.drum_key(&drum_note(None, Some(128))), None);
    assert_eq!(track.drum_key(&drum_note(None, None)), None);
}
