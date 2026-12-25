use super::*;

use super::super::parse::parse;

/// The `<Note>` elements of a payload, in order.
fn note_elements(payload: &str) -> Vec<&str> {
    payload
        .split("<Note id=")
        .skip(1)
        .map(|rest| &rest[..rest.find("</Note>").expect("closed note")])
        .collect()
}

fn property_names(note: &str) -> Vec<&str> {
    note.split("<Property name=\"")
        .skip(1)
        .map(|rest| &rest[..rest.find('"').expect("quoted name")])
        .collect()
}

#[test]
fn pitches_are_spelled_as_guitar_pro_spells_them() {
    assert_eq!(
        pitch_xml(Some(38), 0),
        "<Pitch><Step>D</Step><Accidental/><Octave>3</Octave></Pitch>"
    );
    assert_eq!(
        pitch_xml(Some(37), 1),
        "<Pitch><Step>C</Step><Accidental>#</Accidental><Octave>4</Octave></Pitch>"
    );
    assert_eq!(
        pitch_xml(None, 0),
        "<Pitch><Step>C</Step><Accidental/><Octave>-1</Octave></Pitch>"
    );
}

#[test]
fn fretted_notes_carry_concert_and_transposed_pitch() {
    let doc = crate::fixtures::power_chords();
    let payload = write(&doc);
    let notes = note_elements(&payload);
    assert!(!notes.is_empty());
    for note in &notes {
        // Without both pitches Guitar Pro drops the note and shows a rest.
        assert!(
            note.contains("<Property name=\"ConcertPitch\"><Pitch>"),
            "{note}"
        );
        assert!(
            note.contains("<Property name=\"TransposedPitch\"><Pitch>"),
            "{note}"
        );
    }
    let first = &doc.bars[0].voices[0].beats[0].notes[0];
    let track = &doc.tracks[0];
    let midi = track.tuning[first.string.unwrap() as usize] + first.fret.unwrap();
    assert!(notes[0].contains(&pitch_xml(Some(midi), 0)));
    assert!(notes[0].contains(&pitch_xml(Some(midi), 1)));
}

#[test]
fn drum_notes_carry_the_unpitched_spelling() {
    let payload = write(&crate::fixtures::drum_patterns());
    for note in note_elements(&payload) {
        assert!(note.contains(&format!(
            "<Property name=\"ConcertPitch\">{}</Property>",
            pitch_xml(None, 0)
        )));
    }
}

#[test]
fn note_properties_are_sorted_and_ties_are_note_children() {
    let mut doc = crate::fixtures::power_chords();
    let note = &mut doc.bars[0].voices[0].beats[0].notes[0];
    note.techniques = vec![
        Technique::TieOrigin,
        Technique::PalmMute,
        Technique::Vibrato,
    ];
    let payload = write(&doc);
    for note in note_elements(&payload) {
        let names = property_names(note);
        let mut sorted = names.clone();
        sorted.sort_unstable();
        assert_eq!(names, sorted, "{note}");
        let properties = &note[note.find("<Properties>").expect("properties")..];
        assert!(!properties.contains("<Tie"), "{note}");
    }
    let first = note_elements(&payload)[0];
    assert!(first.contains("<Vibrato>Slight</Vibrato><Tie origin=\"true\" destination=\"false\"/>"));

    let restored = parse(&payload).expect("payload parses");
    let techniques = &restored.bars[0].voices[0].beats[0].notes[0].techniques;
    for technique in [
        Technique::TieOrigin,
        Technique::PalmMute,
        Technique::Vibrato,
    ] {
        assert!(techniques.contains(&technique), "{technique:?} lost");
    }
}

#[test]
fn a_voiceless_bar_is_written_as_a_bar_long_rest() {
    let mut doc = crate::fixtures::power_chords();
    doc.master_bars[0].time = (3, 4);
    let bar_id = doc.master_bars[0].bar_ids[0] as u32;
    let bar = doc
        .bars
        .iter_mut()
        .find(|bar| bar.id == bar_id)
        .expect("bar");
    bar.voices.clear();

    let payload = write(&doc);
    assert!(!payload.contains("<Voices>-1 -1 -1 -1</Voices>"));

    let restored = parse(&payload).expect("payload parses");
    let bar = restored
        .bars
        .iter()
        .find(|bar| bar.id == bar_id)
        .expect("bar");
    let beats = &bar.voices[0].beats;
    assert!(beats.iter().all(|beat| beat.notes.is_empty()));
    let total: (u64, u64) = beats
        .iter()
        .map(|b| b.rhythm.as_fraction())
        .fold((0, 1), |(n, d), (bn, bd)| (n * bd + bn * d, d * bd));
    assert_eq!(total.0 * 4, total.1 * 3, "the rest fills 3/4");
}

