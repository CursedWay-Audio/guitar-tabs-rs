use super::*;

#[test]
fn set_replaces_in_place_and_appends_new_keys() {
    let sheet = Stylesheet::default()
        .with("a", StyleValue::Bool(true))
        .with("b", StyleValue::Integer(1))
        .with("a", StyleValue::Bool(false));
    assert_eq!(sheet.get("a"), Some(&StyleValue::Bool(false)));
    let keys: Vec<_> = sheet.entries.iter().map(|(k, _)| k.as_str()).collect();
    assert_eq!(keys, ["a", "b"]);
    assert_eq!(sheet.without("a").get("a"), None);
}
