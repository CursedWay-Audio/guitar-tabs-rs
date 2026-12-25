use std::collections::BTreeMap;

use crate::format::gp::{container, tree, EditsError, Gp};
use crate::format::ReadFormat;
use crate::model::{Beat, Document, Note, NoteValue, Rhythm};

/// Two bars of one track. Bar 0 (F4 clef, double bar) has two voices: beats 0
/// and 1 in the first, beat 2 in the second, under beat 0. Bar 1 has one beat.
/// Every beat and note carries an element no reader knows.
fn payload() -> String {
    let beat = |id: u32, notes: &str, dynamic: &str| {
        format!(
            "<Beat id=\"{id}\"><Dynamic>{dynamic}</Dynamic><Rhythm ref=\"0\"/>\
<Notes>{notes}</Notes><UnknownBeat n=\"{id}\"/></Beat>"
        )
    };
    let note = |id: u32, string: u32, fret: i32, midi: i32| {
        format!(
            "<Note id=\"{id}\"><UnknownNote n=\"{id}\"/><Properties>\
<Property name=\"Fret\"><Fret>{fret}</Fret></Property>\
<Property name=\"Midi\"><Number>{midi}</Number></Property>\
<Property name=\"String\"><String>{string}</String></Property></Properties></Note>"
        )
    };
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?><GPIF><GPVersion>8.1.5</GPVersion>\
<Score><Title><![CDATA[t]]></Title><Artist><![CDATA[a]]></Artist></Score>\
<MasterTrack><Tracks>0</Tracks><Automations><Automation><Type>Tempo</Type><Linear>false</Linear>\
<Bar>1</Bar><Position>0</Position><Visible>true</Visible><Value>90 2</Value></Automation></Automations></MasterTrack>\
<Tracks><Track id=\"0\"><Name><![CDATA[g]]></Name><UnknownTrack/><Staves><Staff><Properties>\
<Property name=\"Tuning\"><Pitches>40 45 50 55 59 64</Pitches></Property></Properties></Staff></Staves></Track></Tracks>\
<MasterBars><MasterBar><Time>4/4</Time><DoubleBar/><Bars>0</Bars><UnknownMaster/></MasterBar>\
<MasterBar><Time>4/4</Time><Bars>1</Bars></MasterBar></MasterBars>\
<Bars><Bar id=\"0\"><Clef>F4</Clef><Voices>0 1 -1 -1</Voices><UnknownBar/></Bar>\
<Bar id=\"1\"><Clef>G2</Clef><Voices>2 -1 -1 -1</Voices></Bar></Bars>\
<Voices><Voice id=\"0\"><Beats>0 1</Beats><UnknownVoice/></Voice><Voice id=\"1\"><Beats>2</Beats></Voice>\
<Voice id=\"2\"><Beats>3</Beats></Voice></Voices>\
<Beats>{}{}{}{}</Beats><Notes>{}{}{}{}</Notes>\
<Rhythms><Rhythm id=\"0\"><NoteValue>Half</NoteValue></Rhythm></Rhythms></GPIF>",
        beat(0, "0", "MF"),
        beat(1, "1", "PP"),
        beat(2, "2", "FF"),
        beat(3, "3", "MF"),
        note(0, 0, 1, 41),
        note(1, 0, 2, 42),
        note(2, 2, 3, 53),
        note(3, 0, 4, 44),
    )
}

const STYLESHEET: &str = "Content/BinaryStylesheet";

fn open(payload: &str) -> Document {
    let entries = vec![
        ("VERSION".to_string(), b"7.0".to_vec()),
        (STYLESHEET.to_string(), vec![0, 0, 0, 0]),
        ("Content/Other".to_string(), b"kept".to_vec()),
    ];
    let bytes = container::write_payload_with_entries(payload, &entries).unwrap();
    Gp::read(&bytes).unwrap()
}

fn bar(doc: &mut Document, at: usize) -> &mut crate::model::Bar {
    &mut doc.bars[at]
}

fn beat(doc: &mut Document, at: usize, voice: usize, beat: usize) -> &mut Beat {
    &mut bar(doc, at).voices[voice].beats[beat]
}

