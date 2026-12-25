use super::*;

fn one_part(name: &str) -> String {
    format!(
        "<score-partwise><part-list><score-part id=\"P1\"><part-name>{name}</part-name></score-part></part-list>\
         <part id=\"P1\"><measure number=\"1\"><attributes><divisions>480</divisions></attributes>\
         <note><rest/><duration>1920</duration></note></measure></part></score-partwise>"
    )
}

#[test]
fn a_part_name_with_an_entity_reference_becomes_one_track_name() {
    let doc = read(one_part("Guitar &amp; Bass &#8211; live").as_bytes()).unwrap();
    assert_eq!(doc.tracks.len(), 1);
    assert_eq!(doc.tracks[0].name, "Guitar & Bass \u{2013} live");
}

#[test]
fn a_plain_part_name_is_read_as_written() {
    let doc = read(one_part("Lead").as_bytes()).unwrap();
    assert_eq!(doc.tracks[0].name, "Lead");
}

#[test]
fn imports_and_reexports_lyrics_at_the_original_note() {
    let xml = one_part("Lead").replace(
        "<note><rest/><duration>1920</duration></note>",
        "<note><pitch><step>C</step><octave>4</octave></pitch><duration>480</duration></note>\
         <note><pitch><step>D</step><octave>4</octave></pitch><duration>480</duration>\
         <lyric number=\"2\"><text>sea &amp; sky</text></lyric></note>",
    );
    let doc = read(xml.as_bytes()).unwrap();
    let exported = write(&doc);
    assert_eq!(exported.matches("<lyric ").count(), 1);
    assert!(exported.contains("<lyric number=\"2\"><text>sea &amp; sky</text></lyric>"));
}

#[test]
fn hostile_alter_and_octave_values_do_not_overflow() {
    for (alter, octave) in [
        ("2147483647", "4"),
        ("2147483647", "2147483647"),
        ("-2147483648", "-2147483648"),
    ] {
        let xml = one_part("Lead").replace(
            "<note><rest/><duration>1920</duration></note>",
            &format!("<note><pitch><step>B</step><alter>{alter}</alter><octave>{octave}</octave></pitch><duration>480</duration></note>"),
        );
        let _ = read(xml.as_bytes());
    }
}

#[test]
fn grace_notes_are_marked_without_consuming_measure_duration() {
    let mut doc = crate::fixtures::power_chords();
    doc.bars[0].voices[0].beats[1].notes[0]
        .techniques
        .push(crate::model::Technique::Grace { on_beat: false });

    let xml = write(&doc);
    let grace_note = xml
        .split_once("<note><grace")
        .expect("grace note is marked")
        .1
        .split_once("</note>")
        .expect("grace note is closed")
        .0;
    let pitch = grace_note.find("<pitch>").expect("grace pitch follows");
    assert!(grace_note[..pitch].ends_with("/>"));
    assert!(xml.contains("<grace steal-time-previous=\""));
    assert!(!grace_note.contains("<duration>"));
}

#[test]
fn on_beat_grace_steals_time_from_the_following_note() {
    let mut doc = crate::fixtures::power_chords();
    doc.bars[0].voices[0].beats[1].notes[0]
        .techniques
        .push(crate::model::Technique::Grace { on_beat: true });

    assert!(write(&doc).contains("<grace steal-time-following=\""));
}

#[test]
fn grace_time_steal_uses_adjacent_measure_at_barline() {
    let mut doc = crate::fixtures::power_chords();
    let first_master = doc.master_bars[0].clone();
    let first_bar_id = first_master.bar_ids[0] as u32;
    let first_bar = doc
        .bars
        .iter_mut()
        .find(|bar| bar.id == first_bar_id)
        .unwrap();
    for beat in &mut first_bar.voices[0].beats {
        beat.rhythm = crate::model::Rhythm::new(crate::model::NoteValue::Quarter);
    }
    first_bar.voices[0].beats[3].notes[0]
        .techniques
        .push(crate::model::Technique::Grace { on_beat: true });
    let mut second_bar = first_bar.clone();
    second_bar.id = 1000;
    second_bar.voices[0].id = 1000;
    second_bar.voices[0].beats[0].notes[0]
        .techniques
        .push(crate::model::Technique::Grace { on_beat: false });
    doc.bars.push(second_bar);
    doc.master_bars.truncate(1);
    doc.master_bars.push(crate::model::MasterBar {
        index: 1,
        bar_ids: vec![1000],
        ..first_master
    });

    let xml = write(&doc);
    assert!(xml.contains("<grace steal-time-following=\"12.50\"/>"));
    assert!(xml.contains("<grace steal-time-previous=\"12.50\"/>"));
}

