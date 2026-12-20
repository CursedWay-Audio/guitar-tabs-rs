use super::*;

fn snares(doc: &Document) -> (usize, usize) {
    let notes = doc
        .bars
        .iter()
        .flat_map(|bar| &bar.voices)
        .flat_map(|voice| &voice.beats)
        .flat_map(|beat| &beat.notes);
    let keys: Vec<_> = notes.map(|note| doc.tracks[0].drum_key(note)).collect();
    (
        keys.iter().filter(|key| **key == Some(38)).count(),
        keys.iter().filter(|key| **key == Some(42)).count(),
    )
}

#[test]
fn climax_texture_reaches_a_six_zero_drum_track() {
    let mut doc = crate::fixtures::drum_patterns();
    doc.tracks[0].tuning = vec![0; 6];
    let before = snares(&doc);
    let bars = doc.master_bars.len();
    apply_climax_texture(&mut doc, 0, bars);
    let after = snares(&doc);
    assert!(after.0 < before.0, "every other snare turns into a hi-hat");
    assert_eq!(after.0 + after.1, before.0 + before.1);
}

#[test]
fn climax_texture_finds_snares_through_a_file_kit_and_writes_a_hat_it_plays() {
    let mut doc = crate::fixtures::drum_patterns();
    // Slot 1 sounds the snare and slot 2 the closed hi-hat; 38 and 42 are not slots.
    doc.tracks[0].percussion_articulations = [(1, 38), (2, 42), (3, 36), (4, 51), (5, 49)]
        .into_iter()
        .filter_map(|(slot, midi)| crate::percussion::articulation(slot, midi))
        .collect();
    for note in doc
        .bars
        .iter_mut()
        .flat_map(|bar| &mut bar.voices)
        .flat_map(|voice| &mut voice.beats)
        .flat_map(|beat| &mut beat.notes)
    {
        let slot = doc.tracks[0]
            .percussion_articulations
            .iter()
            .find(|mapping| Some(i32::from(mapping.midi)) == note.midi)
            .map(|mapping| mapping.raw_id);
        if slot.is_some() {
            note.articulation = slot;
            note.midi = None;
        }
    }
    let before = snares(&doc);
    let bars = doc.master_bars.len();
    apply_climax_texture(&mut doc, 0, bars);
    let after = snares(&doc);
    assert!(after.0 < before.0, "{before:?} -> {after:?}");
    assert_eq!(
        after.0 + after.1,
        before.0 + before.1,
        "the hats are slot 2"
    );
}
