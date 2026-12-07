use super::*;

#[test]
fn version_is_read_from_the_leading_text() {
    let mut bytes = vec![24];
    bytes.extend(b"FICHIER GUITAR PRO v4.06");
    bytes.resize(31, 0);
    assert_eq!(sniff_version(&bytes), Some(Version { major: 4, minor: 6 }));
    assert_eq!(sniff_version(b"\x05hello"), None);
    assert_eq!(sniff_version(&[]), None);
}

#[test]
fn a_garbage_version_buffer_after_the_text_is_ignored() {
    // real GP5 files leave stale bytes after the version text in its buffer
    let mut bytes = vec![24];
    bytes.extend(b"FICHIER GUITAR PRO v5.10");
    bytes.extend([0x12, 0x00, 0x02, 0x92, 0x49, 0x00]);
    assert_eq!(
        sniff_version(&bytes),
        Some(Version {
            major: 5,
            minor: 10
        })
    );
}

fn header(repeat_start: bool, alternate: u32) -> MeasureHeader {
    MeasureHeader {
        repeat_start,
        alternate,
        ..MeasureHeader::default()
    }
}

#[test]
fn alternate_endings_exclude_those_already_taken() {
    assert_eq!(
        alternate_mask(2, &[]),
        0b11,
        "ending 2 also plays on the first pass"
    );
    let first_ending = [header(true, 0), header(false, 0b01)];
    assert_eq!(alternate_mask(2, &first_ending), 0b10);
    // a new repeat starts afresh
    let earlier = [header(false, 0b01), header(true, 0)];
    assert_eq!(alternate_mask(1, &earlier), 0b01);
}

#[test]
fn an_extreme_channel_number_is_not_an_overflow() {
    use super::super::fixture::{write, Format, Song};
    let mut bytes = write(&Song::guitar(vec![vec![]]), Format::Gp3);
    // the channel is the 2nd int after the 7 tuning ints of the only track
    let at = bytes
        .windows(6)
        .position(|w| w == b"\x06Guita")
        .expect("track name");
    let channel = at + 1 + 40 + 4 + 28 + 4;
    bytes[channel..channel + 4].copy_from_slice(&i32::MIN.to_le_bytes());
    let _ = super::super::read_with_report(&bytes);
}

#[test]
fn legacy_lyric_payload_keeps_diacritics_and_empty_lines() {
    let mut bytes = 2i32.to_le_bytes().to_vec();
    for (bar, text) in [
        (3i32, &b"caf\xe9"[..]),
        (0, b""),
        (0, b""),
        (0, b""),
        (0, b""),
    ] {
        bytes.extend(bar.to_le_bytes());
        bytes.extend((text.len() as i32).to_le_bytes());
        bytes.extend(text);
    }
    let (track, lines) = read_lyrics(&mut Cursor::new(&bytes)).unwrap().unwrap();
    assert_eq!(track, 1);
    assert_eq!(
        lines[0],
        LyricLine {
            start_bar: 2,
            text: "café".into()
        }
    );
    assert_eq!(lines.len(), 5);
}
