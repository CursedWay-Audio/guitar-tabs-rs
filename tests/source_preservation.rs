#![cfg(feature = "gp")]

use guitar_tabs::fixtures;

#[test]
fn an_unedited_gp_container_is_byte_identical_after_load_and_save() {
    let original = fixtures::repeated_frets();
    let bytes = guitar_tabs::save(&original).unwrap();
    let loaded = guitar_tabs::load(&bytes).unwrap();
    assert_eq!(guitar_tabs::save(&loaded).unwrap(), bytes);
}

#[test]
fn an_edited_note_is_written_and_remains_readable() {
    let original = fixtures::repeated_frets();
    let bytes = guitar_tabs::save(&original).unwrap();
    let mut edited = guitar_tabs::load(&bytes).unwrap();
    edited.bars[0].voices[0].beats[0].notes[0].fret = Some(9);
    edited.bars[0].voices[0].beats[0].notes[0].midi = Some(44);
    let saved = guitar_tabs::save(&edited).unwrap();
    let reloaded = guitar_tabs::load(&saved).unwrap();
    assert_eq!(reloaded.bars[0].voices[0].beats[0].notes[0].fret, Some(9));
    assert_eq!(reloaded.bars[0].voices[0].beats[0].notes[0].midi, Some(44));
}
