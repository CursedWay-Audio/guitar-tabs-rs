use super::*;

use super::super::parse::parse;
use super::super::write::write;
use crate::model::Document;

/// The `<Track>` elements of a payload, in order.
fn track_elements(payload: &str) -> Vec<&str> {
    let tracks = &payload[payload.find("<Tracks><Track").expect("track list")..];
    tracks
        .split("<Track id=")
        .skip(1)
        .map(|rest| &rest[..rest.find("</Track>").expect("closed track")])
        .collect()
}

fn drum_notes(doc: &Document) -> Vec<(Option<i32>, Option<i32>)> {
    doc.bars
        .iter()
        .flat_map(|bar| &bar.voices)
        .flat_map(|voice| &voice.beats)
        .flat_map(|beat| &beat.notes)
        .map(|note| (note.articulation, note.midi))
        .collect()
}

fn drum_notes_mut(doc: &mut Document) -> impl Iterator<Item = &mut crate::model::Note> {
    doc.bars
        .iter_mut()
        .flat_map(|b| &mut b.voices)
        .flat_map(|v| &mut v.beats)
        .flat_map(|b| &mut b.notes)
}

/// The MIDI note a written kit plays for articulation `index`.
fn kit_output(doc: &Document, track: usize, index: i32) -> Option<u8> {
    doc.tracks[track]
        .percussion_articulations
        .iter()
        .find(|a| a.raw_id == index)
        .map(|a| a.midi)
}

#[test]
fn regenerated_tracks_carry_a_complete_guitar_pro_instrument() {
    let mut doc = crate::fixtures::power_chords();
    let mut clean = doc.tracks[0].clone();
    clean.name = "Clean".into();
    clean.midi_program = Some(27);
    crate::edits::create_track(&mut doc, clean);
    let mut bass = doc.tracks[0].clone();
    bass.name = "Bass".into();
    bass.tuning = vec![25, 30, 35, 40];
    bass.midi_program = Some(33);
    crate::edits::create_track(&mut doc, bass);

    let payload = write(&doc);
    let tracks = track_elements(&payload);

    assert_eq!(tracks.len(), 3);
    for (track, (kind, path)) in tracks.iter().zip([
        (
            "electricGuitar",
            "Stringed/Electric Guitars/Distortion Guitar",
        ),
        ("electricGuitar", "Stringed/Electric Guitars/Clean Guitar"),
        ("electricBass", "Stringed/Basses/Crunch Bass"),
    ]) {
        assert!(track.contains(&format!("<Type>{kind}</Type>")), "{track}");
        assert!(track.contains(&format!("<Path>{path}</Path>")), "{track}");
        // Guitar Pro reads these alongside the instrument set.
        for element in [
            "<ShortName>",
            "<IconId>",
            "<PlayingStyle>",
            "<Transpose>",
            "<PlaybackState>",
        ] {
            assert!(track.contains(element), "{element} missing");
        }
        assert!(!track.contains("{{"), "unfilled placeholder in {track}");
    }
    assert!(tracks[2].contains("<Pitches>25 30 35 40</Pitches>"));
    assert!(tracks[2].contains("<Bitset>0000</Bitset>"));
}

#[test]
fn regenerated_track_settings_round_trip() {
    let mut doc = crate::fixtures::power_chords();
    let track = &mut doc.tracks[0];
    track.name = "Rhythm <L>".into();
    track.color = Some((1, 2, 3));
    track.midi_program = Some(29);
    track.midi_channel = Some(4);
    track.pan = Some(0.25);
    track.volume = Some(0.6);
    track.mute = true;
    let expected = track.clone();

    let payload = write(&doc);
    let restored = parse(&payload).expect("payload parses");
    let track = &restored.tracks[0];

    assert_eq!(track.name, expected.name);
    assert_eq!(track.color, expected.color);
    assert_eq!(track.tuning, expected.tuning);
    assert_eq!(track.midi_program, expected.midi_program);
    assert_eq!(track.midi_channel, expected.midi_channel);
    assert_eq!(track.pan, expected.pan);
    assert_eq!(track.volume, expected.volume);
    assert!(track.mute && !track.solo);
    assert_eq!(write(&restored), payload, "re-encoding is byte-identical");
}

#[test]
fn generated_drum_notes_point_at_the_kit_slot_of_their_pitch() {
    let mut doc = crate::fixtures::drum_patterns();
    // A generated or imported part: pitches, but no articulation index.
    for note in drum_notes_mut(&mut doc) {
        note.articulation = None;
    }

    let payload = write(&doc);
    assert!(track_elements(&payload)[0].contains("<Type>drumKit</Type>"));

    let restored = parse(&payload).expect("drum payload parses");
    let notes = drum_notes(&restored);
    assert!(!notes.is_empty());
    for (articulation, midi) in notes {
        let articulation = articulation.expect("every drum note has a kit slot");
        assert_eq!(kit_output(&restored, 0, articulation).map(i32::from), midi);
    }
    assert_eq!(write(&restored), payload, "re-encoding is byte-identical");
}