#[test]
fn rests_fill_a_bar_with_the_fewest_values() {
    let spell = |time| -> Vec<(NoteValue, u8)> {
        bar_rest(time)
            .into_iter()
            .map(|r| (r.value, r.dots))
            .collect()
    };
    assert_eq!(spell((4, 4)), vec![(NoteValue::Whole, 0)]);
    assert_eq!(spell((2, 4)), vec![(NoteValue::Half, 0)]);
    assert_eq!(spell((3, 4)), vec![(NoteValue::Half, 1)]);
    assert_eq!(
        spell((5, 4)),
        vec![(NoteValue::Whole, 0), (NoteValue::Quarter, 0)]
    );
    assert_eq!(
        spell((7, 8)),
        vec![(NoteValue::Half, 1), (NoteValue::Eighth, 0)]
    );
}

#[test]
fn the_score_carries_the_header_guitar_pro_writes() {
    let payload = write(&crate::fixtures::power_chords());
    assert!(payload.contains("</GPVersion><GPRevision "));
    assert!(payload.contains("<Encoding><EncodingDescription>GP8</EncodingDescription></Encoding>"));
    assert!(payload.ends_with("</ScoreViews></GPIF>"));
    for master in payload.split("<MasterBar>").skip(1) {
        assert!(master.starts_with("<Key>"), "{master}");
    }
}

#[test]
fn the_score_opens_at_150_percent_zoom() {
    let payload = write(&crate::fixtures::power_chords());
    assert!(payload
        .contains("<ScoreZoomPolicy>Value</ScoreZoomPolicy><ScoreZoom>1.5</ScoreZoom></Score>"));
}

#[test]
fn harmonics_are_spelled_as_guitar_pro_spells_them() {
    let mut doc = crate::fixtures::power_chords();
    doc.bars[0].voices[0].beats[0].notes[0].techniques = vec![Technique::Harmonic {
        kind: HarmonicKind::Pinch,
        fret: None,
    }];
    let payload = write(&doc);
    // Guitar Pro crashes on a bare kind: it needs the `<HType>` child.
    assert!(payload.contains("<Property name=\"HarmonicType\"><HType>Pinch</HType></Property>"));
    let restored = parse(&payload).expect("payload parses");
    assert!(restored.bars[0].voices[0].beats[0].notes[0]
        .techniques
        .iter()
        .any(|t| matches!(
            t,
            Technique::Harmonic {
                kind: HarmonicKind::Pinch,
                ..
            }
        )));
}

#[test]
fn a_harmonic_fret_is_written_and_read_as_a_float() {
    let mut doc = crate::fixtures::power_chords();
    doc.bars[0].voices[0].beats[0].notes[0].techniques = vec![Technique::Harmonic {
        kind: HarmonicKind::Natural,
        fret: Some(7),
    }];
    let payload = write(&doc);
    assert!(payload.contains("<HFret>7.000000</HFret>"));
    let restored = parse(&payload).expect("payload parses");
    assert_eq!(
        restored.bars[0].voices[0].beats[0].notes[0].techniques,
        vec![Technique::Harmonic {
            kind: HarmonicKind::Natural,
            fret: Some(7),
        }]
    );
}

#[test]
fn a_bar_reference_past_the_last_track_does_not_panic() {
    let mut doc = crate::fixtures::power_chords();
    // Some files list more bar references per master bar than they have tracks.
    let extra = doc.bars[0].clone();
    let id = doc.bars.iter().map(|b| b.id).max().unwrap() + 1;
    doc.bars.push(crate::model::Bar { id, ..extra });
    doc.master_bars[0].bar_ids.push(id as i32);
    let payload = write(&doc);
    assert!(payload.contains("<GPIF>"));
}

