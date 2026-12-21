//! `Content/BinaryStylesheet`: a big-endian count, then per setting a
//! length-prefixed UTF-8 key, a type byte and the value.

use crate::error::{Error, Result};
use crate::model::{StyleValue, Stylesheet};

pub(super) const ENTRY: &str = "Content/BinaryStylesheet";

fn take<'a>(bytes: &mut &'a [u8], count: usize) -> Option<&'a [u8]> {
    let (head, tail) = bytes.split_at_checked(count)?;
    *bytes = tail;
    Some(head)
}

fn array<const N: usize>(bytes: &mut &[u8]) -> Option<[u8; N]> {
    take(bytes, N)?.try_into().ok()
}

fn int(bytes: &mut &[u8]) -> Option<i32> {
    array(bytes).map(i32::from_be_bytes)
}

fn text(bytes: &mut &[u8], length: usize) -> Option<String> {
    String::from_utf8(take(bytes, length)?.to_vec()).ok()
}

/// `None` when the bytes are not wholly understood, so they are left as they are.
pub(crate) fn decode(mut bytes: &[u8]) -> Option<Stylesheet> {
    let b = &mut bytes;
    let count = usize::try_from(int(b)?).ok()?;
    let mut entries = Vec::new();
    for _ in 0..count {
        let [length] = array(b)?;
        let key = text(b, usize::from(length))?;
        let [kind] = array(b)?;
        let value = match kind {
            0 => match array(b)? {
                [0] => StyleValue::Bool(false),
                [1] => StyleValue::Bool(true),
                _ => return None,
            },
            1 => StyleValue::Integer(int(b)?),
            2 => StyleValue::Float(f32::from_be_bytes(array(b)?)),
            3 => {
                let length = usize::from(u16::from_be_bytes(array(b)?));
                StyleValue::Text(text(b, length)?)
            }
            4 => StyleValue::Point(int(b)?, int(b)?),
            5 => StyleValue::Size(int(b)?, int(b)?),
            6 => StyleValue::Rect(int(b)?, int(b)?, int(b)?, int(b)?),
            7 => StyleValue::Color(array(b)?),
            _ => return None,
        };
        entries.push((key, value));
    }
    bytes.is_empty().then_some(Stylesheet { entries })
}

fn too_long() -> Error {
    Error::Malformed("stylesheet key or text is too long".into())
}

pub(super) fn encode(sheet: &Stylesheet) -> Result<Vec<u8>> {
    let count = i32::try_from(sheet.entries.len()).map_err(|_| too_long())?;
    let mut out = count.to_be_bytes().to_vec();
    for (key, value) in &sheet.entries {
        out.push(u8::try_from(key.len()).map_err(|_| too_long())?);
        out.extend_from_slice(key.as_bytes());
        let mut put = |kind: u8, parts: &[&[u8]]| {
            out.push(kind);
            parts.iter().for_each(|part| out.extend_from_slice(part));
        };
        match value {
            StyleValue::Bool(v) => put(0, &[&[u8::from(*v)]]),
            StyleValue::Integer(v) => put(1, &[&v.to_be_bytes()]),
            StyleValue::Float(v) => put(2, &[&v.to_be_bytes()]),
            StyleValue::Text(v) => {
                let length = u16::try_from(v.len()).map_err(|_| too_long())?;
                put(3, &[&length.to_be_bytes(), v.as_bytes()]);
            }
            StyleValue::Point(x, y) => put(4, &[&x.to_be_bytes(), &y.to_be_bytes()]),
            StyleValue::Size(w, h) => put(5, &[&w.to_be_bytes(), &h.to_be_bytes()]),
            StyleValue::Rect(x, y, w, h) => put(
                6,
                &[
                    &x.to_be_bytes(),
                    &y.to_be_bytes(),
                    &w.to_be_bytes(),
                    &h.to_be_bytes(),
                ],
            ),
            StyleValue::Color(rgba) => put(7, &[rgba]),
        }
    }
    Ok(out)
}

/// The stylesheet among a container's entries.
pub(super) fn read(entries: &[(String, Vec<u8>)]) -> Option<Stylesheet> {
    entries
        .iter()
        .find(|(name, _)| name == ENTRY)
        .and_then(|(_, data)| decode(data))
}

/// Puts `after` where the entry is, when it differs from what was read.
pub(super) fn apply(
    entries: &mut Vec<(String, Vec<u8>)>,
    before: Option<&Stylesheet>,
    after: Option<&Stylesheet>,
) -> Result<()> {
    let encoded = after.map(encode).transpose()?;
    if before.map(encode).transpose()? == encoded {
        return Ok(());
    }
    let at = entries.iter().position(|(name, _)| name == ENTRY);
    match (at, encoded) {
        (Some(at), Some(data)) => entries[at].1 = data,
        (Some(at), None) => {
            entries.remove(at);
        }
        (None, Some(data)) => entries.push((ENTRY.into(), data)),
        (None, None) => {}
    }
    Ok(())
}

#[cfg(test)]
#[path = "stylesheet_test.rs"]
mod tests;
