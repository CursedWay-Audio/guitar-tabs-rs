use super::*;

#[test]
fn an_origin_survives_serialization() {
    let origin = Origin { source: 7, id: 3 };
    let json = serde_json::to_string(&origin).unwrap();
    assert_eq!(serde_json::from_str::<Origin>(&json).unwrap(), origin);
}
