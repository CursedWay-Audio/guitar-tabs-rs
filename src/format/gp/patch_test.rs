use super::*;
use crate::format::{gp::Gp, ReadFormat, WriteFormat};

fn opened() -> Document {
    Gp::read(&Gp::write(&crate::fixtures::power_chords()).unwrap()).unwrap()
}

#[test]
fn an_unchanged_document_patches_into_the_same_score() {
    let doc = opened();
    let source = doc.source.clone().unwrap();
    assert_eq!(patch(&doc, &source, &[]).unwrap(), source.payload);
}

/// What a reader sees of a document, without ids and origins.
fn content(doc: &Document) -> Vec<String> {
    let mut lines = vec![format!(
        "{} {} {:?} {:?}",
        doc.title,
        doc.artist,
        doc.key,
        doc.automations()
    )];
    for track in &doc.tracks {
        lines.push(format!("{} {:?} {}", track.name, track.tuning, track.capo));
    }
    for master in &doc.master_bars {
        lines.push(format!(
            "{:?} {:?} {} {:?}",
            master.time, master.section, master.repeat_start, master.repeat_end
        ));
        for id in master.bar_ids.iter().take(doc.tracks.len()) {
            let Some(bar) = doc
                .bars
                .iter()
                .find(|bar| i64::from(bar.id) == i64::from(*id))
            else {
                continue;
            };
            for voice in &bar.voices {
                for beat in &voice.beats {
                    let notes: Vec<_> = beat
                        .notes
                        .iter()
                        .map(|n| {
                            let mut marks: Vec<_> =
                                n.techniques.iter().map(|t| format!("{t:?}")).collect();
                            marks.sort();
                            (n.midi, n.string, n.fret, marks)
                        })
                        .collect();
                    lines.push(format!(
                        "{:?} {:?} {:?} {:?} {notes:?}",
                        beat.rhythm, beat.dynamic, beat.pick_stroke, beat.chord_diagram
                    ));
                }
            }
        }
    }
    lines
}

/// The patched score must say what a freshly written one says.
fn assert_saved(doc: &Document) {
    let patched = Gp::read(&Gp::write(doc).unwrap()).unwrap();
    let mut fresh = doc.clone();
    fresh.source = None;
    let fresh = Gp::read(&Gp::write(&fresh).unwrap()).unwrap();
    assert_eq!(content(&patched), content(&fresh));
}

fn first_beat(doc: &mut Document) -> &mut Beat {
    let id = doc.master_bars[0].bar_ids[0];
    let bar = doc
        .bars
        .iter_mut()
        .find(|b| i64::from(b.id) == i64::from(id));
    &mut bar.unwrap().voices[0].beats[0]
}

#[test]
fn every_kind_of_edit_is_written() {
    use crate::model::{ChordDiagram, KeySignature, MasterBar, NoteValue, Technique};
    let base = opened();
    let edits: [fn(&mut Document); 12] = [
        |doc| doc.title = "x & <y>".into(),
        |doc| doc.key = Some(KeySignature::new(7, false)),
        |doc| doc.tracks[0].capo = 2,
        |doc| first_beat(doc).dynamic = Some("FF".into()),
        |doc| first_beat(doc).rhythm = Rhythm::new(NoteValue::SixtyFourth),
        |doc| first_beat(doc).notes.clear(),
        |doc| {
            first_beat(doc).notes[0]
                .techniques
                .push(Technique::PalmMute)
        },
        |doc| first_beat(doc).chord_diagram = Some(ChordDiagram::new("E5", vec![Some(0)])),
        |doc| {
            crate::edits::clone_track(doc, 0).unwrap();
        },
        |doc| {
            crate::edits::clone_track(doc, 0).unwrap();
            crate::edits::remove_track(doc, 0).unwrap();
        },
        |doc| {
            doc.master_bars.remove(0);
        },
        |doc| {
            let bar = doc.master_bars[0].clone();
            doc.master_bars.push(MasterBar {
                section: Some("Outro".into()),
                ..bar
            });
        },
    ];
    for edit in edits {
        let mut doc = base.clone();
        edit(&mut doc);
        assert_saved(&doc);
    }
}

