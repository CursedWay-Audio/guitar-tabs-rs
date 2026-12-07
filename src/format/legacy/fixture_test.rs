use super::*;

#[test]
fn every_layout_starts_with_its_version_string() {
    let song = Song::guitar(vec![vec![quarter(1, 0)]]);
    for (format, text) in [
        (Format::Gp3, "v3.00"),
        (Format::Gp4, "v4.06"),
        (Format::Gp5v00, "v5.00"),
        (Format::Gp5v10, "v5.10"),
    ] {
        let bytes = write(&song, format);
        assert_eq!(bytes[0], 24, "{format:?}");
        assert!(std::str::from_utf8(&bytes[1..25]).unwrap().ends_with(text));
        assert!(bytes.len() > 31);
    }
}

#[test]
fn the_lyrics_fixture_encodes_the_binary_layout() {
    let mut song = Song::guitar(vec![vec![quarter(1, 0)]]);
    song.lyrics = Some((2, vec![(3, "sky".into())]));
    let bytes = write(&song, Format::Gp4);
    assert!(bytes
        .windows(15)
        .any(|window| window == b"\x02\0\0\0\x03\0\0\0\x03\0\0\0sky"));
}
