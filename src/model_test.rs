use super::*;

#[test]
fn tempo_at_uses_the_latest_change_at_or_before_the_bar() {
    let document = crate::fixtures::tempo_changes();
    // Changes: bar 0 -> 105, bar 2 -> 72, bar 4 -> 160.
    let tempi: Vec<Option<f64>> = (0..6).map(|bar| document.tempo_at(bar)).collect();
    assert_eq!(
        tempi,
        vec![
            Some(105.0),
            Some(105.0),
            Some(72.0),
            Some(72.0),
            Some(160.0),
            Some(160.0)
        ]
    );
}

#[test]
fn tempo_at_is_unknown_before_the_first_change() {
    let mut document = crate::fixtures::tempo_changes();
    document.tempo_map.remove(0);
    assert_eq!(document.tempo_at(1), None);
    assert_eq!(document.tempo_at(2), Some(72.0));
}

#[test]
fn string_zero_is_the_lowest_string() {
    // The doc on `Note::string` promises this; `open_pitch` implements it.
    let tuning = [40, 45, 50, 55, 59, 64];
    assert_eq!(open_pitch(&tuning, 0), Some(40));
    assert_eq!(open_pitch(&tuning, 5), Some(64));
}

#[test]
fn lyric_lines_resolve_by_track_bar_and_sounding_beat() {
    let mut doc = crate::fixtures::power_chords();
    let id = doc.master_bars[1].bar_ids[0] as u32;
    let bar = doc.bars.iter_mut().find(|bar| bar.id == id).unwrap();
    let mut rest = bar.voices[0].beats[0].clone();
    rest.notes.clear();
    bar.voices[0].beats.insert(0, rest);

    let edited = doc
        .with_lyric_lines(
            0,
            vec![
                LyricLine {
                    start_bar: 1,
                    text: "riv-er  sky".into(),
                },
                LyricLine {
                    start_bar: 1,
                    text: "one".into(),
                },
            ],
        )
        .unwrap();
    assert!(doc.lyric_lines(0).is_empty());
    let resolved = edited.lyrics_by_beat(0);
    assert_eq!(resolved[&(1, 0, 1)], ["riv", "one"]);
    assert_eq!(resolved[&(1, 0, 2)], ["er"]);
    assert!(!resolved.contains_key(&(1, 0, 0)));
    assert!(edited.lyrics_by_beat(99).is_empty());
}

fn drum_note(articulation: Option<i32>, midi: Option<i32>) -> Note {
    Note {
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

#[test]
fn a_beat_without_a_pick_stroke_keeps_its_json_and_one_with_it_round_trips() {
    let beat = crate::fixtures::power_chords().bars[0].voices[0].beats[0].clone();
    assert_eq!(beat.pick_stroke, None);
    let json = serde_json::to_string(&beat).unwrap();
    assert!(
        !json.contains("pick_stroke"),
        "no stroke, no key, so older JSON stays byte-identical: {json}"
    );
    assert_eq!(serde_json::from_str::<Beat>(&json).unwrap(), beat);
    for stroke in [PickStroke::Down, PickStroke::Up] {
        let marked = Beat {
            pick_stroke: Some(stroke),
            ..beat.clone()
        };
        let json = serde_json::to_string(&marked).unwrap();
        assert_eq!(serde_json::from_str::<Beat>(&json).unwrap(), marked);
    }
}