fn set_fret(note: &mut Note, fret: i32) {
    let by = fret - note.fret.unwrap();
    note.fret = Some(fret);
    note.midi = note.midi.map(|midi| midi + by);
}

/// The rows of one table of the saved score, by id.
fn rows(payload: &str, table: &str) -> BTreeMap<i64, String> {
    let root = tree::parse(payload).unwrap();
    let gpif = root.child("GPIF").unwrap();
    let Some(table) = gpif.child(table) else {
        return BTreeMap::new();
    };
    table
        .nodes()
        .enumerate()
        .map(|(at, node)| (node.id().map_or(at as i64, i64::from), node.xml()))
        .collect()
}

/// The score and the entries of a saved file.
fn unpack(bytes: &[u8]) -> (String, Vec<(String, Vec<u8>)>) {
    container::read_source_with_limits(bytes, container::DEFAULT_CONTAINER_LIMITS).unwrap()
}

const TABLES: [&str; 7] = [
    "Tracks",
    "MasterBars",
    "Bars",
    "Voices",
    "Beats",
    "Notes",
    "Rhythms",
];

/// Which rows differ from the source after saving `current`, as `Table:id`.
fn changed(source: &Document, baseline: &Document, current: &Document) -> Vec<String> {
    let bytes = Gp::write_edits(source, baseline, current).unwrap();
    let (saved, entries) = unpack(&bytes);
    let (old, old_entries) = unpack(source.source_bytes().unwrap());
    assert_eq!(entries.len(), old_entries.len());
    for (new, old) in entries.iter().zip(&old_entries) {
        if new.0 != "Content/score.gpif" {
            assert_eq!(new, old);
        }
    }
    let mut out = Vec::new();
    for table in TABLES {
        let (old, new) = (rows(&old, table), rows(&saved, table));
        let mut ids: Vec<_> = old.keys().chain(new.keys()).collect();
        ids.sort();
        ids.dedup();
        out.extend(
            ids.into_iter()
                .filter(|id| old.get(id) != new.get(id))
                .map(|id| format!("{table}:{id}")),
        );
    }
    out
}

fn saved(source: &Document, baseline: &Document, current: &Document) -> String {
    unpack(&Gp::write_edits(source, baseline, current).unwrap()).0
}

/// A baseline as a caller with one voice per bar makes it: the notes of the
/// second voice lie on the first voice's beat that sounds with them. It also
/// drops the dynamic of the beat, which it does not hold.
fn merged(source: &Document) -> Document {
    let mut doc = source.clone();
    let second = bar(&mut doc, 0).voices.remove(1);
    let target = beat(&mut doc, 0, 0, 0);
    target.notes.extend(second.beats[0].notes.clone());
    doc
}

#[test]
fn no_edit_keeps_every_container_entry() {
    let source = open(&payload());
    for baseline in [source.clone(), merged(&source)] {
        let bytes = Gp::write_edits(&source, &baseline, &baseline.clone()).unwrap();
        assert_eq!(bytes, source.source_bytes().unwrap());
    }
}

#[test]
fn a_fret_change_touches_only_its_note() {
    let source = open(&payload());
    for baseline in [source.clone(), merged(&source)] {
        let mut current = baseline.clone();
        set_fret(&mut beat(&mut current, 0, 0, 0).notes[0], 5);
        assert_eq!(changed(&source, &baseline, &current), ["Notes:0"]);
        let after = saved(&source, &baseline, &current);
        assert!(rows(&after, "Notes")[&0].contains("<UnknownNote n=\"0\"/>"));
        assert!(rows(&after, "Notes")[&0].contains("<Fret>5</Fret>"));
    }
}

#[test]
fn a_note_of_the_second_voice_is_written_into_its_voice_only() {
    let source = open(&payload());
    let baseline = merged(&source);
    let mut current = baseline.clone();
    set_fret(&mut beat(&mut current, 0, 0, 0).notes[1], 7);
    assert_eq!(changed(&source, &baseline, &current), ["Notes:2"]);

    let mut current = baseline.clone();
    beat(&mut current, 0, 0, 0).notes.pop();
    let after = saved(&source, &baseline, &current);
    assert_eq!(
        rows(&after, "Voices")[&1],
        "<Voice id=\"1\"><Beats>2</Beats></Voice>"
    );
    assert!(!rows(&after, "Beats")[&2].contains("<Notes>"));
    assert_eq!(rows(&after, "Beats")[&0], rows(&payload(), "Beats")[&0]);
}

