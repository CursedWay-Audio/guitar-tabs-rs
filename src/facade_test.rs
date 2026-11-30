use super::*;

#[test]
fn facade_reexports_the_diff_api() {
    let left = crate::fixtures::power_chords();
    let mut right = left.clone();
    right.title = "Changed".into();
    let changes = diff::diff(&left, &right);
    assert_eq!(changes.title, Some((left.title.clone(), "Changed".into())));
    assert!(diff::diff(&left, &left).is_empty());
}
