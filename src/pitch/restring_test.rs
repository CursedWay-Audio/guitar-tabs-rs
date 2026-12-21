use super::*;
use crate::fixtures;
use crate::model::open_pitch;

const B_STANDARD_7: [i32; 7] = [35, 40, 45, 50, 55, 59, 64];
const E_STANDARD_6: [i32; 6] = fixtures::TUNING_E_STANDARD;
const E_STANDARD_8: [i32; 8] = [30, 35, 40, 45, 50, 55, 59, 64];
const BASS_5: [i32; 5] = [23, 28, 33, 38, 43];

/// `(string, fret, midi)` of every note, in document order.
fn notes(doc: &Document) -> Vec<(u32, i32, i32)> {
    doc.bars
        .iter()
        .flat_map(|bar| &bar.voices)
        .flat_map(|voice| &voice.beats)
        .flat_map(|beat| &beat.notes)
        .map(|n| (n.string.unwrap(), n.fret.unwrap(), n.midi.unwrap()))
        .collect()
}

fn midis(doc: &Document) -> Vec<i32> {
    notes(doc).into_iter().map(|(_, _, m)| m).collect()
}

fn e_standard_power_chords() -> Document {
    let mut doc = fixtures::power_chords();
    crate::pitch::retune_preserve_fingering(&mut doc, 0, &E_STANDARD_6).unwrap();
    doc
}

/// Every note sounds its string's open pitch plus its fret, and no beat uses a string twice.
fn assert_consistent(doc: &Document) {
    let tuning = &doc.tracks[0].tuning;
    for beat in doc
        .bars
        .iter()
        .flat_map(|b| &b.voices)
        .flat_map(|v| &v.beats)
    {
        let mut used = Vec::new();
        for note in &beat.notes {
            let (string, fret) = (note.string.unwrap(), note.fret.unwrap());
            assert!(fret >= 0, "negative fret");
            assert_eq!(note.midi, open_pitch(tuning, string).map(|o| o + fret));
            assert!(!used.contains(&string), "two notes on string {string}");
            used.push(string);
        }
    }
}

#[test]
fn transpose_six_to_seven_keeps_frets_on_the_shifted_strings() {
    let mut doc = e_standard_power_chords();
    let before = notes(&doc);
    restring(&mut doc, 0, &B_STANDARD_7, RestringMode::Transpose).unwrap();
    assert_eq!(doc.tracks[0].tuning, B_STANDARD_7);
    for ((s0, f0, m0), (s1, f1, m1)) in before.into_iter().zip(notes(&doc)) {
        assert_eq!((s1, f1), (s0 + 1, f0));
        assert_eq!(m1, m0);
    }
    assert_consistent(&doc);
}

#[test]
fn transpose_with_a_new_tuning_is_one_call() {
    let mut doc = e_standard_power_chords();
    let before = notes(&doc);
    // Seven strings, everything a whole tone lower: the shapes follow the tuning.
    let d_standard_7 = [33, 38, 43, 48, 53, 57, 62];
    restring(&mut doc, 0, &d_standard_7, RestringMode::Transpose).unwrap();
    assert_eq!(doc.tracks[0].tuning, d_standard_7);
    for ((s0, f0, m0), (s1, f1, m1)) in before.into_iter().zip(notes(&doc)) {
        assert_eq!((s1, f1, m1), (s0 + 1, f0, m0 - 2));
    }
    assert_consistent(&doc);
}

#[test]
fn transpose_seven_to_six_refuses_a_note_on_a_removed_string() {
    let mut doc = e_standard_power_chords();
    restring(&mut doc, 0, &B_STANDARD_7, RestringMode::Transpose).unwrap();
    // The shifted shapes sit on strings 1.., so they survive going back.
    let mut back = doc.clone();
    restring(&mut back, 0, &E_STANDARD_6, RestringMode::Transpose).unwrap();
    assert_eq!(notes(&back), notes(&e_standard_power_chords()));
    // A note on the low string has nowhere to go.
    doc.bars[0].voices[0].beats[0].notes[0].string = Some(0);
    let error = restring(&mut doc, 0, &E_STANDARD_6, RestringMode::Transpose).unwrap_err();
    assert!(
        matches!(
            error,
            PitchError::Unplayable {
                track: 0,
                bar: 0,
                ..
            }
        ),
        "{error}"
    );
}

#[test]
fn adapt_six_to_seven_keeps_pitch_string_and_fret() {
    let mut doc = e_standard_power_chords();
    let before = notes(&doc);
    restring(
        &mut doc,
        0,
        &B_STANDARD_7,
        RestringMode::Adapt { octave_up: false },
    )
    .unwrap();
    assert_eq!(doc.tracks[0].tuning, B_STANDARD_7);
    for ((s0, f0, m0), (s1, f1, m1)) in before.into_iter().zip(notes(&doc)) {
        assert_eq!((s1, f1, m1), (s0 + 1, f0, m0));
    }
    assert_consistent(&doc);
}

