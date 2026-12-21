use super::*;

fn item(xml: &str) -> ChordDiagram {
    let root = super::super::dom::parse_xml(&format!("<GPIF>{xml}</GPIF>")).unwrap();
    diagram(root.child("Item").expect("an item"))
}

#[test]
fn a_ring_finger_is_spelled_rank_as_guitar_pro_writes_it() {
    let mut diagram = ChordDiagram::new(
        "E",
        vec![Some(0), Some(2), Some(2), Some(1), Some(0), Some(0)],
    );
    diagram.fingers[1] = Some(Finger::Middle);
    diagram.fingers[2] = Some(Finger::Ring);
    diagram.fingers[3] = Some(Finger::Index);
    let xml = item_xml(0, &diagram);
    assert!(
        xml.contains("<Position finger=\"Rank\" fret=\"2\" string=\"2\"/>"),
        "{xml}"
    );
    assert_eq!(item(&xml), diagram);
}

#[test]
fn every_finger_round_trips() {
    for finger in [
        Finger::Thumb,
        Finger::Index,
        Finger::Middle,
        Finger::Ring,
        Finger::Pinky,
    ] {
        let mut diagram = ChordDiagram::new("x", vec![Some(3)]);
        diagram.fingers[0] = Some(finger);
        assert_eq!(item(&item_xml(0, &diagram)), diagram);
    }
}

#[test]
fn frets_are_written_relative_to_the_base_fret() {
    let mut diagram = ChordDiagram::new("A5", vec![Some(5), Some(7), Some(7), None, None, None]);
    diagram.base_fret = 4;
    let xml = item_xml(3, &diagram);
    assert!(
        xml.starts_with(
            "<Item id=\"3\" name=\"A5\"><Diagram stringCount=\"6\" fretCount=\"5\" baseFret=\"4\""
        ),
        "{xml}"
    );
    assert!(
        xml.contains("<Fret string=\"0\" fret=\"1\"/><Fret string=\"1\" fret=\"3\"/>"),
        "{xml}"
    );
    assert_eq!(item(&xml), diagram);
}

#[test]
fn a_name_only_chord_is_an_item_without_a_grid() {
    let mut named = ChordDiagram::new("N.C.", Vec::new());
    named.show_diagram = false;
    named.show_fingering = false;
    assert_eq!(item_xml(0, &named), "<Item id=\"0\" name=\"N.C.\"/>");
    assert_eq!(item("<Item id=\"0\" name=\"N.C.\"/>"), named);
}

#[test]
fn a_string_count_past_the_limit_is_cut() {
    let read = item(
        "<Item id=\"0\" name=\"x\"><Diagram stringCount=\"4000000000\" baseFret=\"0\"/></Item>",
    );
    assert_eq!(read.frets.len(), MAX_STRINGS);
}

#[test]
fn attribute_references_are_resolved_once() {
    assert_eq!(
        unescape("A&amp;lt;B &#233;&#x41; &bogus; & end"),
        "A&lt;B éA &bogus; & end"
    );
    let name = "E5 \"<&amp;>\" 'x'";
    assert_eq!(unescape(&escape(name)), name);
}

#[test]
fn no_diagrams_write_the_empty_items_of_the_templates() {
    assert_eq!(items_xml(&[]), "<Items/>");
    let diagram = ChordDiagram::new("E5", vec![Some(0)]);
    let xml = items_xml(&[&diagram, &diagram]);
    assert!(
        xml.starts_with("<Items><Item id=\"0\" name=\"E5\">"),
        "{xml}"
    );
    assert!(xml.contains("<Item id=\"1\" name=\"E5\">"), "{xml}");
    assert!(xml.ends_with("</Item></Items>"), "{xml}");
}
