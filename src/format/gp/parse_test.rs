use super::*;

use std::collections::BTreeMap;

#[test]
fn generator_metadata_round_trips_through_gp_payload() {
    let mut document = crate::fixtures::repeated_frets();
    document.tracks[0].generator_metadata = Some(crate::model::GeneratorMetadata {
        engine: "test.engine".into(),
        archetype: Some("test-role".into()),
        settings: BTreeMap::from([("seed".into(), "7".into())]),
    });
    let payload = super::super::write::write(&document);
    let restored = parse(&payload).expect("metadata payload parses");
    assert_eq!(
        restored.tracks[0].generator_metadata,
        document.tracks[0].generator_metadata
    );
}

#[test]
fn tempo_automations_round_trip_as_master_track_entries() {
    let document = crate::fixtures::tempo_changes();
    let payload = super::super::write::write(&document);
    let restored = parse(&payload).expect("tempo payload parses");
    assert_eq!(restored.tempo_map, document.tempo_map);
    let reencoded = super::super::write::write(&restored);
    assert_eq!(
        reencoded, payload,
        "re-encoding must be byte-identical, not just tempo-equal"
    );
}

#[test]
fn tempo_is_written_in_the_gp8_automation_spelling() {
    let document = crate::fixtures::tempo_changes();
    let payload = super::super::write::write(&document);
    assert!(
        payload.contains(
            "<MasterTrack><Tracks>0</Tracks><Automations><Automation><Type>Tempo</Type>\
             <Linear>false</Linear><Bar>0</Bar><Position>0</Position>\
             <Visible>true</Visible><Value>105 2</Value></Automation>"
        ),
        "earliest tempo must be a GP8-style element-form automation"
    );
    assert!(
        payload.contains("<Linear>true</Linear>"),
        "the gradual tempo must keep its linear flag"
    );
}

#[test]
fn tempo_is_read_from_older_attribute_spellings_too() {
    let document = crate::fixtures::tempo_changes();
    let payload = super::super::write::write(&document);
    let older = payload
        .replace(
            "<Automation><Type>Tempo</Type>",
            "<Automation type=\"Tempo\" id=\"Tempo-0\">",
        )
        .replace(
            "<Value>72 2</Value>",
            "<Value><TempoValue units=\"BPM\">72</TempoValue></Value>",
        );
    let restored = parse(&older).expect("attribute-form tempo parses");
    assert_eq!(restored.tempo_map, document.tempo_map);
}

/// A drum-kit instrument set whose articulations, in flattened order, sound
/// kick (36), snare (38) and closed hi-hat (42).
const KIT: &str = "<InstrumentSet><Name>Drums</Name><Type>drumKit</Type><Elements>\
    <Element><Name>Kick</Name><Articulations><Articulation><Name>Kick</Name>\
    <OutputMidiNumber>36</OutputMidiNumber></Articulation></Articulations></Element>\
    <Element><Name>Snare</Name><Articulations><Articulation><Name>Snare</Name>\
    <OutputMidiNumber>38</OutputMidiNumber></Articulation></Articulations></Element>\
    <Element><Name>Hat</Name><Articulations><Articulation><Name>Closed</Name>\
    <OutputMidiNumber>42</OutputMidiNumber></Articulation></Articulations></Element>\
    </Elements></InstrumentSet>";

#[test]
fn kit_articulation_indices_resolve_through_the_instrument_set() {
    // Notes name their instrument only by index into the kit, with no pitch:
    // without the kit table, index 1 is not a percussion key and the hit is
    // an unknown instrument.
    let mut document = crate::fixtures::drum_patterns();
    for note in document
        .bars
        .iter_mut()
        .flat_map(|bar| bar.voices.iter_mut())
        .flat_map(|voice| voice.beats.iter_mut())
        .flat_map(|beat| beat.notes.iter_mut())
    {
        note.articulation = match note.midi {
            Some(36) => Some(0),
            Some(38) => Some(1),
            _ => Some(2),
        };
        note.midi = None;
    }
    let payload =
        super::super::write::write(&document).replacen("</Name>", &format!("</Name>{KIT}"), 1);
    assert!(payload.contains(&format!("<Name><![CDATA[drums]]></Name>{KIT}")));
    let restored = parse(&payload).expect("kit payload parses");
    let table: Vec<(i32, u8)> = restored.tracks[0]
        .percussion_articulations
        .iter()
        .map(|mapping| (mapping.raw_id, mapping.midi))
        .collect();
    assert_eq!(table, [(0, 36), (1, 38), (2, 42)]);
}