#[test]
fn a_dynamic_or_rhythm_change_touches_only_its_beat() {
    let source = open(&payload());
    let baseline = merged(&source);
    let mut current = baseline.clone();
    beat(&mut current, 0, 0, 1).dynamic = Some("F".into());
    assert_eq!(changed(&source, &baseline, &current), ["Beats:1"]);

    let mut current = baseline.clone();
    beat(&mut current, 1, 0, 0).rhythm = Rhythm::new(NoteValue::Whole);
    assert_eq!(
        changed(&source, &baseline, &current),
        ["Beats:3", "Rhythms:1"]
    );
}

#[test]
fn removed_notes_and_beats_are_gone_and_new_ones_go_to_the_first_voice() {
    let source = open(&payload());
    let baseline = merged(&source);
    let mut current = baseline.clone();
    bar(&mut current, 0).voices[0].beats.remove(1);
    let after = saved(&source, &baseline, &current);
    assert_eq!(
        rows(&after, "Beats").keys().copied().collect::<Vec<_>>(),
        [0, 2, 3]
    );
    assert!(!rows(&after, "Notes").contains_key(&1));

    let mut current = baseline.clone();
    let mut new = beat(&mut current, 0, 0, 1).clone();
    new.origin = None;
    new.id = 90;
    for note in &mut new.notes {
        note.origin = None;
        note.id = 90;
    }
    bar(&mut current, 0).voices[0].beats.push(new);
    let after = saved(&source, &baseline, &current);
    let voices = rows(&after, "Voices");
    assert!(
        voices[&0].contains("<Beats>0 1 4</Beats>"),
        "{}",
        voices[&0]
    );
    assert_eq!(voices[&1], rows(&payload(), "Voices")[&1]);
}

#[test]
fn a_copy_is_the_whole_source_element_under_new_ids() {
    let source = open(&payload());
    let baseline = merged(&source);
    let mut current = baseline.clone();
    let copy = beat(&mut current, 0, 0, 1).clone();
    bar(&mut current, 1).voices[0].beats.push(copy);
    let after = saved(&source, &baseline, &current);
    let beats = rows(&after, "Beats");
    assert!(beats[&4].contains("<UnknownBeat n=\"1\"/>"));
    assert!(rows(&after, "Notes")[&4].contains("<UnknownNote n=\"1\"/>"));
    assert_eq!(beats[&1], rows(&payload(), "Beats")[&1]);
    assert!(rows(&after, "Voices")[&2].contains("<Beats>3 4</Beats>"));
}

#[test]
fn a_beat_of_another_file_brings_its_content_once_the_source_is_added() {
    let source = open(&payload());
    let donor = open(&payload().replace("UnknownBeat", "PastedBeat"));
    let baseline = source.clone();
    let mut current = baseline.clone();
    let pasted = donor.bars[0].voices[0].beats[1].clone();
    bar(&mut current, 1).voices[0].beats.push(pasted);
    assert!(!saved(&source, &baseline, &current).contains("PastedBeat"));
    current.add_source(&donor);
    assert!(saved(&source, &baseline, &current).contains("<PastedBeat n=\"1\"/>"));
}

#[test]
fn a_removed_bar_leaves_the_others_as_they_were() {
    let source = open(&payload());
    let baseline = merged(&source);
    let mut current = baseline.clone();
    current.master_bars.remove(1);
    current.bars.remove(1);
    current.tempo_map.clear();
    let mut baseline_without_tempo = baseline.clone();
    baseline_without_tempo.tempo_map.clear();
    let after = saved(&source, &baseline_without_tempo, &current);
    assert_eq!(rows(&after, "Beats")[&2], rows(&payload(), "Beats")[&2]);
    assert_eq!(rows(&after, "Voices")[&1], rows(&payload(), "Voices")[&1]);
    assert!(!rows(&after, "Beats").contains_key(&3));
}

