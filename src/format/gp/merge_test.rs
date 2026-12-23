use super::*;
use crate::format::gp::tree::parse;

fn merged(source: &str, base: &str, new: &str) -> String {
    let element = |xml: &str| parse(xml).unwrap().child("n").unwrap().clone();
    let mut source = element(source);
    merge(&mut source, &element(base), &element(new), &[]);
    source.xml()
}

#[test]
fn only_the_changed_value_is_written() {
    let source = "<n><a>1</a><u/><b>x</b></n>";
    assert_eq!(
        merged(source, "<n><a>1</a><b>y</b></n>", "<n><a>2</a><b>y</b></n>"),
        "<n><a>2</a><u/><b>x</b></n>"
    );
}

#[test]
fn a_new_element_goes_before_its_next_neighbour() {
    assert_eq!(
        merged("<n><a/><c/></n>", "<n><a/><c/></n>", "<n><a/><b/><c/></n>"),
        "<n><a/><b/><c/></n>"
    );
}

#[test]
fn unknown_accent_bits_stay() {
    assert_eq!(
        merged(
            "<n><Accent>10</Accent></n>",
            "<n><Accent>8</Accent></n>",
            "<n><Accent>4</Accent></n>"
        ),
        "<n><Accent>6</Accent></n>"
    );
}

#[test]
fn every_removed_repeat_goes() {
    let source = "<n><a>1</a><a>2</a><a>3</a><a>4</a></n>";
    assert_eq!(merged(source, source, "<n><a>1</a></n>"), "<n><a>1</a></n>");
}
