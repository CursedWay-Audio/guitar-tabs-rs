//! Edits of a bar the file cannot hold as it is, and writing it as shown.

use super::tests::{bar, beat, frets, merged, open, payload, rows, set_fret, split, unpack};
use crate::format::gp::{EditsError, Gp};
use crate::format::ReadFormat;
use crate::model::{Beat, Document, NoteValue, Rhythm};

/// The payload with a second beat, and a note of its own, in the second voice.
fn two_voices() -> String {
    let beat = "<Beat id=\"4\"><Rhythm ref=\"0\"/><Notes>4</Notes></Beat></Beats><Notes>";
    let note = "<Note id=\"4\"><Properties><Property name=\"Fret\"><Fret>5</Fret></Property>\
<Property name=\"Midi\"><Number>55</Number></Property>\
<Property name=\"String\"><String>2</String></Property></Properties></Note></Notes><Rhythms>";
    payload()
        .replace("<Beats>2</Beats>", "<Beats>2 4</Beats>")
        .replace("</Beats><Notes>", beat)
        .replace("</Notes><Rhythms>", note)
}

/// Both beats of the second voice merged into the first one.
fn merged_both(source: &Document) -> Document {
    let mut doc = source.clone();
    let second = bar(&mut doc, 0).voices.remove(1);
    for (at, other) in second.beats.into_iter().enumerate() {
        beat(&mut doc, 0, 0, at).notes.extend(other.notes);
    }
    doc
}

fn refused(result: crate::Result<Vec<u8>>) -> Vec<(usize, usize)> {
    let error = result.unwrap_err();
    let crate::Error::Format { source, .. } = &error else {
        panic!("{error}");
    };
    let EditsError::Misplaced { bars } = source.downcast_ref().unwrap();
    bars.clone()
}

/// The beats of each voice of the first track's bar at `at`.
fn voices(bytes: &[u8], at: usize) -> Vec<Vec<Beat>> {
    let saved = Gp::read(bytes).unwrap();
    let id = i64::from(saved.master_bars[at].bar_ids[0]);
    let bar = saved.bars.iter().find(|b| i64::from(b.id) == id).unwrap();
    bar.voices.iter().map(|v| v.beats.clone()).collect()
}

fn lengths(voice: &[Beat]) -> Vec<NoteValue> {
    voice.iter().map(|b| b.rhythm.value).collect()
}

/// The document with its bar at `from` played once more at the end.
fn copied_to_the_end(doc: &Document, from: usize) -> Document {
    let mut out = doc.clone();
    let mut master = out.master_bars[from].clone();
    let mut bar = out.bars[from].clone();
    bar.id = out.bars.len() as u32;
    master.index = out.master_bars.len();
    master.bar_ids = vec![bar.id as i32];
    out.bars.push(bar);
    out.master_bars.push(master);
    out
}

#[test]
fn a_copied_beat_with_another_fret_is_written() {
    let source = open(&payload().replace("<Beats>3</Beats>", "<Beats>0</Beats>"));
    let baseline = merged(&source);
    let mut current = baseline.clone();
    let mut copy = beat(&mut current, 1, 0, 0).clone();
    set_fret(&mut copy.notes[0], 8);
    bar(&mut current, 1).voices[0].beats.push(copy.clone());

    let bytes = Gp::write_edits(&source, &baseline, &current, &[]).unwrap();
    assert_eq!(frets(&voices(&bytes, 1)[0]), [vec![1], vec![8]]);

    let mut current = copied_to_the_end(&baseline, 1);
    current.master_bars[2].origin = None;
    current.bars[2].origin = None;
    current.bars[2].voices[0].beats = vec![copy];
    let bytes = Gp::write_edits(&source, &baseline, &current, &[]).unwrap();
    assert_eq!(frets(&voices(&bytes, 2)[0]), [vec![8]]);
}

