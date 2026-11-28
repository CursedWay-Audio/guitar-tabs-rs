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
