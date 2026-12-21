use super::*;

#[test]
fn markup_is_escaped_and_cdata_end_is_split() {
    assert_eq!(esc("a<b&c>"), "a&lt;b&amp;c&gt;");
    assert_eq!(cdata("]]>"), "<![CDATA[]]]]><![CDATA[>]]>");
}
