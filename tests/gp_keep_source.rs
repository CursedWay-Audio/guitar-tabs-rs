//! Saving an edited `.gp` document keeps everything the model does not hold.
#![cfg(feature = "gp")]

#[path = "gp_keep_source/support.rs"]
mod support;

use guitar_tabs::edits::{new_beat, new_note};
use guitar_tabs::format::{ReadFormat, WriteFormat};
use guitar_tabs::model::{Document, NoteValue, PickStroke, Rhythm};
use support::*;

fn read() -> Document {
    guitar_tabs::format::gp::Gp::read(&container(SCORE)).unwrap()
}

fn save(doc: &Document) -> Vec<u8> {
    guitar_tabs::format::gp::Gp::write(doc).unwrap()
}

/// Every unknown mark of the fixture, each of which must survive any edit.
const MARKS: [&str; 7] = [
    "RootUnknown",
    "TrackUnknown",
    "MasterUnknown",
    "BarUnknown",
    "VoiceUnknown",
    "BeatUnknown-b0",
    "NoteUnknown-n1",
];

fn assert_marks(bytes: &[u8]) {
    let score = score(bytes);
    for mark in MARKS {
        assert!(score.contains(mark), "{mark} was lost:\n{score}");
    }
    assert_eq!(entry(bytes, "Content/Unknown.bin"), b"opaque".to_vec());
    assert_eq!(entry(bytes, "Content/PartConfiguration"), b"views".to_vec());
}

#[test]
fn unedited_save_is_the_same_file() {
    assert_eq!(save(&read()), container(SCORE));
}

#[test]
fn undone_edit_saves_the_same_file() {
    let mut doc = read();
    doc.bars[0].voices[0].beats[0].notes[0].fret = Some(9);
    doc.bars[0].voices[0].beats[0].notes[0].fret = Some(1);
    assert_eq!(save(&doc), container(SCORE));
}

#[test]
fn changing_a_note_changes_only_that_note() {
    let mut doc = read();
    let note = &mut doc.bars[0].voices[0].beats[0].notes[0];
    note.fret = Some(9);
    note.midi = Some(49);
    let bytes = save(&doc);
    assert_marks(&bytes);
    let before = expand(SCORE);
    let after = expand(&score(&bytes));
    assert_eq!(before.len(), after.len());
    let changed: Vec<_> = before.iter().zip(&after).filter(|(a, b)| a != b).collect();
    assert_eq!(changed.len(), 1, "{changed:?}");
    assert!(changed[0].1.contains("NoteUnknown-n0"));
    assert!(changed[0].1.contains("<Fret>9</Fret>"));
}

#[test]
fn a_new_pick_stroke_keeps_the_rest_of_the_beat() {
    let mut doc = read();
    doc.bars[0].voices[0].beats[0].pick_stroke = Some(PickStroke::Up);
    let bytes = save(&doc);
    assert_marks(&bytes);
    assert!(score(&bytes).contains("<Direction>Up</Direction>"));
}

#[test]
fn a_deleted_beat_takes_only_its_own_content() {
    let mut doc = read();
    doc.bars[0].voices[0].beats.remove(1);
    let bytes = save(&doc);
    assert_marks(&bytes);
    // The other bar that uses the beat still has it.
    let uses = expand(&score(&bytes))
        .iter()
        .filter(|line| line.contains("BeatUnknown-b1"))
        .count();
    assert_eq!(uses, 1);
}

#[test]
fn an_added_beat_and_note_keep_everything_else() {
    let mut doc = read();
    let note = new_note(100, Some(45), Some(0), Some(5));
    let beat = new_beat(100, Rhythm::new(NoteValue::Eighth), vec![note]);
    doc.bars[0].voices[0].beats.push(beat);
    let bytes = save(&doc);
    assert_marks(&bytes);
    let back = guitar_tabs::format::gp::Gp::read(&bytes).unwrap();
    assert_eq!(back.bars[0].voices[0].beats.len(), 3);
    assert_eq!(back.bars[0].voices[0].beats[2].notes[0].fret, Some(5));
    assert_eq!(
        back.bars[0].voices[0].beats[2].rhythm,
        Rhythm::new(NoteValue::Eighth)
    );
}