#[test]
fn bar_marks_clef_stylesheet_and_automations_survive_edits() {
    let source = open(&payload());
    let baseline = merged(&source);
    for at in [0, 1] {
        let mut current = baseline.clone();
        set_fret(&mut beat(&mut current, at, 0, 0).notes[0], 9);
        let after = saved(&source, &baseline, &current);
        let before = payload();
        for keep in [
            "<DoubleBar/>",
            "<Clef>F4</Clef>",
            "<Value>90 2</Value>",
            "<UnknownMaster/>",
            "<UnknownBar/>",
            "<UnknownVoice/>",
            "<UnknownTrack/>",
        ] {
            assert!(before.contains(keep) && after.contains(keep), "{keep}");
        }
        // The stylesheet entry is checked by `changed`.
        changed(&source, &baseline, &current);
    }
}

/// Two baseline beats of one origin that differ, as when a beat is split.
fn split(source: &Document) -> Document {
    let mut doc = source.clone();
    let mut half = beat(&mut doc, 1, 0, 0).clone();
    half.id = 91;
    half.rhythm = Rhythm::new(NoteValue::Quarter);
    beat(&mut doc, 1, 0, 0).rhythm = Rhythm::new(NoteValue::Quarter);
    half.notes[0]
        .techniques
        .push(crate::model::Technique::TieDestination);
    bar(&mut doc, 1).voices[0].beats.push(half);
    doc
}

#[test]
fn a_beat_the_baseline_cut_in_two_is_not_saved_as_two_long_ones() {
    let source = open(&payload());
    let baseline = split(&source);
    let mut current = baseline.clone();
    beat(&mut current, 1, 0, 1).dynamic = Some("F".into());
    let error = Gp::write_edits(&source, &baseline, &current).unwrap_err();
    assert!(error.to_string().contains("bar 2"), "{error}");

    // One half deleted: the one left says what it said, so it is known.
    bar(&mut current, 1).voices[0].beats.pop();
    let after = saved(&source, &baseline, &current);
    assert_eq!(rows(&after, "Beats")[&3], rows(&payload(), "Beats")[&3]);
}

#[test]
fn a_moved_beat_that_says_none_of_the_differing_renderings_is_refused() {
    let source = open(&payload());
    let baseline = split(&source);
    let mut current = baseline.clone();
    let mut moved = beat(&mut current, 1, 0, 0).clone();
    moved.dynamic = Some("PPP".into());
    bar(&mut current, 0).voices[0].beats.push(moved);
    let error = Gp::write_edits(&source, &baseline, &current).unwrap_err();
    let error = error.to_string();
    assert!(
        error.contains("bar 1") && error.contains("track 1"),
        "{error}"
    );
}

#[test]
fn a_document_without_its_file_is_refused() {
    let source = open(&payload());
    let mut lost = source.clone();
    lost.source = None;
    assert!(Gp::write_edits(&lost, &source, &source).is_err());
}

#[test]
fn a_beat_shared_with_another_bar_stays_in_the_voice_the_caller_merged() {
    // Guitar Pro writes beats that say the same once and refers to them twice.
    let shared = payload().replace("<Beats>3</Beats>", "<Beats>2</Beats>");
    let source = open(&shared);
    let baseline = merged(&source);
    let mut current = baseline.clone();
    set_fret(&mut beat(&mut current, 0, 0, 1).notes[0], 9);
    assert_eq!(changed(&source, &baseline, &current), ["Notes:1"]);
}

#[test]
fn a_repeated_beat_keeps_every_use_in_its_place() {
    let riff = payload().replace("<Beats>0 1</Beats>", "<Beats>0 1 0 1</Beats>");
    let source = open(&riff);
    let baseline = merged(&source);
    let mut current = baseline.clone();
    beat(&mut current, 0, 0, 3).dynamic = Some("F".into());
    let after = saved(&source, &baseline, &current);
    let voices = rows(&after, "Voices");
    assert!(
        voices[&0].contains("<Beats>0 1 0 4</Beats>"),
        "{}",
        voices[&0]
    );
    assert_eq!(voices[&1], rows(&riff, "Voices")[&1]);
    for id in [0, 1, 2] {
        assert_eq!(rows(&after, "Beats")[&id], rows(&riff, "Beats")[&id]);
    }
}

