use super::*;
use crate::format::gp::tree::parse;

#[test]
fn an_edit_of_a_shared_element_gets_a_new_id_and_unused_ones_go() {
    let root = parse("<T><E id=\"0\">a</E><E id=\"1\">b</E><E id=\"9\">orphan</E></T>").unwrap();
    let mut table = Table::new("T", root.child("T"), &[0, 0, 1]);
    let mut edited = root.child("T").unwrap().nodes().next().unwrap().clone();
    let original = edited.clone();
    edited.items = vec![Item::Raw("c".into())];
    assert_eq!(table.emit(Some(0), edited), 10);
    assert_eq!(table.emit(Some(0), original), 0);
    let mut out = root.clone();
    table.write_into(&mut out);
    assert_eq!(
        out.xml(),
        "<T><E id=\"0\">a</E><E id=\"9\">orphan</E><E id=\"10\">c</E></T>"
    );
}
