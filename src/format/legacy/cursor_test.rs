use super::*;

#[test]
fn reads_little_endian_and_reports_the_end() {
    let mut c = Cursor::new(&[0x01, 0x02, 0xFF, 0xFF, 0xFF, 0xFF, 0x7F]);
    assert_eq!(c.i16().unwrap(), 0x0201);
    assert_eq!(c.i32().unwrap(), -1);
    assert_eq!(c.u8().unwrap(), 0x7F);
    assert!(c.u8().is_err());
}

#[test]
fn string_forms_honour_their_length_prefixes() {
    // byte-sized: length 2 inside a 5-byte field
    let mut c = Cursor::new(&[2, b'a', b'b', 0, 0, 0]);
    assert_eq!(c.byte_string(5).unwrap(), "ab");
    assert_eq!(c.remaining(), 0);
    // int-sized
    let mut c = Cursor::new(&[3, 0, 0, 0, b'x', b'y', b'z']);
    assert_eq!(c.int_string().unwrap(), "xyz");
    // int + byte: field size 4 = 1 length byte + 3 text bytes, 2 used
    let mut c = Cursor::new(&[4, 0, 0, 0, 2, b'h', b'i', 0]);
    assert_eq!(c.int_byte_string().unwrap(), "hi");
}

#[test]
fn text_is_decoded_as_windows_1252() {
    assert_eq!(decode_text(&[0x80, 0xE9, 0x93, b'a']), "€é“a");
}

#[test]
fn implausible_counts_are_rejected_not_allocated() {
    let mut c = Cursor::new(&[0xFF, 0xFF, 0xFF, 0x7F]);
    assert!(c.count("beat").is_err());
    let mut c = Cursor::new(&[0xFF, 0xFF, 0xFF, 0xFF]);
    assert!(c.count("beat").is_err());
}

#[test]
fn cyrillic_in_windows_1251_is_recognised() {
    // "Привет" in Windows-1251
    assert_eq!(decode_text(&[0xCF, 0xF0, 0xE8, 0xE2, 0xE5, 0xF2]), "Привет");
    // a two-letter word with no Latin letters
    assert_eq!(decode_text(&[0xD2, 0xFB]), "Ты");
    // Portuguese accents stay Latin: only two high bytes in a row
    assert_eq!(decode_text(b"Cora\xE7\xE3o"), "Coração");
}
