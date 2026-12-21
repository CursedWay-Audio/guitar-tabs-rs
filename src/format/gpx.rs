//! The `.gpx` adapter: the Guitar Pro 6 container around a GPIF score.
//!
//! A `.gpx` file is either `BCFS`, a small file system of 4096-byte sectors, or
//! `BCFZ`, the same file system compressed with a bit-level LZ scheme. The
//! file system holds `score.gpif`, whose XML the `.gp` adapter already reads,
//! so this module only unpacks the container.
//!
//! Reads only. To keep a score, convert it with [`crate::save`], which writes
//! the `.gp` container.

use super::gp::{parse_payload_with_limits, DEFAULT_CONTAINER_LIMITS, DEFAULT_XML_LIMITS};
use super::{Dropped, ReadFormat};
use crate::error::{Error, Result};
use crate::model::Document;

const SECTOR: usize = 0x1000;
const SCORE: &[u8] = b"score.gpif";

/// The Guitar Pro 6 container format.
#[derive(Debug, Clone, Copy, Default)]
pub struct Gpx;

fn malformed(what: &str) -> Error {
    Error::Malformed(format!("gpx: {what}"))
}

/// Reads bits most significant first, as the compressed stream is laid out.
struct Bits<'a> {
    data: &'a [u8],
    at: usize,
}

impl Bits<'_> {
    fn bit(&mut self) -> Result<u32> {
        let byte = self
            .data
            .get(self.at / 8)
            .ok_or_else(|| malformed("compressed data ends early"))?;
        let bit = (byte >> (7 - self.at % 8)) & 1;
        self.at += 1;
        Ok(u32::from(bit))
    }

    /// `count` bits, the first one read being the most significant.
    fn bits(&mut self, count: u32) -> Result<u32> {
        (0..count).try_fold(0, |acc, _| Ok((acc << 1) | self.bit()?))
    }

    /// `count` bits, the first one read being the least significant.
    fn bits_reversed(&mut self, count: u32) -> Result<u32> {
        (0..count).try_fold(0, |acc, i| Ok(acc | (self.bit()? << i)))
    }
}

/// Expands a `BCFZ` body: a length, then literal runs and back-references.
fn decompress(body: &[u8]) -> Result<Vec<u8>> {
    let limits = DEFAULT_CONTAINER_LIMITS;
    let (length, stream) = body
        .split_first_chunk::<4>()
        .ok_or_else(|| malformed("no length"))?;
    let expected = usize::try_from(u32::from_le_bytes(*length)).unwrap_or(usize::MAX);
    if expected > limits.max_entry_bytes
        || expected / limits.max_compression_ratio.max(1) > body.len()
    {
        return Err(Error::LimitExceeded {
            resource: "GPX decompressed bytes",
            limit: limits.max_entry_bytes,
        });
    }
    let mut bits = Bits {
        data: stream,
        at: 0,
    };
    let mut out: Vec<u8> = Vec::with_capacity(expected.min(1 << 24));
    while out.len() < expected {
        if bits.bit()? == 1 {
            let word = bits.bits(4)?;
            let offset = bits.bits_reversed(word)? as usize;
            let size = bits.bits_reversed(word)? as usize;
            let from = out
                .len()
                .checked_sub(offset)
                .filter(|_| offset > 0)
                .ok_or_else(|| malformed("back-reference before the start"))?;
            // the reference copies at most `offset` bytes, so it never overlaps its own output
            let count = offset.min(size).min(expected - out.len());
            out.extend_from_within(from..from + count);
        } else {
            let run = bits.bits_reversed(2)?;
            for _ in 0..run {
                out.push(u8::try_from(bits.bits(8)?).unwrap_or(0));
            }
        }
    }
    out.truncate(expected);
    Ok(out)
}

fn int_at(image: &[u8], at: usize) -> Option<usize> {
    let bytes = image.get(at..at.checked_add(4)?)?;
    usize::try_from(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]])).ok()
}

/// Finds a file in the sector table and joins its sectors.
fn extract(image: &[u8], wanted: &[u8]) -> Result<Vec<u8>> {
    let mut at = SECTOR;
    while at + SECTOR <= image.len() {
        let entry = &image[at..at + SECTOR];
        at += SECTOR;
        if int_at(entry, 0) != Some(2) {
            continue;
        }
        let name = entry[4..4 + 127]
            .split(|b| *b == 0)
            .next()
            .unwrap_or_default();
        if name != wanted {
            continue;
        }
        let size = int_at(entry, 0x8C).ok_or_else(|| malformed("entry without a size"))?;
        let mut data = Vec::new();
        let mut slot = 0x94;
        while data.len() < size {
            let Some(sector) = int_at(entry, slot).filter(|s| *s != 0) else {
                break;
            };
            let start = sector
                .checked_mul(SECTOR)
                .ok_or_else(|| malformed("sector out of range"))?;
            data.extend_from_slice(
                image
                    .get(start..)
                    .and_then(|rest| rest.get(..SECTOR))
                    .ok_or_else(|| malformed("sector out of range"))?,
            );
            slot += 4;
        }
        data.truncate(size);
        return Ok(data);
    }
    Err(malformed("no score in the file system"))
}