#[test]
fn adapt_to_a_lower_tuning_refingers_and_keeps_pitch() {
    let mut doc = fixtures::power_chords(); // drop D
    let before = midis(&doc);
    restring(
        &mut doc,
        0,
        &B_STANDARD_7,
        RestringMode::Adapt { octave_up: false },
    )
    .unwrap();
    assert_eq!(midis(&doc), before);
    assert_consistent(&doc);
}

#[test]
fn adapt_seven_to_eight_keeps_pitch() {
    let mut doc = e_standard_power_chords();
    restring(
        &mut doc,
        0,
        &B_STANDARD_7,
        RestringMode::Adapt { octave_up: false },
    )
    .unwrap();
    let before = notes(&doc);
    restring(
        &mut doc,
        0,
        &E_STANDARD_8,
        RestringMode::Adapt { octave_up: false },
    )
    .unwrap();
    for ((s0, f0, m0), (s1, f1, m1)) in before.into_iter().zip(notes(&doc)) {
        assert_eq!((s1, f1, m1), (s0 + 1, f0, m0));
    }
}

#[test]
fn adapt_seven_to_six_moves_a_note_below_the_range_only_when_allowed() {
    let mut doc = e_standard_power_chords();
    restring(
        &mut doc,
        0,
        &B_STANDARD_7,
        RestringMode::Adapt { octave_up: false },
    )
    .unwrap();
    // An open low B sounds below the lowest string of a six-string guitar.
    let first = &mut doc.bars[0].voices[0].beats[0].notes[0];
    (first.string, first.fret, first.midi) = (Some(0), Some(0), Some(35));
    let error = restring(
        &mut doc.clone(),
        0,
        &E_STANDARD_6,
        RestringMode::Adapt { octave_up: false },
    )
    .unwrap_err();
    assert!(
        matches!(
            error,
            PitchError::Unplayable {
                track: 0,
                bar: 0,
                ..
            }
        ),
        "{error}"
    );
    restring(
        &mut doc,
        0,
        &E_STANDARD_6,
        RestringMode::Adapt { octave_up: true },
    )
    .unwrap();
    assert_eq!(notes(&doc)[0], (0, 7, 47));
    assert_consistent(&doc);
}

#[test]
fn adapt_seven_to_six_keeps_chords_on_distinct_strings() {
    let mut doc = e_standard_power_chords();
    restring(
        &mut doc,
        0,
        &B_STANDARD_7,
        RestringMode::Adapt { octave_up: false },
    )
    .unwrap();
    let before = midis(&doc);
    restring(
        &mut doc,
        0,
        &E_STANDARD_6,
        RestringMode::Adapt { octave_up: false },
    )
    .unwrap();
    assert_eq!(midis(&doc), before);
    assert_eq!(doc.tracks[0].tuning, E_STANDARD_6);
    assert_consistent(&doc);
}

#[test]
fn bass_four_to_five_and_back() {
    let original = fixtures::bass_line();
    let mut doc = original.clone();
    restring(&mut doc, 0, &BASS_5, RestringMode::Transpose).unwrap();
    for ((s0, f0, _), (s1, f1, _)) in notes(&original).into_iter().zip(notes(&doc)) {
        assert_eq!((s1, f1), (s0 + 1, f0));
    }
    let mut doc = original.clone();
    restring(
        &mut doc,
        0,
        &BASS_5,
        RestringMode::Adapt { octave_up: false },
    )
    .unwrap();
    assert_eq!(midis(&doc), midis(&original));
    restring(
        &mut doc,
        0,
        &fixtures::TUNING_BASS,
        RestringMode::Adapt { octave_up: false },
    )
    .unwrap();
    assert_eq!(notes(&doc), notes(&original));
}

#[test]
fn bass_five_to_four_octave_policy() {
    let mut doc = fixtures::bass_line();
    restring(&mut doc, 0, &BASS_5, RestringMode::Transpose).unwrap();
    doc.bars[0].voices[0].beats[0].notes[0].string = Some(0);
    doc.bars[0].voices[0].beats[0].notes[0].fret = Some(0);
    doc.bars[0].voices[0].beats[0].notes[0].midi = Some(23);
    let error = restring(
        &mut doc.clone(),
        0,
        &fixtures::TUNING_BASS,
        RestringMode::Adapt { octave_up: false },
    )
    .unwrap_err();
    assert!(matches!(error, PitchError::Unplayable { bar: 0, .. }));
    restring(
        &mut doc,
        0,
        &fixtures::TUNING_BASS,
        RestringMode::Adapt { octave_up: true },
    )
    .unwrap();
    assert_eq!(notes(&doc)[0], (0, 7, 35));
    assert_consistent(&doc);
}

#[test]
fn a_failed_restring_leaves_the_document_unchanged() {
    let original = fixtures::bass_line();
    let mut doc = original.clone();
    assert!(restring(&mut doc, 0, &[], RestringMode::Transpose).is_err());
    assert!(restring(&mut doc, 9, &BASS_5, RestringMode::Transpose).is_err());
    assert!(restring(&mut doc, 0, &[28, 200], RestringMode::Transpose).is_err());
    assert_eq!(doc, original);
}