#[test]
fn regenerated_payload_keeps_track_lyric_text_and_offset() {
    let payload = write(&crate::fixtures::power_chords()).replacen(
        "<Line><Text><![CDATA[]]></Text><Offset>0</Offset></Line>",
        "<Line><Text><![CDATA[  riv-er & sky\n]]></Text><Offset>1</Offset></Line>",
        1,
    );
    let doc = parse(&payload).unwrap();
    let regenerated = write(&doc);
    assert!(regenerated.contains("<Text><![CDATA[  riv-er & sky\n]]></Text><Offset>1</Offset>"));
}

#[test]
fn a_track_capo_is_written_and_read_back() {
    let mut doc = crate::fixtures::power_chords();
    doc.tracks[0].capo = 3;
    let payload = write(&doc);
    assert!(payload.contains("<Property name=\"CapoFret\"><Fret>3</Fret></Property>"));
    assert_eq!(parse(&payload).expect("payload parses").tracks[0].capo, 3);
}

#[test]
fn no_capo_is_written_as_fret_zero_and_a_negative_one_is_not_written() {
    let mut doc = crate::fixtures::power_chords();
    assert_eq!(parse(&write(&doc)).unwrap().tracks[0].capo, 0);
    doc.tracks[0].capo = -2;
    assert_eq!(parse(&write(&doc)).unwrap().tracks[0].capo, 0);
}

#[test]
fn the_key_survives_a_round_trip() {
    for (tonic, minor) in [(1, true), (10, false), (7, false), (9, true), (6, false)] {
        let mut doc = crate::fixtures::power_chords();
        doc.key = Some(KeySignature::new(tonic, minor));
        let back = parse(&write(&doc)).expect("parses");
        assert_eq!(back.key, doc.key);
    }
    let mut doc = crate::fixtures::power_chords();
    doc.key = None;
    assert_eq!(parse(&write(&doc)).expect("parses").key, None);
}

#[test]
fn a_grace_beat_is_written_as_grace_notes_and_read_back_on_its_notes() {
    use crate::model::Technique;
    for (on_beat, word) in [(false, "BeforeBeat"), (true, "OnBeat")] {
        let mut doc = crate::fixtures::power_chords();
        for note in &mut doc.bars[0].voices[0].beats[0].notes {
            note.techniques.push(Technique::Grace { on_beat });
        }
        let payload = write(&doc);
        assert!(
            payload.contains(&format!("<GraceNotes>{word}</GraceNotes>")),
            "{word} is written on the beat"
        );
        assert_eq!(
            payload.matches("<GraceNotes>").count(),
            1,
            "only the grace beat"
        );
        let back = parse(&payload).expect("parses");
        let beat = &back.bars[0].voices[0].beats[0];
        assert!(!beat.notes.is_empty());
        for note in &beat.notes {
            assert!(
                note.techniques.contains(&Technique::Grace { on_beat }),
                "{:?}",
                note.techniques
            );
        }
        let next = &back.bars[0].voices[0].beats[1];
        assert!(next.notes.iter().all(|n| !n
            .techniques
            .iter()
            .any(|t| matches!(t, Technique::Grace { .. }))));
    }
}

#[test]
fn note_accents_and_ghost_marks_round_trip_through_gpif() {
    use crate::model::Technique;

    let mut doc = crate::fixtures::power_chords();
    doc.bars[0].voices[0].beats[0].notes[0].techniques.extend([
        Technique::Accent,
        Technique::Staccato,
        Technique::Ghost,
        Technique::LetRing,
    ]);

    let payload = write(&doc);
    assert!(payload.contains("<Accent>9</Accent>"));
    assert!(payload.contains("<AntiAccent>Normal</AntiAccent>"));
    assert!(payload.contains("<LetRing/>"));
    let restored = parse(&payload).expect("payload parses");
    let techniques = &restored.bars[0].voices[0].beats[0].notes[0].techniques;
    for technique in [
        Technique::Accent,
        Technique::Staccato,
        Technique::Ghost,
        Technique::LetRing,
    ] {
        assert!(techniques.contains(&technique), "{technique:?} lost");
    }
}

