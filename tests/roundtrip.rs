//! Round-trip invariants over generated fixtures.
//!
//! No file is read and no recording is involved: every document here is built
//! in code from generic instrumental material. The crate is fully testable with
//! no score files of any kind.
//!
//! Each assertion is a quantity that *changes* when the feature under test is
//! silently dropped. Note count, title and track count all stay correct while
//! rhythm and articulation are being destroyed, so none of them is sufficient
//! alone -- the duration histogram and the technique census are the assertions
//! that carry weight.

use guitar_tabs::fixtures;
use guitar_tabs::model::{NoteValue, Rhythm, Technique};
use guitar_tabs::Document;
use std::collections::BTreeMap;

fn durations(doc: &Document) -> BTreeMap<(u64, u64), usize> {
    let mut h = BTreeMap::new();
    for bar in &doc.bars {
        for v in &bar.voices {
            for b in &v.beats {
                *h.entry(b.rhythm.as_fraction()).or_insert(0) += 1;
            }
        }
    }
    h
}

fn techniques(doc: &Document) -> BTreeMap<String, usize> {
    let mut c = BTreeMap::new();
    for bar in &doc.bars {
        for v in &bar.voices {
            for b in &v.beats {
                for n in &b.notes {
                    for t in &n.techniques {
                        *c.entry(format!("{t:?}")).or_insert(0) += 1;
                    }
                }
            }
        }
    }
    c
}

/// String, fret and drum sound of every note. A drum articulation is resolved
/// through its track's kit, because a Guitar Pro file names kit slots rather
/// than General MIDI keys.
fn positions(doc: &Document) -> Vec<(Option<u32>, Option<i32>, Option<i32>)> {
    let track_of_bar: BTreeMap<u32, usize> = doc
        .master_bars
        .iter()
        .flat_map(|m| m.bar_ids.iter().enumerate())
        .filter_map(|(track, id)| Some((u32::try_from(*id).ok()?, track)))
        .collect();
    doc.bars
        .iter()
        .flat_map(|bar| {
            let kit = track_of_bar
                .get(&bar.id)
                .map(|t| doc.tracks[*t].percussion_articulations.as_slice())
                .unwrap_or_default();
            bar.voices
                .iter()
                .flat_map(|v| &v.beats)
                .flat_map(|b| &b.notes)
                .map(move |n| {
                    let sound = n.articulation.map(|raw| {
                        kit.iter()
                            .find(|a| a.raw_id == raw)
                            .map_or(raw, |a| i32::from(a.midi))
                    });
                    (n.string, n.fret, sound)
                })
        })
        .collect()
}

#[test]
fn round_trip_changes_nothing_measurable() {
    for (name, before) in fixtures::all() {
        let bytes = guitar_tabs::save(&before).unwrap_or_else(|e| panic!("{name}: save: {e}"));
        let after = guitar_tabs::load(&bytes).unwrap_or_else(|e| panic!("{name}: reload: {e}"));

        assert_eq!(
            after.note_count(),
            before.note_count(),
            "{name}: note count"
        );
        assert_eq!(
            after.tracks.len(),
            before.tracks.len(),
            "{name}: track count"
        );
        assert_eq!(after.bars.len(), before.bars.len(), "{name}: bar count");
        assert_eq!(
            after.section_count(),
            before.section_count(),
            "{name}: sections"
        );
        assert_eq!(
            durations(&after),
            durations(&before),
            "{name}: duration histogram"
        );
        assert_eq!(
            techniques(&after),
            techniques(&before),
            "{name}: technique census"
        );
        assert_eq!(
            positions(&after),
            positions(&before),
            "{name}: string/fret/articulation"
        );
        assert_eq!(after.tempo_map, before.tempo_map, "{name}: tempo map");
    }
}

