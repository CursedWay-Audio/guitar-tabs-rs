use super::*;
use crate::model::SourceState;

#[test]
fn references_skip_the_empty_voice_slots() {
    let root = gpif("<GPIF><Bars><Bar id=\"0\"><Voices>-1 4 -1 -1</Voices></Bar></Bars></GPIF>");
    let bars = rows(&root.unwrap(), "Bars");
    assert_eq!(slots(&bars[0], "Voices"), [4]);
}

#[test]
fn a_bar_belongs_to_the_track_of_its_first_staff() {
    let payload = crate::format::gp::write_payload(&crate::fixtures::power_chords());
    let state = SourceState {
        id: 1,
        container: Vec::new(),
        baseline: payload.clone(),
        payload,
        entries: Vec::new(),
        lyrics: Default::default(),
        stylesheet: None,
    };
    let source = Source::new(&state, true).unwrap();
    let bar = u32::try_from(source.imported.master_bars[0].bar_ids[0]).unwrap();
    assert_eq!(source.track_of(bar), source.imported.tracks.first());
    assert_eq!(source.track_of(u32::MAX), None);
}
