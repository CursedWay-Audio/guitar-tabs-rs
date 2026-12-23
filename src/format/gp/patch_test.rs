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
        |doc| {
            doc.key = Some(KeySignature {
                tonic: 7,
                minor: false,
            })
        },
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
