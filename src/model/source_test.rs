#[test]
fn a_document_built_in_code_has_no_source() {
    let mut doc = crate::fixtures::power_chords();
    let other = doc.clone();
    doc.add_source(&other);
    assert_eq!(doc.source_bytes(), None);
    assert!(doc.donors.is_empty());
}

#[cfg(feature = "gp")]
#[test]
fn a_document_reads_as_another_until_it_is_edited() {
    let mut doc = crate::fixtures::power_chords();
    let other = doc.clone();
    assert!(doc.reads_as(&other));
    doc.bars[0].voices[0].beats[0].notes[0].string += 1;
    assert!(!doc.reads_as(&other));
}
