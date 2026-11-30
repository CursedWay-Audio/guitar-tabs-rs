use super::*;

#[cfg(all(feature = "assessment", feature = "rhythm"))]
#[test]
fn facade_exposes_compare_documents() {
    let doc = crate::fixtures::power_chords();
    let comparison = compare_documents(&doc, &doc, &CompareOptions::default())
        .expect("a fixture compares with itself");
    assert_eq!(comparison.rhythm_cell_overlap, 1.0);
}