#[test]
fn accent_bits_round_trip_as_separate_techniques() {
    use crate::model::Technique;

    for (technique, mark, bit, absent) in [
        (Technique::Accent, "Accent", "8", Technique::Staccato),
        (Technique::Staccato, "Staccato", "1", Technique::Accent),
    ] {
        let mut doc = crate::fixtures::power_chords();
        doc.bars[0].voices[0].beats[0].notes[0]
            .techniques
            .push(technique);

        let payload = write(&doc);
        assert!(payload.contains(&format!("<Accent>{bit}</Accent>")));
        let restored = parse(&payload).expect("payload parses");
        let techniques = &restored.bars[0].voices[0].beats[0].notes[0].techniques;
        assert!(techniques.contains(&technique), "{mark} lost for bit {bit}");
        assert!(
            !techniques.contains(&absent),
            "{absent:?} added for bit {bit}"
        );
    }
}

#[test]
fn heavy_accent_and_tremolo_subdivisions_round_trip() {
    use crate::model::Technique;

    for subdivision in [8, 16, 32] {
        let mut doc = crate::fixtures::power_chords();
        doc.bars[0].voices[0].beats[0].notes[0].techniques.extend([
            Technique::HeavyAccent,
            Technique::TremoloPicking { subdivision },
        ]);
        let payload = write(&doc);
        assert!(payload.contains("<Accent>4</Accent>"));
        assert!(payload.contains(&format!("<Tremolo>1/{subdivision}</Tremolo>")));
        let restored = parse(&payload).expect("payload parses");
        let techniques = &restored.bars[0].voices[0].beats[0].notes[0].techniques;
        assert!(techniques.contains(&Technique::HeavyAccent));
        assert!(techniques.contains(&Technique::TremoloPicking { subdivision }));
    }
}

#[test]
fn beat_pick_strokes_are_written_and_read_back() {
    let mut doc = crate::fixtures::power_chords();
    let beats = &mut doc.bars[0].voices[0].beats;
    beats[0].pick_stroke = Some(PickStroke::Down);
    beats[1].pick_stroke = Some(PickStroke::Up);
    let payload = write(&doc);
    assert!(payload.contains(
        "<Properties><Property name=\"PickStroke\"><Direction>Down</Direction></Property></Properties></Beat>"
    ));
    assert!(payload.contains("<Direction>Up</Direction>"));
    let back = parse(&payload).unwrap();
    let strokes: Vec<_> = back.bars[0].voices[0]
        .beats
        .iter()
        .map(|b| b.pick_stroke)
        .collect();
    assert_eq!(
        strokes[..3],
        [Some(PickStroke::Down), Some(PickStroke::Up), None]
    );
}

#[test]
fn a_beat_without_a_pick_stroke_writes_no_beat_properties() {
    let payload = write(&crate::fixtures::power_chords());
    assert!(!payload.contains("PickStroke"));
}

#[test]
fn a_tuning_set_after_reading_is_saved_even_when_notes_are_patched_in_place() {
    use super::super::Gp;
    use crate::format::{ReadFormat, WriteFormat};
    let bytes = Gp::write(&crate::fixtures::power_chords()).unwrap();
    let mut doc = Gp::read(&bytes).unwrap();
    crate::pitch::retune_preserve_fingering(&mut doc, 0, "Drop A").unwrap();
    let saved = Gp::read(&Gp::write(&doc).unwrap()).unwrap();
    assert_eq!(saved.tracks[0].tuning, doc.tracks[0].tuning);
    assert_eq!(
        saved.bars[0].voices[0].beats[0].notes[0].midi,
        doc.bars[0].voices[0].beats[0].notes[0].midi
    );
}

fn shown_diagrams(doc: &Document) -> Vec<Option<ChordDiagram>> {
    doc.bars
        .iter()
        .flat_map(|bar| &bar.voices)
        .flat_map(|voice| &voice.beats)
        .map(|beat| beat.chord_diagram.clone())
        .collect()
}

#[test]
fn chord_diagrams_are_written_and_read_back_on_their_beats() {
    let doc = crate::fixtures::chord_diagrams();
    let restored = parse(&write(&doc)).unwrap();
    assert_eq!(shown_diagrams(&restored), shown_diagrams(&doc));
    assert!(shown_diagrams(&doc)
        .iter()
        .flatten()
        .any(|d| d.base_fret > 0));
}

