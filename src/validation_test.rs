use super::*;
use crate::fixtures;

#[test]
fn valid_fixture_has_no_structural_issues() {
    assert!(validate(&fixtures::repeated_frets()).is_empty());
}

#[test]
fn validation_reports_dangling_bars_and_bad_ranges() {
    let mut document = fixtures::repeated_frets();
    document.master_bars[0].bar_ids[0] = -1;
    let issues = validate(&document);
    assert!(issues.iter().any(|issue| issue.path.contains("barIds")));

    let mut document = fixtures::repeated_frets();
    document.bars[0].voices[0].beats[0].notes[0].fret = Some(-1);
    let issues = validate(&document);
    assert!(issues.iter().any(|issue| issue.path.ends_with(".fret")));
}

#[cfg(feature = "gp")]
#[test]
fn load_with_diagnostics_keeps_valid_documents_clean() {
    let bytes = crate::save(&fixtures::repeated_frets()).expect("fixture saves");
    let (_, diagnostics) = crate::load_with_diagnostics(&bytes).expect("fixture loads");
    assert!(diagnostics.is_empty());
}

#[test]
fn drum_notes_may_carry_a_tablature_line() {
    // Guitar Pro stores a drum-tab line as each drum note's string; a drum
    // track has no tuning, so that string is not checked against one.
    let mut document = fixtures::drum_patterns();
    assert!(document.tracks[0].tuning.is_empty());
    document.bars[0].voices[0].beats[0].notes[0].string = Some(4);
    assert!(validate(&document).is_empty(), "{:?}", validate(&document));
}

#[cfg(feature = "gp")]
#[test]
fn a_drum_file_read_back_encodes() {
    let payload = crate::format::gp::write_payload(&fixtures::drum_patterns());
    let payload = payload.replacen(
        "<Properties><Property name=\"ConcertPitch\">",
        "<Properties><Property name=\"String\"><String>4</String></Property><Property name=\"ConcertPitch\">",
        1,
    );
    let document = crate::format::gp::parse_payload(&payload).expect("payload parses");
    crate::serialization::encode(&document).expect("a drum file read back encodes");
}

#[test]
fn drum_lines_on_a_six_zero_track_are_not_strings() {
    let mut score = fixtures::drum_patterns();
    score.tracks[0].tuning = vec![0; 6];
    // A drum-tab line past the sixth: no string of a tuning, so nothing to check.
    score.bars[0].voices[0].beats[0].notes[0].string = Some(9);
    assert!(validate(&score).is_empty(), "{:?}", validate(&score));
}