#[test]
fn a_note_the_edit_shifts_in_one_voice_only_is_refused_and_written_as_shown() {
    let source = open(&two_voices());
    let baseline = merged_both(&source);
    let mut current = baseline.clone();
    bar(&mut current, 0).voices[0].beats.remove(0);

    let result = Gp::write_edits(&source, &baseline, &current, &[]);
    assert_eq!(refused(result), [(1, 1)]);

    let bytes = Gp::write_edits(&source, &baseline, &current, &[(1, 1)]).unwrap();
    let saved = voices(&bytes, 0);
    assert_eq!(saved.len(), 1);
    assert_eq!(frets(&saved[0]), [vec![2, 5]]);
}

#[test]
fn every_bar_that_cannot_be_saved_is_named_at_once() {
    let source = open(&payload());
    let mut baseline = split(&source);
    beat(&mut baseline, 0, 0, 0).rhythm = Rhythm::new(NoteValue::Quarter);
    let mut current = baseline.clone();
    for (at, after) in [(0, 0), (1, 1)] {
        let mut new = beat(&mut current, at, 0, after).clone();
        new.origin = None;
        new.id = 90 + at as u32;
        new.notes.clear();
        bar(&mut current, at).voices[0].beats.insert(after + 1, new);
    }

    let result = Gp::write_edits(&source, &baseline, &current, &[]);
    assert_eq!(refused(result), [(1, 1), (2, 1)]);

    let both = [(1, 1), (2, 1)];
    let bytes = Gp::write_edits(&source, &baseline, &current, &both).unwrap();
    use NoteValue::{Half, Quarter};
    assert_eq!(lengths(&voices(&bytes, 0)[0]), [Quarter, Quarter, Half]);
    assert_eq!(lengths(&voices(&bytes, 1)[0]), [Quarter, Quarter, Quarter]);
}

#[test]
fn a_bar_written_as_shown_keeps_what_no_reader_knows() {
    let source = open(&payload());
    let baseline = merged(&source);
    let mut current = baseline.clone();
    beat(&mut current, 0, 0, 0).rhythm = Rhythm::new(NoteValue::Quarter);

    let bytes = Gp::write_edits(&source, &baseline, &current, &[(1, 1)]).unwrap();

    let after = unpack(&bytes).0;
    let bars = rows(&after, "Bars");
    assert!(
        bars[&0].contains("<UnknownBar/>") && bars[&0].contains("F4"),
        "{}",
        bars[&0]
    );
    assert!(after.contains("<UnknownBeat n=\"0\"/>") && after.contains("<UnknownNote n=\"2\"/>"));
    let voices = voices(&bytes, 0);
    assert_eq!(voices.len(), 1);
    assert_eq!(lengths(&voices[0]), [NoteValue::Quarter, NoteValue::Half]);
}

#[test]
fn a_copied_and_edited_bar_has_the_lengths_the_caller_shows() {
    let source = open(&payload());
    let baseline = split(&source);
    let mut current = copied_to_the_end(&baseline, 1);
    set_fret(&mut beat(&mut current, 2, 0, 0).notes[0], 9);

    let bytes = Gp::write_edits(&source, &baseline, &current, &[]).unwrap();

    use NoteValue::{Half, Quarter};
    assert_eq!(lengths(&voices(&bytes, 1)[0]), [Half]);
    assert_eq!(lengths(&voices(&bytes, 2)[0]), [Quarter, Quarter]);
}

#[test]
fn a_grace_beat_takes_no_time_in_the_saved_bar() {
    let grace = "<Beat id=\"4\"><GraceNotes>BeforeBeat</GraceNotes><Rhythm ref=\"0\"/>\
<Notes>3</Notes></Beat></Beats><Notes>";
    let source = open(
        &payload()
            .replace("<Beats>3</Beats>", "<Beats>4 3</Beats>")
            .replace("</Beats><Notes>", grace),
    );
    let baseline = merged(&source);
    let current = copied_to_the_end(&baseline, 1);

    let bytes = Gp::write_edits(&source, &baseline, &current, &[]).unwrap();

    assert_eq!(frets(&voices(&bytes, 2)[0]), [vec![4], vec![4]]);
}