#[test]
fn every_note_value_survives_a_round_trip() {
    let before = fixtures::all_note_values();
    let after = guitar_tabs::load(&guitar_tabs::save(&before).expect("save")).expect("reload");
    let (a, b) = (durations(&before), durations(&after));
    assert_eq!(a, b, "durations changed\n before: {a:?}\n after:  {b:?}");
    // the fixture is built to contain tuplets; if it does not, it is not testing them
    assert!(
        a.keys().any(|(_, d)| d % 3 == 0),
        "fixture has no triplets to test"
    );
    assert!(
        a.keys().any(|(_, d)| d % 5 == 0),
        "fixture has no quintuplets to test"
    );
}

#[test]
fn tunings_and_colours_survive() {
    for (name, before) in fixtures::all() {
        let after = guitar_tabs::load(&guitar_tabs::save(&before).expect("save")).expect("reload");
        for (x, y) in before.tracks.iter().zip(after.tracks.iter()) {
            assert_eq!(y.tuning, x.tuning, "{name}: tuning on {}", x.name);
            assert_eq!(y.name, x.name, "{name}: track name");
            // A setting the document leaves open is written as Guitar Pro's
            // default for the instrument, so only a set value must survive.
            if x.color.is_some() {
                assert_eq!(y.color, x.color, "{name}: colour on {}", x.name);
            }
            if x.midi_program.is_some() {
                assert_eq!(
                    y.midi_program, x.midi_program,
                    "{name}: midi program on {}",
                    x.name
                );
            }
            if x.midi_channel.is_some() {
                assert_eq!(
                    y.midi_channel, x.midi_channel,
                    "{name}: midi channel on {}",
                    x.name
                );
            }
        }
    }
}

#[test]
fn gp_write_round_trips_program_and_channel_without_duplication() {
    let mut doc = fixtures::repeated_frets();
    doc.tracks[0].midi_program = Some(29);
    doc.tracks[0].midi_channel = Some(2);

    let payload = guitar_tabs::format::gp::write_payload(&doc);
    assert_eq!(
        payload.matches("<Sounds>").count(),
        1,
        "Sounds must not be duplicated"
    );
    assert_eq!(
        payload.matches("<MidiConnection>").count(),
        1,
        "MidiConnection must not be duplicated"
    );
    assert!(
        payload.contains("<Program>29</Program>"),
        "payload must contain Sounds/Sound/MIDI/Program"
    );
    assert!(
        payload.contains("<PrimaryChannel>2</PrimaryChannel>"),
        "payload must contain MidiConnection/PrimaryChannel"
    );

    let restored = guitar_tabs::format::gp::parse_payload(&payload).expect("payload parses");
    assert_eq!(restored.tracks[0].midi_program, Some(29));
    assert_eq!(restored.tracks[0].midi_channel, Some(2));
}

#[test]
fn meters_and_section_names_survive() {
    let before = fixtures::meters_and_sections();
    let after = guitar_tabs::load(&guitar_tabs::save(&before).expect("save")).expect("reload");
    let m = |d: &Document| {
        d.master_bars
            .iter()
            .map(|m| (m.time, m.section.clone()))
            .collect::<Vec<_>>()
    };
    assert_eq!(m(&after), m(&before), "meters or section names changed");
}

#[test]
fn save_is_deterministic() {
    for (name, doc) in fixtures::all() {
        assert_eq!(
            guitar_tabs::save(&doc).expect("a"),
            guitar_tabs::save(&doc).expect("b"),
            "{name}: save is not byte-deterministic"
        );
    }
}

#[test]
fn rhythm_fractions_are_exact() {
    assert_eq!(Rhythm::new(NoteValue::Quarter).as_fraction(), (1, 4));
    assert_eq!(
        Rhythm {
            value: NoteValue::Half,
            dots: 1,
            tuplet: None
        }
        .as_fraction(),
        (3, 4)
    );
    assert_eq!(
        Rhythm {
            value: NoteValue::Eighth,
            dots: 0,
            tuplet: Some((3, 2))
        }
        .as_fraction(),
        (1, 12)
    );
    assert_eq!(
        Rhythm {
            value: NoteValue::Quarter,
            dots: 2,
            tuplet: None
        }
        .as_fraction(),
        (7, 16)
    );
}