#[test]
fn bend_values_written_as_decimals_are_read() {
    // Guitar Pro spells `<Float>100.000000</Float>`; reading only integers
    // turned every such bend into a flat one.
    let document = crate::fixtures::every_technique();
    let payload = super::super::write::write(&document)
        .replace("<Float>50</Float>", "<Float>50.000000</Float>")
        .replace("<Float>100</Float>", "<Float>100.000000</Float>");
    assert!(payload.contains("<Float>100.000000</Float>"));
    let restored = parse(&payload).expect("decimal bend payload parses");
    let bends: Vec<Technique> = restored
        .bars
        .iter()
        .flat_map(|bar| bar.voices.iter())
        .flat_map(|voice| voice.beats.iter())
        .flat_map(|beat| beat.notes.iter())
        .flat_map(|note| note.techniques.iter().copied())
        .filter(|technique| matches!(technique, Technique::Bend { .. }))
        .collect();
    let expected = Technique::Bend {
        origin: 0,
        middle: 50,
        dest: 100,
    };
    assert_eq!(bends, vec![expected; 4]);
}

#[test]
fn effects_without_model_support_are_retained_for_import_reports() {
    let document = crate::fixtures::repeated_frets();
    let payload = super::super::write::write(&document)
        .replacen(
            "</Note>",
            "<Accent>4</Accent><Vibrato>Wide</Vibrato><Trill>1</Trill>\
             <WhammyBar><OriginValue>0</OriginValue></WhammyBar><PickStroke>Down</PickStroke></Note>",
            1,
        )
        .replacen(
            "</Beat>",
            "<Tremolo>1/8</Tremolo></Beat>",
            1,
        );
    let restored = parse(&payload).expect("GPIF payload with unmodeled effects parses");
    let first = &restored.bars[0].voices[0].beats[0].notes[0].techniques;
    assert!(first.contains(&Technique::HeavyAccent));
    assert!(first.contains(&Technique::TremoloPicking { subdivision: 8 }));
    for effect in [
        UnsupportedTechnique::WideVibrato,
        UnsupportedTechnique::Trill,
        UnsupportedTechnique::WhammyBar,
        UnsupportedTechnique::PickStroke,
    ] {
        assert!(
            first.contains(&Technique::Unsupported(effect)),
            "missing {effect:?}: {first:?}"
        );
    }
}

/// Replaces the first track's body with a name, a standard tuning and `extra`,
/// so a test sees exactly the sound and MIDI elements it spells out.
fn with_track_body(payload: &str, extra: &str) -> String {
    let start = payload.find("<Track id=").expect("a track");
    let open = start + payload[start..].find('>').expect("track tag") + 1;
    let close = open + payload[open..].find("</Track>").expect("closed track");
    format!(
        "{}<Name><![CDATA[Guitar]]></Name><Staves><Staff><Properties><Property name=\"Tuning\"><Pitches>40 45 50 55 59 64</Pitches></Property></Properties></Staff></Staves>{extra}{}",
        &payload[..open],
        &payload[close..]
    )
}