#[test]
fn a_diagram_shown_twice_is_one_item_of_the_staff_collection() {
    let payload = write(&crate::fixtures::chord_diagrams());
    let collection = payload
        .split("<Property name=\"DiagramCollection\"><Items>")
        .nth(1)
        .and_then(|rest| rest.split("</Items>").next())
        .expect("a diagram collection");
    assert_eq!(collection.matches("<Item ").count(), 3, "E5, A5 and G5");
    // E5 is item 0, so both of its beats name it.
    assert_eq!(payload.matches("<Chord>0</Chord>").count(), 2);
    assert_eq!(payload.matches("<Chord>").count(), 4);
    // Guitar Pro reads the working set beside the collection; both hold every item.
    let working_set = payload
        .split("<Property name=\"DiagramWorkingSet\"><Items>")
        .nth(1)
        .and_then(|rest| rest.split("</Items>").next());
    assert_eq!(working_set, Some(collection));
}

#[test]
fn a_track_without_chord_diagrams_writes_empty_collections_and_no_beat_chord() {
    let payload = write(&crate::fixtures::power_chords());
    assert!(payload.contains("<Property name=\"DiagramCollection\"><Items/></Property>"));
    assert!(payload.contains("<Property name=\"DiagramWorkingSet\"><Items/></Property>"));
    assert!(!payload.contains("<Item "));
    assert!(!payload.contains("<Chord>"));
}

#[test]
fn a_chord_name_with_markup_characters_survives() {
    let mut doc = crate::fixtures::chord_diagrams();
    let beat = &mut doc.bars[0].voices[0].beats[0];
    let diagram = beat.chord_diagram.as_mut().unwrap();
    diagram.name = "E5 \"<&amp;>\" 'x'".into();
    diagram.show_name = false;
    let restored = parse(&write(&doc)).unwrap();
    assert_eq!(shown_diagrams(&restored), shown_diagrams(&doc));
}

#[test]
fn a_chord_diagram_set_after_reading_is_saved_even_when_notes_are_patched_in_place() {
    use super::super::Gp;
    use crate::format::{ReadFormat, WriteFormat};
    let bytes = Gp::write(&crate::fixtures::power_chords()).unwrap();
    let mut doc = Gp::read(&bytes).unwrap();
    let diagram = ChordDiagram::new("D5", vec![Some(0), Some(0), Some(0), None, None, None]);
    doc.bars[0].voices[0].beats[0].chord_diagram = Some(diagram.clone());
    doc.bars[0].voices[0].beats[0].notes[0].fret = Some(1);
    let saved = Gp::read(&Gp::write(&doc).unwrap()).unwrap();
    assert_eq!(
        saved.bars[0].voices[0].beats[0].chord_diagram,
        Some(diagram)
    );
    assert_eq!(saved.bars[0].voices[0].beats[0].notes[0].fret, Some(1));
}

#[test]
fn verses_are_written_on_the_beat_they_are_placed_on() {
    let mut doc = parse(
        "<GPIF><MasterTrack><Tracks>0</Tracks></MasterTrack><Tracks><Track id=\"0\"/></Tracks>\
         <MasterBars><MasterBar><Time>4/4</Time><Bars>0</Bars></MasterBar></MasterBars>\
         <Bars><Bar id=\"0\"><Voices>0 -1 -1 -1</Voices></Bar></Bars>\
         <Voices><Voice id=\"0\"><Beats>0 1</Beats></Voice></Voices>\
         <Beats><Beat id=\"0\"><Rhythm ref=\"0\"/></Beat><Beat id=\"1\"><Rhythm ref=\"0\"/></Beat></Beats>\
         <Notes/><Rhythms><Rhythm id=\"0\"><NoteValue>Half</NoteValue></Rhythm></Rhythms></GPIF>",
    )
    .unwrap();
    doc.lyrics.clear();
    let placed = std::collections::HashMap::from([((0, 0, 1), vec!["la"])]);
    let written = parse(&write_placed(&doc, &placed)).unwrap();
    let beats = &written.bars[0].voices[0].beats;
    assert_eq!(beats.len(), 2);
    assert_eq!(written.lyrics_by_beat(0).get(&(0, 0, 1)), Some(&vec!["la"]));
    assert_eq!(written.lyrics_by_beat(0).get(&(0, 0, 0)), None);
}
