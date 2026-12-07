use super::*;
use crate::fixtures;

#[test]
fn document_json_is_deterministic_and_round_trips() {
    let document = fixtures::repeated_frets();
    let first = encode(&document).expect("fixture encodes");
    assert_eq!(first, encode(&document).expect("fixture encodes twice"));
    assert_eq!(decode(&first).expect("fixture decodes"), document);
    assert_eq!(
        decode_document(&encode_document(&document).expect("fixture bytes"))
            .expect("fixture bytes decode"),
        document
    );
    assert!(first.contains("\"schemaVersion\":1"));
}

#[test]
fn document_json_rejects_an_unknown_schema() {
    let json = encode(&fixtures::repeated_frets())
        .expect("fixture encodes")
        .replace("\"schemaVersion\":1", "\"schemaVersion\":2");
    assert!(decode(&json).is_err());
}

#[test]
fn native_json_preserves_lyrics_and_loads_documents_without_them() {
    let doc = crate::fixtures::power_chords();
    let old = super::decode(&super::encode(&doc).unwrap()).unwrap();
    assert!(old.lyric_lines(0).is_empty());
    let with_lyrics = doc
        .with_lyric_lines(
            0,
            vec![crate::model::LyricLine {
                start_bar: 1,
                text: "riv-er".into(),
            }],
        )
        .unwrap();
    let restored = super::decode(&super::encode(&with_lyrics).unwrap()).unwrap();
    assert_eq!(restored.lyric_lines(0), with_lyrics.lyric_lines(0));
    assert_eq!(restored.lyrics_by_beat(0), with_lyrics.lyrics_by_beat(0));
}