#[test]
fn a_source_kit_index_is_remapped_to_the_written_kit() {
    let mut doc = crate::fixtures::drum_patterns();
    // In the source kit, index 70 sounds the bass drum.
    doc.tracks[0].percussion_articulations = vec![crate::percussion::PercussionArticulation {
        raw_id: 70,
        midi: 36,
        role: crate::percussion::DrumRole::Kick,
    }];
    for note in drum_notes_mut(&mut doc) {
        if note.midi == Some(36) {
            note.articulation = Some(70);
            note.midi = None;
        }
    }

    let restored = parse(&write(&doc)).expect("drum payload parses");
    let kicks = drum_notes(&restored)
        .into_iter()
        .filter_map(|(articulation, _)| articulation)
        .filter(|a| kit_output(&restored, 0, *a) == Some(36))
        .count();
    assert!(kicks > 0, "kick notes still sound the bass drum");
}

#[test]
fn the_template_kit_maps_pitches_to_slots() {
    assert_eq!(kit().len(), 95);
    assert_eq!(kit_slot(36), Some(8));
    assert_eq!(kit_slot(38), Some(0));
    assert_eq!(kit_slot(127), None);
}

#[test]
fn a_pitch_the_kit_does_not_play_gets_no_articulation() {
    let track = &crate::fixtures::drum_patterns().tracks[0];
    // GM 84 is outside the template kit; index 3 plays another drum there.
    assert_eq!(kit_slot(84), None);
    assert_eq!(drum_articulation(track, &hit(Some(3), Some(84))), None);
    assert_eq!(drum_articulation(track, &hit(None, Some(84))), None);
}

fn hit(articulation: Option<i32>, midi: Option<i32>) -> crate::model::Note {
    crate::model::Note {
        origin: None,
        id: 0,
        midi,
        string: None,
        fret: None,
        articulation,
        techniques: Vec::new(),
    }
}

#[test]
fn an_index_the_source_kit_does_not_map_is_not_read_as_a_pitch() {
    let mut track = crate::fixtures::drum_patterns().tracks[0].clone();
    track.percussion_articulations = crate::percussion::articulation(70, 36)
        .into_iter()
        .collect();
    // 38 is a slot of the source kit, not the General MIDI snare.
    assert_eq!(drum_articulation(&track, &hit(Some(38), None)), None);
    assert_eq!(
        drum_articulation(&track, &hit(Some(70), None)),
        kit_slot(36)
    );
    // Without a source kit, an index is its General MIDI key.
    let generated = crate::fixtures::drum_patterns().tracks[0].clone();
    assert_eq!(
        drum_articulation(&generated, &hit(Some(38), None)),
        kit_slot(38)
    );
}

#[test]
fn the_secondary_channel_is_never_the_percussion_channel() {
    for (primary, secondary) in [(8, 8), (15, 15), (4, 5)] {
        let mut doc = crate::fixtures::power_chords();
        doc.tracks[0].midi_channel = Some(primary);
        let payload = write(&doc);
        let track = track_elements(&payload)[0];
        assert!(
            track.contains(&format!(
                "<PrimaryChannel>{primary}</PrimaryChannel><SecondaryChannel>{secondary}</SecondaryChannel>"
            )),
            "channel {primary}"
        );
    }
}

#[test]
fn lyrics_are_inserted_once_without_expanding_template_markers_in_text() {
    let song = crate::fixtures::power_chords();
    let lyrics = "<Lyrics><Line><Text><![CDATA[{{id}}]]></Text><Offset>0</Offset></Line></Lyrics>";
    let track = track_xml(&song.tracks[0], 0, "Track", "", lyrics, "");
    assert_eq!(track.matches(lyrics).count(), 1);
}

#[test]
fn every_template_fills_both_staff_diagram_collections() {
    let items = "<Items><Item id=\"0\" name=\"E5\"/></Items>";
    let mut bass = crate::fixtures::bass_line().tracks[0].clone();
    bass.midi_program = Some(33);
    let mut clean = crate::fixtures::power_chords().tracks[0].clone();
    clean.midi_program = Some(25);
    let tracks = [
        crate::fixtures::power_chords().tracks[0].clone(),
        clean,
        bass,
        crate::fixtures::drum_patterns().tracks[0].clone(),
    ];
    for track in &tracks {
        let xml = track_xml(track, 0, "Track", "", "", items);
        for name in ["DiagramCollection", "DiagramWorkingSet"] {
            let property = format!("<Property name=\"{name}\">{items}</Property>");
            assert_eq!(
                xml.matches(&property).count(),
                1,
                "{name} of {}",
                track.name
            );
        }
        let empty = track_xml(track, 0, "Track", "", "", "<Items/>");
        assert!(empty.contains("<Property name=\"DiagramCollection\"><Items/></Property>"));
    }
}