/// The payload with bar 1 playing its note and then a rest of `inside`.
fn then_a_rest(inside: &str) -> Document {
    let rest = format!("<Beat id=\"4\"><Rhythm ref=\"0\"/>{inside}</Beat></Beats><Notes>");
    open(
        &payload()
            .replace("<Beats>3</Beats>", "<Beats>3 4</Beats>")
            .replace("</Beats><Notes>", &rest),
    )
}

/// A baseline that shows bar 1's silence as rests of its own, of `values`.
fn with_fillers(source: &Document, values: &[NoteValue]) -> Document {
    let mut doc = merged(source);
    let beats = &mut bar(&mut doc, 1).voices[0].beats;
    let like = beats[0].clone();
    beats.truncate(1);
    for (at, value) in values.iter().enumerate() {
        let mut rest = like.clone();
        rest.id = 80 + at as u32;
        rest.rhythm = Rhythm::new(*value);
        rest.notes.clear();
        rest.dynamic = None;
        rest.origin = None;
        beats.push(rest);
    }
    doc
}

/// The frets and lengths of bar 1 after typing a note into its beat `at`.
fn typed_into(source: &Document, values: &[NoteValue], at: usize) -> Vec<(Vec<i32>, NoteValue)> {
    let baseline = with_fillers(source, values);
    let mut current = baseline.clone();
    let mut note = current.bars[1].voices[0].beats[0].notes[0].clone();
    note.origin = None;
    note.id = 90;
    beat(&mut current, 1, 0, at).notes.push(note);
    let bytes = Gp::write_edits(source, &baseline, &current, &[]).unwrap();
    let voice = voices(&bytes, 1).remove(0);
    frets(&voice).into_iter().zip(lengths(&voice)).collect()
}

#[test]
fn an_unshown_plain_rest_gives_way_to_what_takes_its_time() {
    use NoteValue::{Half, Quarter};
    let source = then_a_rest("");
    assert_eq!(
        typed_into(&source, &[Half], 1),
        [(vec![4], Half), (vec![4], Half)]
    );
    assert_eq!(
        typed_into(&source, &[Quarter, Quarter], 1),
        [(vec![4], Half), (vec![4], Quarter), (vec![], Quarter)]
    );
    assert_eq!(
        typed_into(&source, &[Quarter, Quarter], 2),
        [(vec![4], Half), (vec![], Quarter), (vec![4], Quarter)]
    );
}

#[test]
fn an_unshown_rest_that_says_more_than_silence_stays() {
    let source = then_a_rest("<FreeText>here</FreeText>");
    let baseline = with_fillers(&source, &[NoteValue::Half]);
    let mut current = baseline.clone();
    let mut note = current.bars[1].voices[0].beats[0].notes[0].clone();
    note.origin = None;
    note.id = 90;
    beat(&mut current, 1, 0, 1).notes.push(note);
    let result = Gp::write_edits(&source, &baseline, &current, &[]);
    assert_eq!(refused(result), [(2, 1)]);
}

#[test]
fn an_unedited_copy_of_a_bar_is_a_copy_of_the_file_s_bar() {
    let source = open(&payload());
    let mut baseline = merged(&source);
    use NoteValue::{Half, Quarter};
    // The caller shows one length otherwise than the file has it.
    beat(&mut baseline, 0, 0, 1).rhythm = Rhythm::new(Quarter);

    let after = copied_to_the_end(&baseline, 0);
    let mut before = after.clone();
    let copy = before.master_bars.pop().unwrap();
    before.master_bars.insert(0, copy);
    for (at, master) in before.master_bars.iter_mut().enumerate() {
        master.index = at;
    }

    for (current, at) in [(&after, [0, 2]), (&before, [0, 1])] {
        let bytes = Gp::write_edits(&source, &baseline, current, &[]).unwrap();
        for at in at {
            let voices = voices(&bytes, at);
            assert_eq!(voices.len(), 2);
            assert_eq!(lengths(&voices[0]), [Half, Half]);
            assert_eq!(frets(&voices[1]), [vec![3]]);
        }
    }
}