#[test]
fn a_pasted_beat_brings_what_its_own_file_held() {
    let payload = opened().source.unwrap().payload.clone();
    let marked = payload.replacen("<Rhythm ref=", "<Pasted/><Rhythm ref=", 1);
    let entries = vec![("VERSION".to_string(), b"7.0".to_vec())];
    let bytes = crate::format::gp::container::write_payload_with_entries(&marked, &entries);
    let donor = Gp::read(&bytes.unwrap()).unwrap();
    let mut doc = opened();
    let mut beat = donor.bars[0].voices[0].beats[0].clone();
    beat.rhythm = first_beat(&mut doc).rhythm;
    *first_beat(&mut doc) = beat;
    let saved = |doc: &Document| {
        let source = doc.source.clone().unwrap();
        let donors: Vec<_> = doc.donors.iter().map(|d| d.as_ref()).collect();
        patch(doc, &source, &donors).unwrap()
    };
    assert!(!saved(&doc).contains("<Pasted/>"));
    doc.add_source(&donor);
    assert!(saved(&doc).contains("<Pasted/>"));
}

/// Opens `payload` as a file of its own.
fn open_payload(payload: &str) -> Document {
    let entries = vec![("VERSION".to_string(), b"7.0".to_vec())];
    let bytes = crate::format::gp::container::write_payload_with_entries(payload, &entries);
    Gp::read(&bytes.unwrap()).unwrap()
}

fn reread(doc: &Document) -> Document {
    Gp::read(&Gp::write(doc).unwrap()).unwrap()
}

#[test]
fn a_chord_pasted_on_another_track_keeps_its_diagram() {
    use crate::model::ChordDiagram;
    let mut doc = crate::fixtures::power_chords();
    crate::edits::clone_track(&mut doc, 0).unwrap();
    let second = doc.master_bars[0].bar_ids[1];
    let of_second = |doc: &Document| {
        doc.bars
            .iter()
            .position(|bar| i64::from(bar.id) == i64::from(second))
            .unwrap()
    };
    let at = of_second(&doc);
    first_beat(&mut doc).chord_diagram = Some(ChordDiagram::new("E5", vec![Some(0)]));
    doc.bars[at].voices[0].beats[0].chord_diagram = Some(ChordDiagram::new("A5", vec![Some(5)]));
    let mut doc = reread(&doc);
    let copied = first_beat(&mut doc).clone();
    let at = of_second(&doc);
    doc.bars[at].voices[0].beats[0] = copied;
    let back = reread(&doc);
    let diagram = &back.bars[of_second(&back)].voices[0].beats[0].chord_diagram;
    assert_eq!(diagram.as_ref().map(|d| d.name.as_str()), Some("E5"));
}

#[test]
fn a_removed_alternate_ending_goes_in_its_old_spelling_too() {
    let payload = opened().source.unwrap().payload.clone();
    let old = payload.replacen("<Bars>0", "<Alternative mask=\"1\"/><Bars>0", 1);
    let mut doc = open_payload(&old);
    assert_eq!(doc.master_bars[0].alternate_ending, 1);
    doc.master_bars[0].alternate_ending = 0;
    assert_eq!(reread(&doc).master_bars[0].alternate_ending, 0);
}

#[test]
fn a_removed_let_ring_goes_in_every_spelling() {
    use crate::model::Technique;
    let ring = "<Property name=\"LetRing\"><Enable/></Property>";
    let payload = opened().source.unwrap().payload.clone();
    let on_beat = payload.replacen(
        "</Notes></Beat>",
        &format!("</Notes><Properties>{ring}</Properties></Beat>"),
        1,
    );
    let mut on_note = payload.clone();
    let note = on_note.find("<Note id=").unwrap();
    let list = note + on_note[note..].find("<Properties>").unwrap() + "<Properties>".len();
    on_note.insert_str(list, ring);
    for old in [on_beat, on_note] {
        assert_ne!(old, payload);
        let mut doc = open_payload(&old);
        let rings = |doc: &Document| doc.technique_count(|t| matches!(t, Technique::LetRing));
        assert!(rings(&doc) > 0);
        for bar in &mut doc.bars {
            for beat in bar.voices.iter_mut().flat_map(|v| &mut v.beats) {
                for note in &mut beat.notes {
                    note.techniques.retain(|t| *t != Technique::LetRing);
                }
            }
        }
        assert_eq!(rings(&reread(&doc)), 0);
    }
}