#[test]
fn a_beat_that_two_voices_share_stays_in_both() {
    // The second voice says the same as a beat of the first; the caller does not show it.
    let shared = payload().replace("<Beats>2</Beats>", "<Beats>1</Beats>");
    let source = open(&shared);
    let mut baseline = source.clone();
    bar(&mut baseline, 0).voices.truncate(1);
    let mut current = baseline.clone();
    set_fret(&mut beat(&mut current, 0, 0, 0).notes[0], 9);
    assert_eq!(changed(&source, &baseline, &current), ["Notes:0"]);

    let mut current = baseline.clone();
    bar(&mut current, 0).voices[0].beats.pop();
    let after = saved(&source, &baseline, &current);
    assert_eq!(rows(&after, "Voices")[&1], rows(&shared, "Voices")[&1]);
    assert!(rows(&after, "Voices")[&0].contains("<Beats>0</Beats>"));
}

#[test]
fn a_note_that_two_voices_share_stays_in_both() {
    let shared = payload().replace("<Notes>2</Notes>", "<Notes>0</Notes>");
    let source = open(&shared);
    for baseline in [merged(&source), {
        let mut first_only = source.clone();
        bar(&mut first_only, 0).voices.truncate(1);
        first_only
    }] {
        let mut current = baseline.clone();
        beat(&mut current, 0, 0, 1).dynamic = Some("F".into());
        assert_eq!(changed(&source, &baseline, &current), ["Beats:1"]);
    }
}

#[test]
fn a_bar_played_twice_is_compared_with_its_own_rendering() {
    let twice = payload().replace("<Bars>1</Bars>", "<Bars>0</Bars>");
    let source = open(&twice);
    // The caller renders the two uses of the bar apart, and not alike.
    let mut baseline = merged(&source);
    let mut second = baseline.bars[0].clone();
    second.id = 1;
    second.voices[0].beats.truncate(1);
    baseline.bars[1] = second;
    baseline.master_bars[1].bar_ids = vec![1];
    let mut current = baseline.clone();
    set_fret(&mut beat(&mut current, 1, 0, 0).notes[0], 9);
    let after = saved(&source, &baseline, &current);
    let voices = rows(&after, "Voices");
    let beats = rows(&after, "Beats");
    let bars = rows(&after, "Bars");
    // The first use stays; the second is a copy with the one fret changed,
    // still holding the beat and the voice its rendering did not show.
    assert_eq!(bars[&0], rows(&twice, "Bars")[&0]);
    assert_eq!(voices[&0], rows(&twice, "Voices")[&0]);
    assert_eq!(beats[&0], rows(&twice, "Beats")[&0]);
    let second = Gp::read(&Gp::write_edits(&source, &baseline, &current).unwrap()).unwrap();
    let id = second.master_bars[1].bar_ids[0];
    let bar = second
        .bars
        .iter()
        .find(|b| i64::from(b.id) == i64::from(id))
        .unwrap();
    let count: Vec<_> = bar.voices.iter().map(|v| v.beats.len()).collect();
    assert_eq!(count, [2, 1]);
    assert_eq!(bar.voices[0].beats[0].notes.len(), 1);
    assert_eq!(bar.voices[0].beats[0].notes[0].fret, Some(9));
}

/// Bar 1 plays beat 0 too; the caller merged the second voice into it in bar 0 only.
fn played_in_both_bars() -> (Document, Document) {
    let source = open(&payload().replace("<Beats>3</Beats>", "<Beats>0</Beats>"));
    let baseline = merged(&source);
    (source, baseline)
}

/// The beats of each voice of the bar played at `at`, as saved.
fn read_back(
    source: &Document,
    baseline: &Document,
    current: &Document,
    at: usize,
) -> Vec<Vec<Beat>> {
    let bytes = Gp::write_edits(source, baseline, current).unwrap();
    let saved = Gp::read(&bytes).unwrap();
    let id = i64::from(saved.master_bars[at].bar_ids[0]);
    let bar = saved.bars.iter().find(|b| i64::from(b.id) == id).unwrap();
    bar.voices.iter().map(|v| v.beats.clone()).collect()
}