/// The spelling is a property of the format, so it is asserted on the bytes the
/// adapter emits rather than on a method of the model. The model no longer has
/// an opinion about how a note value is written down.
#[test]
fn the_written_payload_uses_the_spelling_the_format_expects() {
    let payload = guitar_tabs::format::gp::write_payload(&fixtures::all_note_values());
    assert!(
        payload.contains("<NoteValue>16th</NoteValue>"),
        "sixteenths must be written as 16th"
    );
    assert!(
        payload.contains("<NoteValue>32nd</NoteValue>"),
        "thirty-seconds must be written as 32nd"
    );
    assert!(payload.contains("<NoteValue>Quarter</NoteValue>"));
    assert!(
        !payload.contains("Sixteenth"),
        "the long spelling must not reach the file"
    );
}

/// Reading is deliberately more tolerant than writing.
#[test]
fn both_spellings_are_accepted_on_read() {
    let doc = fixtures::all_note_values();
    let payload = guitar_tabs::format::gp::write_payload(&doc);
    let long = payload.replace(
        "<NoteValue>16th</NoteValue>",
        "<NoteValue>Sixteenth</NoteValue>",
    );
    let a = guitar_tabs::format::gp::parse_payload(&payload).expect("compact spelling");
    let b = guitar_tabs::format::gp::parse_payload(&long).expect("long spelling");
    assert_eq!(
        durations(&a),
        durations(&b),
        "spelling must not change the music"
    );
}

#[test]
fn palm_mute_is_read_from_the_property_attribute() {
    // the technique is written as <Property name="PalmMuted">, not an element
    // named PalmMute; a reader matching element names sees none of them
    let doc = fixtures::repeated_frets();
    let expected = doc.technique_count(|t| matches!(t, Technique::PalmMute));
    assert!(expected > 0, "fixture has no palm mutes to test");
    let after = guitar_tabs::load(&guitar_tabs::save(&doc).expect("save")).expect("reload");
    assert_eq!(
        after.technique_count(|t| matches!(t, Technique::PalmMute)),
        expected
    );
}

#[test]
fn tempo_changes_survive_round_trip() {
    let mut before = fixtures::meters_and_sections();
    before.tempo_map = vec![
        guitar_tabs::model::TempoChange {
            at_bar: 0,
            bpm: 105.0,
            linear: false,
        },
        guitar_tabs::model::TempoChange {
            at_bar: 2,
            bpm: 140.0,
            linear: false,
        },
        guitar_tabs::model::TempoChange {
            at_bar: 4,
            bpm: 180.0,
            linear: false,
        },
    ];

    let bytes = guitar_tabs::save(&before).expect("save with tempo map");
    let after = guitar_tabs::load(&bytes).expect("reload with tempo map");
    assert_eq!(
        after.tempo_map, before.tempo_map,
        "tempo changes must survive round trip exactly"
    );

    let bytes_second = guitar_tabs::save(&after).expect("second save");
    assert_eq!(
        bytes, bytes_second,
        "re-saving a score with tempo map must be byte-deterministic"
    );
}

#[test]
fn chord_diagrams_survive_save_and_load() {
    let shown = |doc: &Document| {
        doc.bars
            .iter()
            .flat_map(|bar| &bar.voices)
            .flat_map(|voice| &voice.beats)
            .map(|beat| beat.chord_diagram.clone())
            .collect::<Vec<_>>()
    };
    let before = fixtures::chord_diagrams();
    let after = guitar_tabs::load(&guitar_tabs::save(&before).expect("save")).expect("reload");
    assert!(shown(&before).iter().flatten().count() > 0);
    assert_eq!(shown(&after), shown(&before));
}
