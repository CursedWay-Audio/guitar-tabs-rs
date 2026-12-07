use super::*;

#[test]
fn deep_xml_is_rejected_by_the_depth_limit() {
    let xml = "<GPIF><A><B><C/></B></A></GPIF>";
    let error = parse_xml_with_limits(
        xml,
        XmlLimits {
            max_xml_bytes: 1024,
            max_depth: 2,
            max_nodes: 100,
        },
    )
    .unwrap_err();
    assert!(matches!(
        error,
        crate::Error::LimitExceeded {
            resource: "GPIF XML depth",
            ..
        }
    ));
}

#[test]
fn xml_node_count_is_bounded() {
    let error = parse_xml_with_limits(
        "<GPIF><A/><B/></GPIF>",
        XmlLimits {
            max_xml_bytes: 1024,
            max_depth: 10,
            max_nodes: 2,
        },
    )
    .unwrap_err();
    assert!(matches!(
        error,
        crate::Error::LimitExceeded {
            resource: "GPIF XML nodes",
            ..
        }
    ));
}

#[test]
fn entity_and_character_references_in_text_are_resolved() {
    let gpif =
        parse_xml("<GPIF><Title>Rock &amp; Roll &#233; &lt;3&gt; &#x41;</Title></GPIF>").unwrap();
    assert_eq!(gpif.child_text("Title"), Some("Rock & Roll é <3> A"));
}

#[test]
fn an_unknown_entity_reference_is_an_error() {
    assert!(parse_xml("<GPIF><Title>a &nope; b</Title></GPIF>").is_err());
}

#[test]
fn lyric_whitespace_is_significant_in_text_and_beat_lines() {
    let root =
        parse_xml("<GPIF><Lyrics><Line><Text>  </Text></Line><Line>  </Line></Lyrics></GPIF>")
            .unwrap();
    let lyrics = root.child("Lyrics").unwrap();
    let lines: Vec<_> = lyrics.children_named("Line").collect();
    assert_eq!(lines[0].child("Text").unwrap().text, "  ");
    assert_eq!(lines[1].text, "  ");
}
