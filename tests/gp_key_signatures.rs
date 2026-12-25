//! Key signatures per master bar in `.gp` files.
#![cfg(feature = "gp")]

#[path = "gp_keep_source/support.rs"]
#[allow(dead_code)]
mod support;

use guitar_tabs::fixtures::power_chords;
use guitar_tabs::format::{ReadFormat, WriteFormat};
use guitar_tabs::model::{Document, KeySignature};
use support::{container, score, SCORE};

const fn key(tonic: i8, minor: bool) -> Option<KeySignature> {
    Some(KeySignature::new(tonic, minor))
}

fn read(bytes: &[u8]) -> Document {
    guitar_tabs::format::gp::Gp::read(bytes).unwrap()
}

fn save(doc: &Document) -> Vec<u8> {
    guitar_tabs::format::gp::Gp::write(doc).unwrap()
}

fn markers(doc: &Document) -> Vec<Option<KeySignature>> {
    doc.master_bars.iter().map(|m| m.key).collect()
}

/// The accidental count of every master bar of a saved score.
fn counts(bytes: &[u8]) -> Vec<String> {
    score(bytes)
        .split("<MasterBar>")
        .skip(1)
        .map(|bar| {
            let count = bar.split("<AccidentalCount>").nth(1).unwrap_or("none<");
            count.split('<').next().unwrap().to_string()
        })
        .collect()
}

#[test]
fn key_changes_of_a_new_score_round_trip() {
    let mut doc = power_chords();
    doc.key = key(7, false);
    doc.master_bars[1].key = key(2, true);
    doc.master_bars[3].key = key(0, false);
    let back = read(&save(&doc));
    assert_eq!(back.key, key(7, false));
    let mut wanted = vec![None; doc.master_bars.len()];
    wanted[1] = key(2, true);
    wanted[3] = key(0, false);
    assert_eq!(markers(&back), wanted);
    assert_eq!(counts(&save(&doc))[..4], ["1", "-1", "-1", "0"]);
}

/// The fixture score, G major at bar 1 and two flats at bar 2.
fn modulating() -> Vec<u8> {
    let first = SCORE.replacen(
        "<AccidentalCount>0</AccidentalCount>",
        "<AccidentalCount>1</AccidentalCount>",
        1,
    );
    container(&first.replacen(
        "<MasterBar><Time>",
        "<MasterBar><Key><AccidentalCount>-2</AccidentalCount><Mode>Major</Mode></Key><Time>",
        1,
    ))
}

#[test]
fn an_opened_score_reads_its_key_changes_and_saves_unchanged() {
    let doc = read(&modulating());
    assert_eq!(doc.key, key(7, false));
    assert_eq!(markers(&doc), [None, key(10, false)]);
    assert_eq!(save(&doc), modulating());
}

#[test]
fn a_bar_without_a_key_element_keeps_the_key_before_it() {
    let doc = read(&container(SCORE));
    assert_eq!(markers(&doc), [None, None]);
}

#[test]
fn an_edited_key_goes_into_the_source_score() {
    let mut doc = read(&modulating());
    doc.master_bars[1].key = key(2, false);
    let bytes = save(&doc);
    assert_eq!(counts(&bytes), ["1", "2"]);
    assert!(score(&bytes).contains("MasterUnknown"));
    assert_eq!(markers(&read(&bytes)), [None, key(2, false)]);
}

#[test]
fn an_edited_document_key_leaves_later_changes() {
    let mut doc = read(&modulating());
    doc.key = key(9, false);
    assert_eq!(counts(&save(&doc)), ["3", "-2"]);
}

#[test]
fn a_removed_change_takes_the_key_before_it() {
    let mut doc = read(&modulating());
    doc.master_bars[1].key = None;
    assert_eq!(counts(&save(&doc)), ["1", "1"]);
}

#[test]
fn a_change_added_to_a_bar_without_a_key_element_is_written() {
    let mut doc = read(&container(SCORE));
    doc.master_bars[1].key = key(5, false);
    assert_eq!(counts(&save(&doc)), ["0", "-1"]);
}

#[test]
fn a_key_on_bar_one_wins_over_the_document_key() {
    let mut doc = read(&modulating());
    doc.master_bars[0].key = key(2, false);
    assert_eq!(read(&save(&doc)).key, key(2, false));
}

/// Every written count with both modes, one master bar each.
const WRITTEN: [(i8, bool); 8] = [
    (-6, false),
    (6, false),
    (7, false),
    (-7, false),
    (-7, true),
    (7, true),
    (-6, true),
    (0, false),
];

/// The fixture score with `count` at bar 1 and `next` at bar 2.
fn spelled(count: i8, next: i8, minor: bool) -> Vec<u8> {
    let mode = if minor { "Minor" } else { "Major" };
    let first = SCORE.replacen(
        "<AccidentalCount>0</AccidentalCount><Mode>Major</Mode>",
        &format!("<AccidentalCount>{count}</AccidentalCount><Mode>{mode}</Mode>"),
        1,
    );
    container(&first.replacen(
        "<MasterBar><Time>",
        &format!("<MasterBar><Key><AccidentalCount>{next}</AccidentalCount><Mode>{mode}</Mode></Key><Time>"),
        1,
    ))
}

/// Saves `doc` without its source file, so that every key is written from the model.
fn save_anew(doc: &Document) -> Vec<u8> {
    save(&Document::from_json(&doc.to_json().unwrap()).unwrap())
}

#[test]
fn the_written_accidental_count_survives_a_save() {
    for (count, minor) in WRITTEN {
        let doc = read(&spelled(count, 1, minor));
        let wanted = [count.to_string(), "1".to_string()];
        assert_eq!(counts(&save_anew(&doc)), wanted, "{count} {minor}");

        let mut edited = doc.clone();
        edited.bars[0].voices[0].beats.pop();
        assert_eq!(counts(&save(&edited)), wanted, "edited {count} {minor}");
    }
}

#[test]
fn a_change_between_two_spellings_of_one_key_is_kept() {
    for (count, next, minor) in [(-6, 6, false), (7, -5, false), (-7, 5, true)] {
        let doc = read(&spelled(count, next, minor));
        assert!(doc.master_bars[1].key.is_some(), "{count} to {next}");
        assert_eq!(
            counts(&save_anew(&doc)),
            [count.to_string(), next.to_string()]
        );
    }
}
