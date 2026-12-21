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

/// Power chords fretted on drop B: the low string is played open, so a
/// chromatic shift down cannot follow on the fretboard.
fn drop_b(capo: i32) -> Document {
    let mut doc = with_capo(capo);
    retune_preserve_fingering(&mut doc, 0, "Drop B").unwrap();
    assert!(
        fretted_notes(&doc).iter().any(|(_, fret, _)| *fret == 0),
        "the fixture plays open strings"
    );
    doc
}

fn track_notes(doc: &Document, track: usize) -> Vec<(u32, i32, i32)> {
    doc.master_bars
        .iter()
        .filter_map(|master| master.bar_ids.get(track))
        .filter_map(|id| {
            doc.bars
                .iter()
                .find(|bar| i64::from(bar.id) == i64::from(*id))
        })
        .flat_map(|bar| &bar.voices)
        .flat_map(|v| &v.beats)
        .flat_map(|b| &b.notes)
        .filter_map(|n| Some((n.string?, n.fret?, n.midi?)))
        .collect()
}

#[test]
fn strict_transpose_still_refuses_a_note_that_falls_off_the_fretboard() {
    let original = drop_b(0);
    let mut doc = original.clone();
    let error = transpose(&mut doc, -2).unwrap_err();
    assert!(matches!(error, PitchError::Unplayable { .. }), "{error}");

    let mut doc = original.clone();
    let error = transpose_with(&mut doc, -2, OffFretboard::Strict).unwrap_err();
    assert!(
        matches!(error, PitchError::Unplayable { track: 0, .. }),
        "{error}"
    );
    assert_eq!(
        doc, original,
        "a refused transpose leaves the document as it was"
    );
}

#[test]
fn transposing_drop_b_down_a_tone_retunes_the_track_to_drop_a_and_keeps_the_frets() {
    let original = drop_b(0);
    let mut doc = original.clone();
    let retuned = transpose_with(&mut doc, -2, OffFretboard::Retune).unwrap();
    assert_eq!(
        retuned,
        vec![0],
        "the track whose frets cannot follow is named"
    );
    assert_eq!(
        doc.tracks[0].tuning,
        resolve_tuning_preset("Drop A").unwrap().pitches,
        "every string moves down a tone"
    );
    let before = fretted_notes(&original);
    let after = fretted_notes(&doc);
    assert_eq!(before.len(), after.len());
    for ((string, fret, midi), (s, f, m)) in before.into_iter().zip(after) {
        assert_eq!((string, fret), (s, f), "string and fret are kept");
        assert_eq!(m, midi - 2, "the sounding pitch moves down a tone");
    }
}

#[test]
fn retuning_on_transpose_keeps_the_capo_and_counts_it_in_the_pitch() {
    let mut doc = drop_b(2);
    transpose_with(&mut doc, -2, OffFretboard::Retune).unwrap();
    assert_eq!(doc.tracks[0].capo, 2, "the capo stays on the track");
    for (string, fret, midi) in fretted_notes(&doc) {
        let open = doc.tracks[0].tuning[string as usize];
        assert_eq!(
            open + 2 + fret,
            midi,
            "open string + capo + fret is the pitch"
        );
    }
}

#[test]
fn a_track_whose_frets_can_follow_is_transposed_as_before() {
    for semitones in [2, -2] {
        // Power chords three frets up: no note is played below the third fret.
        let mut original = fixtures::power_chords();
        transpose(&mut original, 3).unwrap();
        let mut expected = original.clone();
        transpose(&mut expected, semitones).unwrap();
        let mut doc = original;
        let retuned = transpose_with(&mut doc, semitones, OffFretboard::Retune).unwrap();
        assert!(retuned.is_empty(), "no tuning moves at {semitones}");
        assert_eq!(
            doc, expected,
            "the frets follow the interval at {semitones}"
        );
    }
}

#[test]
fn only_the_track_that_cannot_follow_is_retuned() {
    // A second drop-B track played three frets higher can follow a tone down.
    let mut original = drop_b(0);
    let higher = crate::edits::clone_track(&mut original, 0).unwrap();
    let end = original.master_bars.len() - 1;
    transpose_track(&mut original, higher, 0, end, 3).unwrap();
    let mut doc = original.clone();
    let retuned = transpose_with(&mut doc, -2, OffFretboard::Retune).unwrap();
    assert_eq!(retuned, vec![0], "only the open-string track is retuned");
    assert_eq!(
        doc.tracks[higher].tuning, original.tracks[higher].tuning,
        "the higher track keeps its tuning"
    );
    let mut expected = original;
    transpose_track(&mut expected, higher, 0, end, -2).unwrap();
    assert_eq!(
        track_notes(&doc, higher),
        track_notes(&expected, higher),
        "the higher track's frets follow the interval"
    );
}

#[test]
fn retuning_below_the_lowest_midi_pitch_is_an_invalid_tuning() {
    let mut original = drop_b(0);
    retune_preserve_fingering(&mut original, 0, &[1, 42, 47, 52, 56, 61][..]).unwrap();
    let mut doc = original.clone();
    let error = transpose_with(&mut doc, -2, OffFretboard::Retune).unwrap_err();
    assert_eq!(error, PitchError::InvalidTuning);
    assert_eq!(
        doc, original,
        "a refused transpose leaves the document as it was"
    );
}

#[test]
fn retuning_on_transpose_leaves_percussion_alone() {
    let original = fixtures::drum_patterns();
    let mut doc = original.clone();
    let retuned = transpose_with(&mut doc, -2, OffFretboard::Retune).unwrap();
    assert!(retuned.is_empty());
    assert_eq!(doc, original);
}
