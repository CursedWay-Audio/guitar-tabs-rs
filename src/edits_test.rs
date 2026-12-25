use super::*;
use crate::{
    fixtures::power_chords,
    model::{KeySignature, LyricLine},
};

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

fn keyed() -> Document {
    let mut doc = power_chords();
    doc.master_bars[1].key = Some(KeySignature {
        tonic: 7,
        minor: false,
    });
    doc
}

#[test]
fn a_slice_starts_in_the_key_it_was_cut_from() {
    let doc = keyed();
    let cut = slice(&doc, 1, 1).unwrap();
    assert_eq!(cut.key_at(0), doc.key_at(1));
}

#[test]
fn appended_bars_keep_their_keys() {
    let source = keyed();
    let bars = source.master_bars.len();
    let mut joined = source.clone();
    append(&mut joined, &source).unwrap();
    for bar in 0..bars {
        let (was, now) = (source.key_at(bar), joined.key_at(bars + bar));
        assert_eq!(
            was.map_or(0, |k| k.tonic),
            now.map_or(0, |k| k.tonic),
            "bar {bar}"
        );
    }
}

#[test]
fn spliced_bars_bring_their_key_and_leave_the_rest() {
    let mut doc = power_chords();
    splice(&mut doc, 0, 0, &keyed(), 1).unwrap();
    assert_eq!(doc.key_at(0).map(|k| k.tonic), Some(7));
    assert_eq!(doc.key_at(1).map_or(0, |k| k.tonic), 0);
}
