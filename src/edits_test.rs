use super::*;
use crate::{fixtures::power_chords, model::LyricLine};

#[test]
fn section_edits_keep_lyrics_with_their_original_beats() {
    let doc = power_chords()
        .with_lyric_lines(
            0,
            vec![LyricLine {
                start_bar: 0,
                text: "one two three four five six seven".into(),
            }],
        )
        .unwrap();
    let section = slice(&doc, 1, 1).unwrap();
    assert_eq!(section.lyrics_by_beat(0)[&(0, 0, 0)], ["five"]);
    let mut joined = slice(&doc, 0, 0).unwrap();
    append(&mut joined, &section).unwrap();
    assert_eq!(joined.lyrics_by_beat(0)[&(1, 0, 1)], ["six"]);
    splice(&mut joined, 0, 0, &section, 0).unwrap();
    assert_eq!(joined.lyrics_by_beat(0)[&(0, 0, 2)], ["seven"]);
    assert!(!joined.lyrics_by_beat(0).contains_key(&(0, 0, 3)));
}

#[test]
fn track_edits_keep_verses_with_the_track_id() {
    let mut doc = power_chords()
        .with_lyric_lines(
            0,
            vec![LyricLine {
                start_bar: 1,
                text: "sky".into(),
            }],
        )
        .unwrap();
    let original_id = doc.tracks[0].id;
    let copy = clone_track(&mut doc, 0).unwrap();
    assert_eq!(doc.lyric_lines(copy), doc.lyric_lines(0));
    reorder_track(&mut doc, 0, copy).unwrap();
    remove_track(&mut doc, copy).unwrap();
    assert!(!doc.lyrics.contains_key(&original_id));
    assert_eq!(doc.lyrics_by_beat(0)[&(1, 0, 0)], ["sky"]);
}

#[test]
fn append_without_new_lyrics_keeps_the_lyric_lines() {
    let doc = power_chords()
        .with_lyric_lines(
            0,
            vec![LyricLine {
                start_bar: 0,
                text: "one two".into(),
            }],
        )
        .unwrap();
    let plain = power_chords();
    let mut joined = doc.clone();
    append(&mut joined, &plain).unwrap();
    assert_eq!(joined.lyric_lines(0), doc.lyric_lines(0));
}