#[test]
fn initial_sound_selected_by_bar_zero_sound_automation() {
    let document = crate::fixtures::repeated_frets();
    let payload = super::super::write::write(&document);
    let sounds_xml = r#"<Sounds>
        <Sound>
            <Name><![CDATA[Distortion Guitar]]></Name>
            <Label><![CDATA[Distortion Guitar]]></Label>
            <Path>Stringed/Electric Guitars/Distortion Guitar</Path>
            <Role>Factory</Role>
            <MIDI><Program>30</Program></MIDI>
        </Sound>
        <Sound>
            <Name><![CDATA[Overdriven Guitar]]></Name>
            <Label><![CDATA[Overdriven Guitar]]></Label>
            <Path>Stringed/Electric Guitars/Overdrive Guitar</Path>
            <Role>Factory</Role>
            <MIDI><Program>29</Program></MIDI>
        </Sound>
    </Sounds>
    <Automations>
        <Automation>
            <Type>Sound</Type>
            <Bar>0</Bar>
            <Position>0</Position>
            <Value><![CDATA[Stringed/Electric Guitars/Overdrive Guitar;Overdriven Guitar;Factory]]></Value>
        </Automation>
    </Automations>"#;
    let modified = with_track_body(&payload, sounds_xml);
    let restored = parse(&modified).expect("multi-sound payload parses");
    assert_eq!(
        restored.tracks[0].midi_program,
        Some(29),
        "bar-0 automation must select Overdriven Guitar (29) over first sound (30)"
    );
}

#[test]
fn initial_sound_selected_by_forced_sound_when_bar_zero_automation_absent() {
    let document = crate::fixtures::repeated_frets();
    let payload = super::super::write::write(&document);
    let sounds_xml = r#"<ForcedSound>1</ForcedSound>
    <Sounds>
        <Sound>
            <Name><![CDATA[Distortion Guitar]]></Name>
            <MIDI><Program>30</Program></MIDI>
        </Sound>
        <Sound>
            <Name><![CDATA[Clean Guitar]]></Name>
            <MIDI><Program>27</Program></MIDI>
        </Sound>
    </Sounds>"#;
    let modified = with_track_body(&payload, sounds_xml);
    let restored = parse(&modified).expect("forced sound payload parses");
    assert_eq!(
        restored.tracks[0].midi_program,
        Some(27),
        "ForcedSound must select index 1 (Clean Guitar: 27)"
    );
}

#[test]
fn initial_sound_falls_back_to_first_sound() {
    let document = crate::fixtures::repeated_frets();
    let payload = super::super::write::write(&document);
    let sounds_xml = r#"<Sounds>
        <Sound>
            <Name><![CDATA[Distortion Guitar]]></Name>
            <MIDI><Program>30</Program></MIDI>
        </Sound>
        <Sound>
            <Name><![CDATA[Clean Guitar]]></Name>
            <MIDI><Program>27</Program></MIDI>
        </Sound>
    </Sounds>"#;
    let modified = with_track_body(&payload, sounds_xml);
    let restored = parse(&modified).expect("fallback first sound payload parses");
    assert_eq!(
        restored.tracks[0].midi_program,
        Some(30),
        "when neither automation nor ForcedSound is present, first sound is selected"
    );
}

#[test]
fn program_and_channel_fall_back_to_older_producer_spellings() {
    let document = crate::fixtures::repeated_frets();
    let payload = super::super::write::write(&document);
    let gm_xml =
        r#"<GeneralMidi><Program>25</Program><PrimaryChannel>3</PrimaryChannel></GeneralMidi>"#;
    let modified = with_track_body(&payload, gm_xml);
    let restored = parse(&modified).expect("GeneralMidi fallback payload parses");
    assert_eq!(restored.tracks[0].midi_program, Some(25));
    assert_eq!(restored.tracks[0].midi_channel, Some(3));
}

#[test]
fn a_drum_staff_of_zero_pitches_parses_to_an_empty_tuning() {
    let payload = super::super::write::write(&crate::fixtures::drum_patterns());
    assert!(payload.contains("<Pitches>0 0 0 0 0 0</Pitches>"));
    let restored = parse(&payload).expect("drum payload parses");
    assert!(restored.tracks[0].tuning.is_empty());
}

#[test]
fn a_harmonic_kind_is_read_from_its_htype_child() {
    let mut doc = crate::fixtures::power_chords();
    doc.bars[0].voices[0].beats[0].notes[0].techniques = vec![crate::model::Technique::Harmonic {
        kind: crate::model::HarmonicKind::Tap,
        fret: Some(12),
    }];
    let payload = super::super::write::write(&doc);
    let restored = parse(&payload).expect("payload parses");
    assert_eq!(
        restored.bars[0].voices[0].beats[0].notes[0].techniques,
        vec![crate::model::Technique::Harmonic {
            kind: crate::model::HarmonicKind::Tap,
            fret: Some(12),
        }]
    );
}