#[test]
fn the_second_voice_and_second_staff_stay() {
    let mut doc = read();
    doc.bars[0].voices[0].beats[0].notes[0].fret = Some(2);
    let text = score(&save(&doc));
    assert!(text.contains("BeatUnknown-voice2"));
    assert!(text.contains("BeatUnknown-staff2"));
}

#[test]
fn a_new_master_bar_gets_a_bar_for_every_staff() {
    let mut doc = read();
    let mut bar = guitar_tabs::edits::new_bar(&doc);
    bar.id = 50;
    let mut master = doc.master_bars[1].clone();
    master.bar_ids = vec![50];
    master.section = None;
    doc.bars.push(bar);
    doc.master_bars.push(master);
    let bytes = save(&doc);
    assert_marks(&bytes);
    let lists = master_bar_refs(&score(&bytes));
    assert_eq!(lists.len(), 3);
    assert!(lists.iter().all(|refs| refs.len() == 2), "{lists:?}");
}

#[test]
fn an_edit_of_one_use_of_a_shared_beat_leaves_the_other() {
    let mut doc = read();
    // Beat 2 of the file is used by both bars of the first staff.
    doc.bars[0].voices[0].beats[1].notes[0].fret = Some(7);
    let back = guitar_tabs::format::gp::Gp::read(&save(&doc)).unwrap();
    let fret = |bar: usize, beat: usize| back.bars[bar].voices[0].beats[beat].notes[0].fret;
    assert_eq!(fret(0, 1), Some(7));
    let other = back.master_bars[1].bar_ids[0] as u32;
    let other = back.bars.iter().find(|bar| bar.id == other).unwrap();
    assert_eq!(other.voices[0].beats[0].notes[0].fret, Some(3));
}

#[test]
fn unknown_content_moves_with_its_beat() {
    let mut doc = read();
    doc.bars[0].voices[0].beats.swap(0, 1);
    let lines = expand(&score(&save(&doc)));
    let first = lines.iter().position(|l| l.contains("BeatUnknown-b0"));
    let second = lines.iter().position(|l| l.contains("BeatUnknown-b1"));
    assert!(second < first, "{lines:#?}");
}

#[test]
fn a_copied_beat_copies_its_unknown_content() {
    let mut doc = read();
    let copy = doc.bars[0].voices[0].beats[0].clone();
    doc.bars[0].voices[0].beats.push(copy);
    let text = score(&save(&doc));
    let beats = expand(&text)
        .iter()
        .filter(|line| line.contains("BeatUnknown-b0"))
        .count();
    assert_eq!(beats, 2);
}

#[test]
fn a_renamed_track_keeps_its_other_content() {
    let mut doc = read();
    doc.tracks[0].name = "Other".into();
    let bytes = save(&doc);
    assert_marks(&bytes);
    assert!(score(&bytes).contains("Other"));
}

#[test]
fn an_empty_bar_gets_a_rest_of_its_length() {
    let mut doc = read();
    let mut bar = guitar_tabs::edits::new_bar(&doc);
    bar.id = 50;
    let mut master = doc.master_bars[1].clone();
    master.bar_ids = vec![50];
    master.time = (3, 4);
    master.origin = None;
    doc.bars.push(bar);
    doc.master_bars.push(master);
    let lines = expand(&score(&save(&doc)));
    let dotted = lines
        .iter()
        .filter(|line| line.contains("<NoteValue>Half</NoteValue><AugmentationDot"))
        .count();
    // The staff the model does not hold; the model's own bar has an empty voice.
    assert_eq!(dotted, 1, "{lines:#?}");
}
