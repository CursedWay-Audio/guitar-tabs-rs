#[test]
fn a_document_built_in_code_has_no_source() {
    let mut doc = crate::fixtures::power_chords();
    let other = doc.clone();
    doc.add_source(&other);
    assert_eq!(doc.source_bytes(), None);
    assert!(doc.donors.is_empty());
}