#[test]
fn grace_time_steal_skips_missing_bars_when_searching_across_barline() {
    let mut doc = crate::fixtures::power_chords();
    let first_master = doc.master_bars[0].clone();
    let first_bar_id = first_master.bar_ids[0] as u32;
    let first_bar = doc
        .bars
        .iter_mut()
        .find(|bar| bar.id == first_bar_id)
        .unwrap();
    first_bar.voices[0].beats.last_mut().unwrap().notes[0]
        .techniques
        .push(crate::model::Technique::Grace { on_beat: true });
    let mut following_bar = first_bar.clone();
    following_bar.id = 1000;
    following_bar.voices[0].id = 1000;
    doc.bars.push(following_bar);
    doc.master_bars.truncate(1);
    doc.master_bars.push(crate::model::MasterBar {
        index: 1,
        bar_ids: vec![-1],
        ..first_master.clone()
    });
    doc.master_bars.push(crate::model::MasterBar {
        index: 2,
        bar_ids: vec![1000],
        ..first_master
    });

    assert!(write(&doc).contains("<grace steal-time-following=\"12.50\"/>"));
}

#[test]
fn grace_time_steal_skips_rests_and_pitchless_beats() {
    let mut doc = crate::fixtures::power_chords();
    let beats = &mut doc.bars[0].voices[0].beats;
    beats[1].notes[0]
        .techniques
        .push(crate::model::Technique::Grace { on_beat: true });
    beats[2].rhythm = crate::model::Rhythm::new(crate::model::NoteValue::SixtyFourth);
    for note in &mut beats[2].notes {
        note.midi = None;
    }
    beats[3].rhythm = crate::model::Rhythm::new(crate::model::NoteValue::Quarter);

    assert!(write(&doc).contains("<grace steal-time-following=\"12.50\"/>"));
}

#[test]
fn grace_time_steal_is_capped_by_a_tiny_playable_neighbor() {
    let mut doc = crate::fixtures::power_chords();
    let beats = &mut doc.bars[0].voices[0].beats;
    beats[1].notes[0]
        .techniques
        .push(crate::model::Technique::Grace { on_beat: true });
    beats[2].rhythm = crate::model::Rhythm::new(crate::model::NoteValue::SixtyFourth);

    assert!(write(&doc).contains("<grace steal-time-following=\"100.00\"/>"));
}

#[test]
fn read_with_report_surfaces_the_elements_it_drops() {
    let xml = one_part("Lead").replace(
        "<note><rest/><duration>1920</duration></note>",
        "<direction><direction-type><words>Solo</words></direction-type></direction>\
         <harmony><root><root-step>C</root-step></root></harmony>\
         <note><pitch><step>C</step><octave>4</octave></pitch><duration>720</duration><dot/>\
         <tie type=\"start\"/></note>\
         <barline location=\"right\"><repeat direction=\"backward\"/></barline>",
    );
    let (doc, dropped) = read_with_report(xml.as_bytes()).unwrap();
    assert_eq!(doc.tracks.len(), 1);
    let found: Vec<_> = dropped.iter().map(|d| (d.what, d.count)).collect();
    assert_eq!(
        found,
        [
            ("directions", 1),
            ("chord symbols", 1),
            ("barlines", 1),
            ("ties", 1),
            ("dots", 1)
        ]
    );
}

#[test]
fn a_plain_score_reports_nothing_dropped() {
    let (_, dropped) = read_with_report(one_part("Lead").as_bytes()).unwrap();
    assert!(dropped.is_empty());
}

#[test]
fn a_score_keeps_the_written_key_spelling() {
    for count in [-7, -6, 6, 7] {
        let xml = format!(
            r#"<score-partwise><part-list><score-part id="P1"><part-name>G</part-name></score-part></part-list><part id="P1"><measure number="1"><attributes><divisions>1</divisions><key><fifths>{count}</fifths></key></attributes><note><pitch><step>E</step><octave>3</octave></pitch><duration>4</duration><type>whole</type></note></measure></part></score-partwise>"#
        );
        let doc = <MusicXml as ReadFormat>::read(xml.as_bytes()).unwrap();
        assert_eq!(doc.key.map(KeySignature::accidental_count), Some(count));
    }
}