#[test]
fn a_tuning_on_the_track_is_read_when_the_staff_has_none() {
    // Guitar Pro 6 keeps the tuning among the track's own properties.
    let xml = r#"<GPIF><Tracks><Track id="0"><Name>G</Name><Properties><Property name="Tuning"><Pitches>38 45 50 55 59 64</Pitches></Property></Properties></Track></Tracks></GPIF>"#;
    let doc = parse(xml).unwrap();
    assert_eq!(doc.tracks[0].tuning, [38, 45, 50, 55, 59, 64]);
}

#[test]
fn gp7_beat_lyrics_keep_empty_verse_slots_and_override_track_text() {
    let payload = super::super::write::write(&crate::fixtures::power_chords());
    let payload = payload
        .replacen(
            "<Text><![CDATA[]]></Text>",
            "<Text><![CDATA[old]]></Text>",
            1,
        )
        .replacen(
            "</Beat>",
            "<Lyrics><Line/><Line><![CDATA[ sea & sky ]]></Line></Lyrics></Beat>",
            1,
        )
        .replace("<GPVersion>8.1.5", "<GPVersion>7.6.0");
    let doc = parse(&payload).unwrap();
    assert_eq!(doc.lyric_lines(0)[0].text, "old");
    assert_eq!(doc.lyrics_by_beat(0)[&(0, 0, 0)], ["", " sea & sky "]);
    let reread = parse(&super::super::write::write(&doc)).unwrap();
    assert_eq!(reread.lyrics_by_beat(0), doc.lyrics_by_beat(0));
}

#[test]
fn an_unknown_grace_spelling_leaves_the_notes_plain() {
    let mut doc = crate::fixtures::power_chords();
    for note in &mut doc.bars[0].voices[0].beats[0].notes {
        note.techniques
            .push(crate::model::Technique::Grace { on_beat: true });
    }
    let payload = super::super::write::write(&doc).replace(
        "<GraceNotes>OnBeat</GraceNotes>",
        "<GraceNotes>Sideways</GraceNotes>",
    );
    let back = parse(&payload).expect("parses");
    for note in &back.bars[0].voices[0].beats[0].notes {
        assert!(!note
            .techniques
            .iter()
            .any(|t| matches!(t, crate::model::Technique::Grace { .. })));
    }
}

#[test]
fn note_accents_and_ghost_marks_are_read_from_gpif() {
    let payload = super::super::write::write(&crate::fixtures::power_chords()).replacen(
        "</Properties></Note>",
        "</Properties><Accent>9</Accent><AntiAccent>Normal</AntiAccent></Note>",
        1,
    );

    let restored = parse(&payload).expect("GPIF parses");
    let techniques = &restored.bars[0].voices[0].beats[0].notes[0].techniques;
    for technique in [Technique::Accent, Technique::Staccato, Technique::Ghost] {
        assert!(techniques.contains(&technique), "{technique:?} lost");
    }
}

#[test]
fn accent_bits_are_read_as_separate_techniques() {
    for (bit, expected, absent) in [
        ("8", Technique::Accent, Technique::Staccato),
        ("1", Technique::Staccato, Technique::Accent),
    ] {
        let payload = super::super::write::write(&crate::fixtures::power_chords()).replacen(
            "</Properties></Note>",
            &format!("</Properties><Accent>{bit}</Accent></Note>"),
            1,
        );

        let restored = parse(&payload).expect("GPIF parses");
        let techniques = &restored.bars[0].voices[0].beats[0].notes[0].techniques;
        assert!(
            techniques.contains(&expected),
            "{expected:?} lost for bit {bit}"
        );
        assert!(
            !techniques.contains(&absent),
            "{absent:?} added for bit {bit}"
        );
    }
}

#[test]
fn note_let_ring_child_is_read_from_gpif() {
    let mut doc = crate::fixtures::power_chords();
    doc.bars[0].voices[0].beats[0].notes[0]
        .techniques
        .push(Technique::LetRing);
    let payload = super::super::write::write(&doc)
        .replace("<LetRing/>", "")
        .replacen("</Properties></Note>", "</Properties><LetRing/></Note>", 1);

    let restored = parse(&payload).expect("GPIF parses");
    assert!(restored.bars[0].voices[0].beats[0].notes[0]
        .techniques
        .contains(&Technique::LetRing));
}

