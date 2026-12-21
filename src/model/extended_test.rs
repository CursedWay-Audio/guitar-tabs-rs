#[test]
fn older_json_without_extended_properties_still_decodes() {
    let bar: crate::model::Bar =
        serde_json::from_str(r#"{"id":0,"clef":null,"voices":[]}"#).unwrap();
    assert!(bar.extended_properties.is_empty());
}
