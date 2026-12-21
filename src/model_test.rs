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