#[test]
fn beat_let_ring_applies_to_every_note_of_the_beat() {
    let doc = crate::fixtures::power_chords();
    let payload = super::super::write::write(&doc).replacen(
        "<Beat id=\"0\">",
        "<Beat id=\"0\"><LetRing/>",
        1,
    );
    assert!(
        payload.contains("<Beat id=\"0\"><LetRing/>"),
        "fixture shape changed"
    );

    let restored = parse(&payload).expect("GPIF parses");
    let notes = &restored.bars[0].voices[0].beats[0].notes;
    assert!(!notes.is_empty());
    assert!(notes
        .iter()
        .all(|n| n.techniques.contains(&Technique::LetRing)));
}

#[test]
fn a_beat_pick_stroke_is_read_from_its_property() {
    let document = crate::fixtures::repeated_frets();
    let payload = super::super::write::write(&document)
        .replacen(
            "</Beat>",
            "<Properties><Property name=\"PickStroke\"><Direction>Down</Direction></Property></Properties></Beat>",
            1,
        )
        .replacen(
            "</Beat><Beat",
            "<Properties><Property name=\"PickStroke\"><Direction>Up</Direction></Property></Properties></Beat><Beat",
            2,
        );
    let restored = parse(&payload).unwrap();
    let beats = &restored.bars[0].voices[0].beats;
    assert_eq!(beats[0].pick_stroke, Some(PickStroke::Down));
    assert_eq!(beats[1].pick_stroke, Some(PickStroke::Up));
    assert_eq!(beats[2].pick_stroke, None);
    assert!(
        beats[0].notes[0]
            .techniques
            .iter()
            .all(|t| !matches!(t, Technique::Unsupported(UnsupportedTechnique::PickStroke))),
        "a modelled stroke is no longer an unsupported effect"
    );
}

#[test]
fn a_beat_pick_stroke_in_an_unknown_spelling_is_still_reported() {
    let payload = super::super::write::write(&crate::fixtures::repeated_frets()).replacen(
        "</Beat>",
        "<Properties><Property name=\"PickStroke\"><Direction>Sideways</Direction></Property></Properties></Beat>",
        1,
    );
    let beat = &parse(&payload).unwrap().bars[0].voices[0].beats[0];
    assert_eq!(beat.pick_stroke, None);
    assert!(beat.notes[0]
        .techniques
        .contains(&Technique::Unsupported(UnsupportedTechnique::PickStroke)));
}

/// The spellings real Guitar Pro 7 and 8 files use for effects the model does not hold: a
/// `Whammy` element with attributes, beat properties and note properties. Reading none of them
/// made an import report nothing while the effect was gone from the export.
#[test]
fn effects_spelled_as_real_files_spell_them_are_reported() {
    let document = crate::fixtures::repeated_frets();
    let payload = super::super::write::write(&document)
        .replacen(
            "</Beat>",
            "<Whammy originValue=\"0.000000\" middleValue=\"-100.000000\" destinationValue=\"0.000000\" \
             originOffset=\"0.000000\" middleOffset1=\"25.000000\" middleOffset2=\"25.000000\" \
             destinationOffset=\"50.000000\" /><Arpeggio>Up</Arpeggio><Legato>Normal</Legato>\
             <Hairpin>Crescendo</Hairpin><Fadding>FadeOut</Fadding><FreeText><![CDATA[v/octaver]]></FreeText>\
             <Properties><Property name=\"Brush\"><Direction>Down</Direction></Property>\
             <Property name=\"Slapped\"><Enable /></Property><Property name=\"Popped\"><Enable /></Property>\
             <Property name=\"VibratoWTremBar\"><Strength>Slight</Strength></Property></Properties></Beat>",
            1,
        )
        .replacen(
            "</Properties></Note>",
            "<Property name=\"LeftHandTapped\"><Enable /></Property>\
             <Property name=\"BendOriginOffset\"><Float>0.000000</Float></Property></Properties></Note>",
            1,
        );
    let restored = parse(&payload).expect("GPIF payload with real effect spellings parses");
    let first = &restored.bars[0].voices[0].beats[0].notes[0].techniques;
    for effect in [
        UnsupportedTechnique::WhammyBar,
        UnsupportedTechnique::Arpeggio,
        UnsupportedTechnique::Legato,
        UnsupportedTechnique::Hairpin,
        UnsupportedTechnique::Fade,
        UnsupportedTechnique::FreeText,
        UnsupportedTechnique::Brush,
        UnsupportedTechnique::Slap,
        UnsupportedTechnique::Pop,
        UnsupportedTechnique::WideVibrato,
        UnsupportedTechnique::LeftHandTap,
        UnsupportedTechnique::BendTiming,
    ] {
        assert!(
            first.contains(&Technique::Unsupported(effect)),
            "missing {effect:?}: {first:?}"
        );
    }
}

