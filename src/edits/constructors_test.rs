use super::*;

#[test]
fn a_new_node_stands_for_nothing_in_a_file() {
    let bar = new_bar(&crate::fixtures::power_chords());
    assert_eq!(bar.origin, None);
    assert_eq!(new_note(1, None, None, None).origin, None);
}