#[test]
fn a_new_tempo_lands_in_an_empty_or_absent_master_track() {
    let payload = opened().source.unwrap().payload.clone();
    let start = payload.find("<MasterTrack>");
    let without = match start {
        Some(start) => {
            let end = payload.find("</MasterTrack>").unwrap() + "</MasterTrack>".len();
            format!("{}{}", &payload[..start], &payload[end..])
        }
        None => payload.clone(),
    };
    let empty = without.replacen("<Tracks>", "<MasterTrack/><Tracks>", 1);
    for old in [without, empty] {
        let mut doc = open_payload(&old);
        doc.tempo_map = vec![crate::model::TempoChange {
            at_bar: 0,
            bpm: 90.0,
            linear: false,
        }];
        assert_eq!(reread(&doc).tempo_at(0), Some(90.0));
    }
}

/// A file of `bars` bars of four beats, each with `notes` notes.
fn long_score(bars: usize, notes: usize) -> Document {
    use crate::model::{MasterBar, NoteValue};
    let mut doc = crate::fixtures::power_chords();
    let mut bar = doc.bars[0].clone();
    let mut beat = bar.voices[0].beats[0].clone();
    beat.rhythm = Rhythm::new(NoteValue::Quarter);
    let note = beat.notes[0].clone();
    beat.notes = vec![note; notes];
    bar.voices.truncate(1);
    bar.voices[0].beats = vec![beat; 4];
    let master = doc.master_bars[0].clone();
    doc.tracks.truncate(1);
    doc.bars = (0..bars as u32)
        .map(|id| crate::model::Bar { id, ..bar.clone() })
        .collect();
    doc.master_bars = (0..bars)
        .map(|id| MasterBar {
            bar_ids: vec![id as _],
            ..master.clone()
        })
        .collect();
    let beats = doc.bars.iter_mut().flat_map(|bar| &mut bar.voices[0].beats);
    for (id, beat) in (0..).zip(beats) {
        beat.id = id;
        for note in &mut beat.notes {
            note.id = id * 8 + note.id % 8;
        }
    }
    Gp::read(&Gp::write(&doc).unwrap()).unwrap()
}

/// Elements built into trees while `doc` is saved.
fn built_by_a_save(doc: &Document) -> usize {
    super::tree::BUILT.with(|built| built.set(0));
    Gp::write(doc).unwrap();
    super::tree::BUILT.with(std::cell::Cell::get)
}

#[test]
fn an_unchanged_document_is_saved_without_parsing_the_score() {
    let doc = long_score(4, 2);
    assert_eq!(built_by_a_save(&doc), 0);
}

#[test]
fn a_note_that_did_not_change_is_not_parsed() {
    let edited = |notes| {
        let mut doc = long_score(16, notes);
        *first_beat(&mut doc).notes[0].fret.as_mut().unwrap() += 1;
        assert_saved(&doc);
        built_by_a_save(&doc)
    };
    let added = 16 * 4 * (6 - 1);
    // One opaque row in each of the source, the baseline and the new score.
    assert!(edited(6) - edited(1) <= 4 * added);
}

#[test]
fn a_callers_own_track_numbering_is_not_written() {
    let source = opened();
    let mut baseline = source.clone();
    baseline.tracks[0].id = 7;
    let mut current = baseline.clone();
    current.tracks[0].name = "renamed".into();
    let bytes = Gp::write_edits(&source, &baseline, &current, &[]).unwrap();
    let saved = Gp::read(&bytes).unwrap();
    assert_eq!(saved.tracks[0].id, source.tracks[0].id);
    assert_eq!(saved.tracks[0].name, "renamed");
}
