use super::*;

#[test]
fn references_skip_the_empty_voice_slots() {
    let root = gpif("<GPIF><Bars><Bar id=\"0\"><Voices>-1 4 -1 -1</Voices></Bar></Bars></GPIF>");
    let bars = rows(&root.unwrap(), "Bars");
    assert_eq!(slots(&bars[0], "Voices"), [4]);
}
