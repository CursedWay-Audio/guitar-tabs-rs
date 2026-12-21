use super::*;

#[test]
fn generated_scores_start_without_lyrics() {
    let doc = power_chords();
    assert!(doc.lyric_lines(0).is_empty());
    assert!(doc.lyrics_by_beat(0).is_empty());
}

#[test]
fn chord_diagram_beats_sound_what_their_diagrams_show() {
    let doc = chord_diagrams();
    let beats: Vec<_> = doc
        .bars
        .iter()
        .flat_map(|bar| &bar.voices)
        .flat_map(|voice| &voice.beats)
        .collect();
    let names: Vec<_> = beats
        .iter()
        .map(|beat| beat.chord_diagram.as_ref().map(|d| d.name.as_str()))
        .collect();
    assert_eq!(
        names,
        [Some("E5"), Some("A5"), Some("G5"), None, Some("E5")]
    );
    for beat in &beats {
        let Some(diagram) = &beat.chord_diagram else {
            continue;
        };
        let shown: Vec<_> = (0u32..)
            .zip(&diagram.frets)
            .filter_map(|(string, fret)| Some((Some(string), Some((*fret)?))))
            .collect();
        let played: Vec<_> = beat.notes.iter().map(|n| (n.string, n.fret)).collect();
        assert_eq!(played, shown, "{}", diagram.name);
    }
    assert!(all().iter().any(|(name, _)| *name == "chord_diagrams"));
}
