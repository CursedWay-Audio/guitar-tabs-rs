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

/// Gives the first track a capo, keeping every written fret relative to it:
/// the sounding pitch moves up by `capo`, the fingering stays.
fn with_capo(capo: i32) -> Document {
    let mut doc = fixtures::power_chords();
    doc.tracks[0].capo = capo;
    let tuning = doc.tracks[0].tuning.clone();
    for note in doc.bars.iter_mut().flat_map(|bar| {
        bar.voices
            .iter_mut()
            .flat_map(|v| v.beats.iter_mut())
            .flat_map(|b| b.notes.iter_mut())
    }) {
        if let (Some(string), Some(fret)) = (note.string, note.fret) {
            note.midi = crate::model::open_pitch(&tuning, string).map(|open| open + capo + fret);
        }
    }
    doc
}

fn fretted_notes(doc: &Document) -> Vec<(u32, i32, i32)> {
    doc.bars
        .iter()
        .flat_map(|bar| &bar.voices)
        .flat_map(|v| &v.beats)
        .flat_map(|b| &b.notes)
        .filter_map(|n| Some((n.string?, n.fret?, n.midi?)))
        .collect()
}

#[test]
fn retuning_to_keep_the_pitch_counts_frets_from_the_capo() {
    let mut doc = with_capo(2);
    let before = fretted_notes(&doc);
    assert!(!before.is_empty());
    retune_preserve_pitch(&mut doc, 0, &fixtures::TUNING_DROP_D).unwrap();
    assert_eq!(doc.tracks[0].capo, 2, "the capo stays on the track");
    for ((string, _, midi), (s, fret, m)) in before.iter().zip(fretted_notes(&doc)) {
        assert_eq!((*string, *midi), (s, m), "string and pitch are kept");
        let open = fixtures::TUNING_DROP_D[s as usize];
        assert_eq!(open + 2 + fret, m, "open string + capo + fret is the pitch");
    }
}

#[test]
fn retuning_a_capoed_track_to_another_tuning_keeps_the_pitch() {
    // Every string a semitone lower than drop D: each fret moves up by one and stays playable.
    const DOWN_ONE: [i32; 6] = [37, 44, 49, 54, 58, 63];
    let mut doc = with_capo(2);
    let before = fretted_notes(&doc);
    assert!(!before.is_empty());
    retune_preserve_pitch(&mut doc, 0, &DOWN_ONE[..]).unwrap();
    assert_eq!(doc.tracks[0].capo, 2, "the capo stays on the track");
    for ((string, fret, midi), (s, f, m)) in before.iter().zip(fretted_notes(&doc)) {
        assert_eq!((*string, *midi), (s, m), "string and pitch are kept");
        assert_eq!(f, fret + 1, "the fret follows the lower tuning");
        assert_eq!(
            DOWN_ONE[s as usize] + 2 + f,
            m,
            "new open string + capo + fret is the pitch"
        );
    }
}

#[test]
fn retuning_to_keep_the_fingering_counts_the_capo_in_the_pitch() {
    let mut doc = with_capo(3);
    let before = fretted_notes(&doc);
    retune_preserve_fingering(&mut doc, 0, &fixtures::TUNING_DROP_D).unwrap();
    assert_eq!(doc.tracks[0].capo, 3, "the capo stays on the track");
    for ((string, fret, _), (s, f, midi)) in before.iter().zip(fretted_notes(&doc)) {
        assert_eq!((*string, *fret), (s, f), "string and fret are kept");
        let open = fixtures::TUNING_DROP_D[s as usize];
        assert_eq!(midi, open + 3 + f, "open string + capo + fret is the pitch");
    }
}
