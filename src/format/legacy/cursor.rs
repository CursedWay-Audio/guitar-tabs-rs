//! A bounds-checked little-endian reader over the bytes of a legacy file.
//!
//! Every read returns an error at the end of the input instead of panicking,
//! so a truncated or hostile file cannot crash the reader.

use crate::error::{Error, Result};

/// Windows-1252 code points for the bytes `0x80..=0x9F`; the rest of the
/// code page matches Latin-1. `'\u{FFFD}'` marks the five undefined bytes.
const CP1252_HIGH: [char; 32] = [
    '€', '\u{FFFD}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{FFFD}', 'Ž',
    '\u{FFFD}', '\u{FFFD}', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{FFFD}',
    'ž', 'Ÿ',
];

/// Windows-1251 code points for the bytes `0x80..=0xFF`, used for Cyrillic text.
const CP1251_HIGH: [char; 128] = [
    'Ђ', 'Ѓ', '‚', 'ѓ', '„', '…', '†', '‡', '€', '‰', 'Љ', '‹', 'Њ', 'Ќ', 'Ћ', 'Џ', 'ђ', '‘', '’',
    '“', '”', '•', '–', '—', '\u{FFFD}', '™', 'љ', '›', 'њ', 'ќ', 'ћ', 'џ', ' ', 'Ў', 'ў', 'Ј',
    '¤', 'Ґ', '¦', '§', 'Ё', '©', 'Є', '«', '¬', '\u{AD}', '®', 'Ї', '°', '±', 'І', 'і', 'ґ', 'µ',
    '¶', '·', 'ё', '№', 'є', '»', 'ј', 'Ѕ', 'ѕ', 'ї', 'А', 'Б', 'В', 'Г', 'Д', 'Е', 'Ж', 'З', 'И',
    'Й', 'К', 'Л', 'М', 'Н', 'О', 'П', 'Р', 'С', 'Т', 'У', 'Ф', 'Х', 'Ц', 'Ч', 'Ш', 'Щ', 'Ъ', 'Ы',
    'Ь', 'Э', 'Ю', 'Я', 'а', 'б', 'в', 'г', 'д', 'е', 'ж', 'з', 'и', 'й', 'к', 'л', 'м', 'н', 'о',
    'п', 'р', 'с', 'т', 'у', 'ф', 'х', 'ц', 'ч', 'ш', 'щ', 'ъ', 'ы', 'ь', 'э', 'ю', 'я',
];

/// Whether the bytes read as Cyrillic in Windows-1251 rather than as accented
/// Latin in Windows-1252: a word made only of high letters, which accented
/// Latin text almost never produces.
fn looks_cyrillic(bytes: &[u8]) -> bool {
    let mut run = 0;
    let mut longest = 0;
    for &b in bytes {
        run = if b >= 0xC0 { run + 1 } else { 0 };
        longest = longest.max(run);
    }
    let has_ascii_letter = bytes.iter().any(u8::is_ascii_alphabetic);
    longest >= 3 || (longest >= 2 && !has_ascii_letter)
}

/// Decodes text as Windows-1252, the code page Guitar Pro 3-5 writes, or as
/// Windows-1251 when it plainly is Cyrillic: the files carry no code page.
pub(crate) fn decode_text(bytes: &[u8]) -> String {
    if looks_cyrillic(bytes) {
        return bytes
            .iter()
            .map(|&b| {
                if b < 0x80 {
                    char::from(b)
                } else {
                    CP1251_HIGH[usize::from(b - 0x80)]
                }
            })
            .collect();
    }
    bytes
        .iter()
        .map(|&b| match b {
            0x80..=0x9F => CP1252_HIGH[usize::from(b - 0x80)],
            _ => char::from(b),
        })
        .collect()
}

pub(crate) fn truncated() -> Error {
    Error::Malformed("legacy Guitar Pro file ends unexpectedly".into())
}

/// Position-tracking reader.
pub(crate) struct Cursor<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> Cursor<'a> {
    pub(crate) fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }

    /// The input from the current position on, without consuming it.
    pub(crate) fn rest(&self) -> &'a [u8] {
        &self.data[self.pos..]
    }

    /// Bytes not yet read.
    pub(crate) fn remaining(&self) -> usize {
        self.data.len() - self.pos
    }

    pub(crate) fn bytes(&mut self, n: usize) -> Result<&'a [u8]> {
        let end = self.pos.checked_add(n).ok_or_else(truncated)?;
        let out = self.data.get(self.pos..end).ok_or_else(truncated)?;
        self.pos = end;
        Ok(out)
    }

    pub(crate) fn skip(&mut self, n: usize) -> Result<()> {
        self.bytes(n).map(|_| ())
    }

    pub(crate) fn u8(&mut self) -> Result<u8> {
        Ok(self.bytes(1)?[0])
    }

    pub(crate) fn i8(&mut self) -> Result<i8> {
        Ok(i8::from_le_bytes([self.u8()?]))
    }

    pub(crate) fn bool(&mut self) -> Result<bool> {
        Ok(self.u8()? != 0)
    }

    pub(crate) fn i16(&mut self) -> Result<i16> {
        let b = self.bytes(2)?;
        Ok(i16::from_le_bytes([b[0], b[1]]))
    }

    pub(crate) fn i32(&mut self) -> Result<i32> {
        let b = self.bytes(4)?;
        Ok(i32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    /// A count that must be non-negative and cannot exceed the bytes left,
    /// since every counted item takes at least one byte.
    pub(crate) fn count(&mut self, what: &str) -> Result<usize> {
        let n = self.i32()?;
        usize::try_from(n)
            .ok()
            .filter(|n| *n <= self.remaining())
            .ok_or_else(|| Error::Malformed(format!("implausible {what} count {n}")))
    }

    /// One length byte, then a field of `size` bytes of which `length` are text.
    pub(crate) fn byte_string(&mut self, size: usize) -> Result<String> {
        let length = usize::from(self.u8()?);
        let field = self.bytes(size)?;
        Ok(decode_text(&field[..length.min(size)]))
    }

    /// A 4-byte length, then that many bytes of text.
    pub(crate) fn int_string(&mut self) -> Result<String> {
        let length = self.count("string")?;
        Ok(decode_text(self.bytes(length)?))
    }

    /// A 4-byte field size, one length byte, then `size - 1` bytes of which
    /// `length` are text.
    pub(crate) fn int_byte_string(&mut self) -> Result<String> {
        let size = self.i32()?;
        if size <= 0 {
            return Ok(String::new());
        }
        let size = usize::try_from(size - 1).map_err(|_| truncated())?;
        self.byte_string(size)
    }
}

#[cfg(test)]
#[path = "cursor_test.rs"]
mod tests;
