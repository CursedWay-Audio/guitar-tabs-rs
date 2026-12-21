use super::*;
use crate::format::gp::{container, Gp};
use crate::model::Document;
use crate::{ReadFormat, WriteFormat};

fn sheet() -> Stylesheet {
    Stylesheet {
        entries: vec![
            ("a/b".into(), StyleValue::Bool(true)),
            ("i".into(), StyleValue::Integer(-2)),
            ("f".into(), StyleValue::Float(1.5)),
            ("s".into(), StyleValue::Text("héllo".into())),
            ("p".into(), StyleValue::Point(1, 2)),
            ("z".into(), StyleValue::Size(3, 4)),
            ("r".into(), StyleValue::Rect(1, 2, 3, 4)),
            ("c".into(), StyleValue::Color([1, 2, 3, 4])),
        ],
    }
}

fn file(stylesheet: &[u8]) -> Vec<u8> {
    let xml = crate::format::gp::write_payload(&crate::fixtures::all_note_values());
    container::write_payload_with_entries(&xml, &[(ENTRY.into(), stylesheet.to_vec())]).unwrap()
}

fn entry(bytes: &[u8]) -> Option<Vec<u8>> {
    let entries = container::read_entries(bytes).unwrap();
    entries.into_iter().find(|(n, _)| n == ENTRY).map(|e| e.1)
}

#[test]
fn every_value_type_round_trips_byte_for_byte() {
    let bytes = encode(&sheet()).unwrap();
    assert_eq!(&bytes[..10], [0, 0, 0, 8, 3, b'a', b'/', b'b', 0, 1]);
    assert_eq!(decode(&bytes), Some(sheet()));
}

#[test]
fn malformed_bytes_are_not_decoded() {
    let good = encode(&sheet()).unwrap();
    let mut trailing = good.clone();
    trailing.push(0);
    for bad in [
        &good[..good.len() - 1],
        &trailing[..],
        &[0, 0, 0, 1, 1, b'k', 9][..],
        &[0, 0, 0, 1, 1, b'k', 0, 2][..],
        &[255, 255, 255, 255][..],
    ] {
        assert_eq!(decode(bad), None, "{bad:?}");
    }
}

#[test]
fn an_overlong_key_is_an_error() {
    let long = Stylesheet::default().with(&"k".repeat(256), StyleValue::Bool(true));
    assert!(encode(&long).is_err());
}

#[test]
fn a_stylesheet_is_read_edited_and_removed() {
    let source = file(&encode(&sheet()).unwrap());
    let (doc, dropped) = Gp::read_with_report(&source).unwrap();
    assert!(dropped.is_empty(), "{dropped:?}");
    assert_eq!(doc.stylesheet(), Some(&sheet()));
    assert_eq!(Gp::write(&doc).unwrap(), source);

    let edited = sheet().with("i", StyleValue::Integer(7));
    let changed = Gp::write(&doc.with_stylesheet(Some(edited.clone()))).unwrap();
    assert_eq!(Gp::read(&changed).unwrap().stylesheet(), Some(&edited));

    let removed = Gp::write(&doc.with_stylesheet(None)).unwrap();
    assert_eq!(entry(&removed), None);
}

#[test]
fn a_new_document_writes_its_stylesheet() {
    let doc = crate::fixtures::all_note_values().with_stylesheet(Some(sheet()));
    let back = Gp::read(&Gp::write(&doc).unwrap()).unwrap();
    assert_eq!(back.stylesheet(), Some(&sheet()));
}

#[test]
fn an_unreadable_stylesheet_is_reported_and_kept() {
    let (mut doc, dropped) = Gp::read_with_report(&file(b"junk")).unwrap();
    assert_eq!(dropped[0].what, "stylesheets");
    assert_eq!(doc.stylesheet(), None);
    doc.title = "changed".into();
    let out = Gp::write(&doc).unwrap();
    assert_eq!(entry(&out), Some(b"junk".to_vec()));
    let _: Document = Gp::read(&out).unwrap();
}
