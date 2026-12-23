use super::*;

const XML: &str =
    "<?xml version=\"1.0\"?>\n<a x='1'>\n  <!-- c --><b><![CDATA[<&>]]></b>\n  <e />\n</a>\n";

#[test]
fn unedited_tree_is_written_byte_for_byte() {
    assert_eq!(parse(XML).unwrap().xml(), XML);
}

#[test]
fn an_edit_leaves_the_rest_as_written() {
    let mut root = parse(XML).unwrap();
    let a = root.child_mut("a").unwrap();
    a.child_mut("e").unwrap().set_refs("Notes", &[1, 2]);
    assert_eq!(
        root.xml(),
        XML.replace("<e />", "<e><Notes>1 2</Notes></e>")
    );
}

#[test]
fn replace_all_keeps_position_and_appends_after_the_last() {
    let mut root = parse("<l><i>1</i><i>2</i><z/></l>").unwrap();
    let list = root.child_mut("l").unwrap();
    let new = ["3", "4", "5"].map(|n| Node::leaf("i", n)).to_vec();
    list.replace_all("i", new);
    assert_eq!(root.xml(), "<l><i>3</i><i>4</i><i>5</i><z/></l>");
}

#[test]
fn the_rows_of_a_score_table_stay_unparsed_and_are_written_as_read() {
    let xml = "<GPIF><Notes><Note id=\"3\"><A>x</A></Note></Notes><Other><B/></Other></GPIF>";
    let root = parse_score(xml).unwrap();
    assert_eq!(root.xml(), xml);
    let gpif = root.child("GPIF").unwrap();
    let note = gpif.child("Notes").unwrap().child("Note").unwrap();
    assert_eq!((note.id(), note.nodes().count()), (Some(3), 0));
    assert_eq!(row(&note.xml()).unwrap().nodes().count(), 1);
    assert_eq!(gpif.child("Other").unwrap().nodes().count(), 1);
}
