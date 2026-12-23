use crate::format::{gp::Gp, ReadFormat, WriteFormat};

/// A score of one track with two staves.
const SCORE: &str = concat!(
    "<GPIF><GPVersion>8.1.5</GPVersion><Tracks><Track id=\"0\"><Staves><Staff/><Staff/></Staves>",
    "</Track></Tracks><MasterBars><MasterBar><Time>4/4</Time><Bars>0 1</Bars></MasterBar>",
    "</MasterBars><Bars><Bar id=\"0\"><Voices>0 -1 -1 -1</Voices></Bar>",
    "<Bar id=\"1\"><Voices>1 -1 -1 -1</Voices><Second/></Bar></Bars>",
    "<Voices><Voice id=\"0\"><Beats>0</Beats></Voice><Voice id=\"1\"><Beats>0</Beats></Voice></Voices>",
    "<Beats><Beat id=\"0\"><Rhythm ref=\"0\"/></Beat></Beats>",
    "<Rhythms><Rhythm id=\"0\"><NoteValue>Whole</NoteValue></Rhythm></Rhythms></GPIF>"
);

#[test]
fn the_bar_of_a_staff_the_model_does_not_hold_is_kept() {
    let entries = vec![("VERSION".to_string(), b"7.0".to_vec())];
    let file = crate::format::gp::container::write_payload_with_entries(SCORE, &entries);
    let mut doc = Gp::read(&file.unwrap()).unwrap();
    doc.title = "edited".into();
    let saved = Gp::write(&doc).unwrap();
    let score = Gp::read(&saved).unwrap().source.unwrap().payload.clone();
    assert!(score.contains("<Bars>0 1</Bars>"));
    assert!(score.contains("<Second/>"));
}