fn frets(voice: &[Beat]) -> Vec<Vec<i32>> {
    voice
        .iter()
        .map(|b| b.notes.iter().filter_map(|n| n.fret).collect())
        .collect()
}

#[test]
fn a_beat_whose_renderings_differ_can_be_copied_and_deleted() {
    let (source, baseline) = played_in_both_bars();
    let mut copied = baseline.clone();
    let copy = beat(&mut copied, 1, 0, 0).clone();
    bar(&mut copied, 1).voices[0].beats.push(copy);
    assert_eq!(
        frets(&read_back(&source, &baseline, &copied, 1)[0]),
        [[1], [1]]
    );

    let mut deleted = baseline.clone();
    bar(&mut deleted, 1).voices[0].beats.clear();
    assert!(read_back(&source, &baseline, &deleted, 1)[0].is_empty());

    let mut longer = baseline.clone();
    let mut new = longer.bars[1].clone();
    new.id = 2;
    longer.bars.push(new);
    let mut master = longer.master_bars[1].clone();
    master.index = 2;
    master.bar_ids = vec![2];
    longer.master_bars.push(master);
    assert_eq!(frets(&read_back(&source, &baseline, &longer, 2)[0]), [[1]]);

    for current in [copied, deleted, longer] {
        let after = saved(&source, &baseline, &current);
        assert_eq!(rows(&after, "Bars")[&0], rows(&payload(), "Bars")[&0]);
        for id in [0, 1] {
            assert_eq!(rows(&after, "Voices")[&id], rows(&payload(), "Voices")[&id]);
        }
    }
}

/// A rest the caller fills a short bar with: it is no element of the file.
fn filler(like: &Beat, id: u32) -> Beat {
    Beat {
        id,
        rhythm: Rhythm::new(NoteValue::Quarter),
        notes: Vec::new(),
        dynamic: None,
        origin: None,
        ..like.clone()
    }
}

#[test]
fn a_note_typed_into_a_filler_stays_where_it_was_typed() {
    let source = open(&payload());
    let mut baseline = merged(&source);
    let like = beat(&mut baseline, 1, 0, 0).clone();
    bar(&mut baseline, 1).voices[0]
        .beats
        .extend([filler(&like, 80), filler(&like, 81)]);
    let mut current = baseline.clone();
    let mut note = like.notes[0].clone();
    note.origin = None;
    note.id = 90;
    beat(&mut current, 1, 0, 2).notes.push(note);
    let voice = &read_back(&source, &baseline, &current, 1)[0];
    assert_eq!(frets(voice), [vec![4], vec![], vec![4]]);
    assert_eq!(voice[2].rhythm, Rhythm::new(NoteValue::Quarter));
}

#[test]
fn a_new_beat_that_would_sound_elsewhere_is_refused() {
    let source = open(&payload());
    let mut baseline = merged(&source);
    // The caller cut the first voice where the second one sounds.
    beat(&mut baseline, 0, 0, 0).rhythm = Rhythm::new(NoteValue::Quarter);
    let mut current = baseline.clone();
    let mut new = beat(&mut current, 0, 0, 1).clone();
    new.origin = None;
    new.id = 90;
    new.notes.clear();
    bar(&mut current, 0).voices[0].beats.insert(1, new);
    let error = Gp::write_edits(&source, &baseline, &current).unwrap_err();
    let crate::Error::Format { source: inner, .. } = &error else {
        panic!("{error}");
    };
    assert_eq!(
        inner.downcast_ref::<EditsError>(),
        Some(&EditsError::Misplaced { bar: 1, track: 1 })
    );
}