/// A harmonic is written with the `Harmonic` enable flag that Guitar Pro files carry next to the
/// type and the node fret.
#[test]
fn a_written_harmonic_carries_the_enable_property() {
    let mut document = crate::fixtures::repeated_frets();
    document.bars[0].voices[0].beats[0].notes[0]
        .techniques
        .push(Technique::Harmonic {
            kind: crate::model::HarmonicKind::Natural,
            fret: Some(12),
        });
    let payload = super::super::write::write(&document);
    assert!(
        payload.contains("<Property name=\"Harmonic\"><Enable/></Property>"),
        "no Harmonic enable in the payload"
    );
    let restored = parse(&payload).expect("parses");
    assert!(restored.bars[0].voices[0].beats[0].notes[0]
        .techniques
        .iter()
        .any(|t| matches!(t, Technique::Harmonic { .. })));
}

/// Guitar Pro 7 and 8 name the alternate endings of a bar `<AlternateEndings>1 2</AlternateEndings>`.
/// The reader looked for another element, so every volta of a real file was lost on import.
#[test]
fn alternate_endings_are_read_and_written_as_real_files_spell_them() {
    let mut document = crate::fixtures::repeated_frets();
    document.master_bars[0].alternate_ending = 0b101;
    let payload = super::super::write::write(&document);
    assert!(
        payload.contains("<AlternateEndings>1 3</AlternateEndings>"),
        "passes 1 and 3 are written as numbers"
    );
    assert_eq!(
        parse(&payload).expect("parses").master_bars[0].alternate_ending,
        0b101
    );

    let real = payload.replacen(
        "<AlternateEndings>1 3</AlternateEndings>",
        "<AlternateEndings>2</AlternateEndings>",
        1,
    );
    assert_eq!(
        parse(&real).expect("parses").master_bars[0].alternate_ending,
        0b10
    );

    let old = payload.replacen(
        "<AlternateEndings>1 3</AlternateEndings>",
        "<Alternative mask=\"3\"/>",
        1,
    );
    assert_eq!(
        parse(&old).expect("parses").master_bars[0].alternate_ending,
        3
    );
}

