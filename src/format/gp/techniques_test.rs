#[test]
fn unsupported_gpif_effects_keep_their_kind() {
    let root = crate::format::gp::parse_xml(
        "<GPIF><Note><Accent>4</Accent><Vibrato>Wide</Vibrato><Trill>1</Trill>\
         <Tremolo>1/8</Tremolo><Properties><Property name=\"WhammyBarOriginValue\">\
         <Float>0</Float></Property><Property name=\"PickStroke\"><Direction>Down</Direction>\
         </Property></Properties></Note></GPIF>",
    )
    .expect("synthetic GPIF fragment parses");
    let note = root.child("Note").expect("note");
    let techniques = super::techniques_of(note);
    assert!(techniques.contains(&crate::model::Technique::HeavyAccent));
    assert!(techniques.contains(&crate::model::Technique::TremoloPicking { subdivision: 8 }));
    for effect in [
        crate::model::UnsupportedTechnique::WideVibrato,
        crate::model::UnsupportedTechnique::Trill,
        crate::model::UnsupportedTechnique::WhammyBar,
        crate::model::UnsupportedTechnique::PickStroke,
    ] {
        assert!(
            techniques.contains(&crate::model::Technique::Unsupported(effect)),
            "missing {effect:?}: {techniques:?}"
        );
    }
}

#[test]
fn slight_vibrato_stays_a_supported_technique() {
    let root = crate::format::gp::parse_xml("<GPIF><Note><Vibrato>Slight</Vibrato></Note></GPIF>")
        .expect("synthetic GPIF fragment parses");
    let note = root.child("Note").expect("note");
    assert_eq!(
        super::techniques_of(note),
        [crate::model::Technique::Vibrato]
    );
}

#[test]
fn a_beat_pick_stroke_is_read_from_its_direction() {
    let beat = |body: &str| {
        crate::format::gp::parse_xml(&format!("<GPIF><Beat>{body}</Beat></GPIF>"))
            .expect("synthetic GPIF fragment parses")
    };
    let property = |direction: &str| {
        format!(
            "<Properties><Property name=\"PickStroke\"><Direction>{direction}</Direction></Property></Properties>"
        )
    };
    let read = |root: &crate::format::gp::Element| {
        super::pick_stroke_of(root.child("Beat").expect("beat"))
    };
    use crate::model::PickStroke;
    assert_eq!(read(&beat(&property("Down"))), Some(PickStroke::Down));
    assert_eq!(read(&beat(&property("Up"))), Some(PickStroke::Up));
    assert_eq!(
        read(&beat("<PickStroke>Up</PickStroke>")),
        Some(PickStroke::Up)
    );
    assert_eq!(read(&beat(&property("Sideways"))), None);
    assert_eq!(read(&beat("")), None);
}