/// Notes of Guitar Pro 6 carry a string and a fret but no pitch; the pitch is
/// the open string plus the track's capo plus the fret.
fn fill_pitches(doc: &mut Document) {
    let index: std::collections::HashMap<u32, usize> = doc
        .bars
        .iter()
        .enumerate()
        .map(|(i, b)| (b.id, i))
        .collect();
    for (t, track) in doc.tracks.iter().enumerate() {
        for master in &doc.master_bars {
            let Some(bar) = master
                .bar_ids
                .get(t)
                .and_then(|id| u32::try_from(*id).ok())
                .and_then(|id| index.get(&id))
                .map(|i| &mut doc.bars[*i])
            else {
                continue;
            };
            for note in bar
                .voices
                .iter_mut()
                .flat_map(|v| &mut v.beats)
                .flat_map(|b| &mut b.notes)
            {
                if let (None, Some(string), Some(fret)) = (note.midi, note.string, note.fret) {
                    // The fret counts from the capo.
                    note.midi = crate::model::sounding_pitch(&track.tuning, string, fret)
                        .map(|pitch| pitch + track.capo);
                }
            }
        }
    }
}

/// Drum notes of Guitar Pro 6 name a kit element and variation by number, and
/// the file holds no table for them, so the instrument is not known.
fn unknown_drums(doc: &Document) -> usize {
    let index: std::collections::HashMap<u32, usize> = doc
        .bars
        .iter()
        .enumerate()
        .map(|(i, b)| (b.id, i))
        .collect();
    doc.tracks
        .iter()
        .enumerate()
        .filter(|(_, t)| t.is_percussion())
        .flat_map(|(t, _)| {
            doc.master_bars
                .iter()
                .filter_map(move |m| m.bar_ids.get(t).and_then(|id| u32::try_from(*id).ok()))
        })
        .filter_map(|id| index.get(&id).map(|i| &doc.bars[*i]))
        .flat_map(|bar| {
            bar.voices
                .iter()
                .flat_map(|v| &v.beats)
                .flat_map(|b| &b.notes)
        })
        .filter(|n| n.midi.is_none() && n.string.is_none() && n.articulation.is_none())
        .count()
}

impl Gpx {
    /// Reads a GPX file and reports the content that was not kept.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Malformed`] if the container or its score is unreadable,
    /// and [`Error::LimitExceeded`] if it exceeds the default limits.
    pub fn read_with_report(bytes: &[u8]) -> Result<(Document, Vec<Dropped>)> {
        let doc = <Self as ReadFormat>::read(bytes)?;
        let drums = unknown_drums(&doc);
        let dropped = (drums > 0)
            .then_some(Dropped {
                what: "drum instruments (kit elements of Guitar Pro 6)",
                count: drums,
            })
            .into_iter()
            .collect();
        Ok((doc, dropped))
    }
}

impl ReadFormat for Gpx {
    const NAME: &'static str = "gpx";

    fn detect(bytes: &[u8]) -> bool {
        bytes.starts_with(b"BCFZ") || bytes.starts_with(b"BCFS")
    }

    fn read(bytes: &[u8]) -> Result<Document> {
        if bytes.len() > DEFAULT_CONTAINER_LIMITS.max_archive_bytes {
            return Err(Error::LimitExceeded {
                resource: "GPX bytes",
                limit: DEFAULT_CONTAINER_LIMITS.max_archive_bytes,
            });
        }
        let image = match bytes.get(..4) {
            Some(b"BCFZ") => decompress(&bytes[4..])?,
            Some(b"BCFS") => bytes.to_vec(),
            _ => return Err(malformed("not a GPX file")),
        };
        // both forms are a `BCFS` image whose sectors are counted from after its magic
        let image = image
            .strip_prefix(b"BCFS")
            .ok_or_else(|| malformed("no file system"))?;
        let xml = String::from_utf8(extract(image, SCORE)?).map_err(|e| Error::format("gpx", e))?;
        let mut doc = parse_payload_with_limits(&xml, DEFAULT_XML_LIMITS)?;
        fill_pitches(&mut doc);
        if let Ok(data) = extract(image, b"BinaryStylesheet") {
            doc = doc.with_stylesheet(super::gp::decode_stylesheet(&data));
        }
        Ok(doc)
    }
}

#[cfg(test)]
#[path = "gpx_test.rs"]
mod tests;
