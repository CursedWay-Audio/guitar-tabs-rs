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
    assert_eq!(sniff_version(&bytes), Some(Version { major: 5, minor: 10 }));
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
    assert_eq!(alternate_mask(2, &[]), 0b11, "ending 2 also plays on the first pass");
    let first_ending = [header(true, 0), header(false, 0b01)];
    assert_eq!(alternate_mask(2, &first_ending), 0b10);
    // a new repeat starts afresh
    let earlier = [header(false, 0b01), header(true, 0)];
    assert_eq!(alternate_mask(1, &earlier), 0b01);
}
