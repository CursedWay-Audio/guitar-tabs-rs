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
