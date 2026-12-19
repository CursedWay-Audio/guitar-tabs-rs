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