#[test]
fn lyrics_land_on_their_beat_when_others_of_the_bar_are_not_shown() {
    let source = open(&payload());
    let mut baseline = merged(&source);
    bar(&mut baseline, 0).voices[0].beats.remove(0);
    let id = baseline.tracks[0].id;
    let mut explicit = baseline.clone();
    explicit
        .lyrics
        .entry(id)
        .or_default()
        .beats
        .push(((0, 0, 0), vec!["la".into()]));
    let lines = baseline
        .with_lyric_lines(
            0,
            vec![crate::model::LyricLine {
                start_bar: 0,
                text: "la".into(),
            }],
        )
        .unwrap();
    for current in [explicit, lines] {
        let after = saved(&source, &baseline, &current);
        let beats = rows(&after, "Beats");
        assert!(beats[&1].contains("<Lyrics>"), "{}", beats[&1]);
        assert!(!beats[&0].contains("<Lyrics>"), "{}", beats[&0]);
    }
}

#[test]
fn an_added_track_does_not_take_the_id_of_a_kept_one() {
    let source = open(&payload());
    let mut baseline = source.clone();
    baseline.tracks[0].id = 7;
    let mut current = baseline.clone();
    let mut track = current.tracks[0].clone();
    track.id = 0;
    track.origin = None;
    current.tracks.push(track);
    for (at, master) in current.master_bars.iter_mut().enumerate() {
        let mut new = current.bars[at].clone();
        new.id = 10 + at as u32;
        new.origin = None;
        master.bar_ids.push(10 + at as i32);
        current.bars.push(new);
    }
    let after = saved(&source, &baseline, &current);
    let tracks = rows(&after, "Tracks");
    assert_eq!(tracks.len(), 2, "{:?}", tracks.keys());
    assert!(tracks.contains_key(&0));
    assert!(after.contains("<Tracks>0 1</Tracks>"));
}

/// `doc` without master bar 0, as a caller that knows only tempo deletes it.
fn without_first_bar(doc: &Document) -> Document {
    let mut list = doc.automations();
    list.retain(|a| a.bar != 0);
    for a in &mut list {
        a.bar -= 1;
    }
    let mut out = doc.clone();
    out.master_bars.remove(0);
    out.bars.remove(0);
    out.bars[0].id = 0;
    out.master_bars[0].index = 0;
    out.master_bars[0].bar_ids = vec![0];
    out.tempo_map.clear();
    out.with_automations(list).unwrap()
}

#[test]
fn automations_the_caller_does_not_hold_move_with_their_bar() {
    let marked = "<Value>90 2</Value><Text><![CDATA[slow]]></Text></Automation>\
                  <Automation><Type>SyncPoint</Type><Linear>false</Linear><Bar>1</Bar>\
                  <Position>0</Position><Visible>false</Visible><Value>7</Value></Automation>";
    let payload = payload().replacen("<Value>90 2</Value></Automation>", marked, 1);
    let source = open(&payload);
    assert_eq!(source.automations().len(), 2);
    let mut plain = source.automations();
    plain.retain_mut(|a| {
        a.label = None;
        matches!(a.value, crate::model::AutomationValue::Tempo { .. })
    });
    let baseline = source.with_automations(plain).unwrap();
    let current = without_first_bar(&baseline);

    let bytes = Gp::write_edits(&source, &baseline, &current).unwrap();
    let read = <Gp as ReadFormat>::read(&bytes).unwrap();

    let expected: Vec<_> = source
        .automations()
        .into_iter()
        .map(|mut a| {
            a.bar = 0;
            a
        })
        .collect();
    assert_eq!(read.automations(), expected);
}

#[test]
fn a_changed_tempo_keeps_what_the_caller_does_not_hold() {
    let named = "<Value>90 2</Value><Text><![CDATA[slow]]></Text></Automation>";
    let payload = payload().replacen("<Value>90 2</Value></Automation>", named, 1);
    let source = open(&payload);
    let mut plain = source.automations();
    plain[0].label = None;
    let baseline = source.with_automations(plain).unwrap();
    let mut current = baseline.clone();
    current.tempo_map[0].bpm = 100.0;

    let bytes = Gp::write_edits(&source, &baseline, &current).unwrap();
    let read = <Gp as ReadFormat>::read(&bytes).unwrap();

    assert_eq!(read.automations().len(), 1);
    assert_eq!(read.tempo_map[0].bpm, 100.0);
    assert_eq!(read.automations()[0].label.as_deref(), Some("slow"));
}