/// A master bar lists one bar per staff, not per track. A track with two staves (a piano) shifted
/// every later track onto the wrong staff and its second staff was never read, with nothing to
/// say so.
#[test]
fn a_track_with_two_staves_keeps_its_first_and_counts_the_other() {
    let document = crate::fixtures::repeated_frets();
    let plain = parse(&super::super::write::write(&document)).expect("parses");
    let payload = super::super::write::write(&document)
        .replacen("</Staff></Staves>", "</Staff><Staff></Staff></Staves>", 1)
        .replace("</Bars></MasterBar>", " 9999</Bars></MasterBar>");
    let restored = parse(&payload).expect("parses");
    assert_eq!(restored.extra_staves(0), 1);
    assert_eq!(plain.extra_staves(0), 0);
    let ids = |doc: &Document| {
        doc.master_bars
            .iter()
            .map(|m| m.bar_ids.clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(
        ids(&restored),
        ids(&plain),
        "the first staff's bar stays the track's bar"
    );
}

/// A staff diagram collection in the spelling Guitar Pro 7 and 8 use: frets relative to the
/// base fret, fingers as positions, display flags as properties, a chord-theory child the
/// model does not hold, and an item with a name and no grid.
const GP_DIAGRAMS: &str = "<Property name=\"DiagramCollection\"><Items>\
<Item id=\"7\" name=\"Am\"><Diagram stringCount=\"6\" fretCount=\"4\" baseFret=\"0\" barsStates=\"1 1 1 1 1 1\">\
<Fret string=\"1\" fret=\"0\"/><Fret string=\"2\" fret=\"2\"/><Fret string=\"3\" fret=\"2\"/>\
<Fret string=\"4\" fret=\"1\"/><Fret string=\"5\" fret=\"0\"/>\
<Fingering><Position finger=\"Middle\" fret=\"2\" string=\"2\"/><Position finger=\"Rank\" fret=\"2\" string=\"3\"/>\
<Position finger=\"Index\" fret=\"1\" string=\"4\"/><Position finger=\"None\" fret=\"0\" string=\"5\"/></Fingering>\
<Property name=\"ShowName\" type=\"bool\" value=\"true\"/><Property name=\"ShowDiagram\" type=\"bool\" value=\"true\"/>\
<Property name=\"ShowFingering\" type=\"bool\" value=\"false\"/></Diagram>\
<Chord><KeyNote step=\"A\" accidental=\"Natural\"/></Chord></Item>\
<Item id=\"9\" name=\"B5\"><Diagram stringCount=\"6\" fretCount=\"5\" baseFret=\"6\">\
<Fret string=\"1\" fret=\"1\"/><Fret string=\"2\" fret=\"3\"/><Fret string=\"9\" fret=\"3\"/></Diagram></Item>\
<Item id=\"12\" name=\"N.C.\"/></Items></Property>";

fn with_chords_on_beats(payload: &str) -> String {
    [7, 9, 12, 99]
        .iter()
        .enumerate()
        .fold(payload.to_string(), |payload, (beat, chord)| {
            payload.replacen(
                &format!("<Beat id=\"{beat}\">"),
                &format!("<Beat id=\"{beat}\"><Chord>{chord}</Chord>"),
                1,
            )
        })
}

fn read_diagrams(payload: &str) -> Vec<Option<ChordDiagram>> {
    parse(payload).unwrap().bars[0].voices[0].beats[..4]
        .iter()
        .map(|beat| beat.chord_diagram.clone())
        .collect()
}

fn expected_gp_diagrams() -> Vec<Option<ChordDiagram>> {
    let mut am = ChordDiagram::new(
        "Am",
        vec![None, Some(0), Some(2), Some(2), Some(1), Some(0)],
    );
    am.fret_count = 4;
    am.fingers[2] = Some(Finger::Middle);
    am.fingers[3] = Some(Finger::Ring);
    am.fingers[4] = Some(Finger::Index);
    am.show_fingering = false;
    let mut b5 = ChordDiagram::new("B5", vec![None, Some(7), Some(9), None, None, None]);
    b5.base_fret = 6;
    let mut no_chord = ChordDiagram::new("N.C.", Vec::new());
    no_chord.show_diagram = false;
    no_chord.show_fingering = false;
    vec![Some(am), Some(b5), Some(no_chord), None]
}

#[test]
fn chord_diagrams_are_read_from_the_staff_collection_by_the_beat_chord_id() {
    let payload = super::super::write::write(&crate::fixtures::repeated_frets()).replacen(
        "<Staff><Properties>",
        &format!("<Staff><Properties>{GP_DIAGRAMS}"),
        1,
    );
    assert_eq!(
        read_diagrams(&with_chords_on_beats(&payload)),
        expected_gp_diagrams()
    );
}

#[test]
fn guitar_pro_6_chord_diagrams_are_read_from_the_track_properties() {
    let payload = super::super::write::write(&crate::fixtures::repeated_frets()).replacen(
        "<Track id=\"0\">",
        &format!(
            "<Track id=\"0\"><Properties>{}</Properties>",
            GP_DIAGRAMS.replace("DiagramCollection", "ChordCollection")
        ),
        1,
    );
    assert_eq!(
        read_diagrams(&with_chords_on_beats(&payload)),
        expected_gp_diagrams()
    );
}
