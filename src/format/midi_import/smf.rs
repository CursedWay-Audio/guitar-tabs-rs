//! A standard MIDI file read into notes, tempo and meter events.
//!
//! Every position is converted to output ticks, 480 per quarter note, the
//! resolution the rest of the importer and the MIDI writer use. Positions stay
//! `f64` until the importer quantizes them.

use crate::error::{Error, Result};
use std::collections::{BTreeMap, VecDeque};

/// Output ticks per quarter note.
pub(super) const QUARTER: f64 = 480.0;

/// One sounding note, start and end in output ticks.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct RawNote {
    pub start: f64,
    pub end: f64,
    pub pitch: u8,
    /// How hard the note was struck, 1 to 127.
    pub velocity: u8,
}

/// One `MTrk` chunk: its name and its notes, sorted by start.
#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct SmfTrack {
    pub name: Option<String>,
    pub notes: Vec<RawNote>,
}

/// The parts of a standard MIDI file the importer uses.
#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct Smf {
    /// (position, microseconds per quarter note), sorted by position.
    pub tempos: Vec<(f64, u32)>,
    /// (position, numerator, denominator), sorted by position.
    pub meters: Vec<(f64, u32, u32)>,
    pub tracks: Vec<SmfTrack>,
}

fn malformed(what: &str) -> Error {
    Error::Malformed(format!("MIDI: {what}"))
}

fn byte(bytes: &[u8], at: &mut usize) -> Result<u8> {
    let value = *bytes.get(*at).ok_or_else(|| malformed("truncated event"))?;
    *at += 1;
    Ok(value)
}

fn varlen(bytes: &[u8], at: &mut usize) -> Result<usize> {
    let mut value = 0usize;
    for _ in 0..4 {
        let b = byte(bytes, at)?;
        value = (value << 7) | usize::from(b & 0x7f);
        if b & 0x80 == 0 {
            return Ok(value);
        }
    }
    Err(malformed("invalid variable-length number"))
}

fn slice<'a>(bytes: &'a [u8], at: &mut usize, len: usize) -> Result<&'a [u8]> {
    let end = at
        .checked_add(len)
        .ok_or_else(|| malformed("length overflow"))?;
    let data = bytes
        .get(*at..end)
        .ok_or_else(|| malformed("truncated data"))?;
    *at = end;
    Ok(data)
}

/// Parses a format 0 or 1 file with a ticks-per-quarter division.
pub(super) fn parse(bytes: &[u8]) -> Result<Smf> {
    let mut at = 0;
    if slice(bytes, &mut at, 4)? != b"MThd" {
        return Err(malformed("missing MThd header"));
    }
    let header_len = u32::from_be_bytes(slice(bytes, &mut at, 4)?.try_into().expect("4 bytes"));
    let header = slice(bytes, &mut at, header_len as usize)?;
    if header.len() < 6 {
        return Err(malformed("header too short"));
    }
    let format = u16::from_be_bytes([header[0], header[1]]);
    let count = u16::from_be_bytes([header[2], header[3]]);
    let division = u16::from_be_bytes([header[4], header[5]]);
    if format > 1 {
        return Err(malformed("only format 0 and 1 files are supported"));
    }
    if division == 0 || division & 0x8000 != 0 {
        return Err(malformed("SMPTE or zero time division is not supported"));
    }
    let scale = QUARTER / f64::from(division);
    let mut smf = Smf::default();
    // A header that counts more chunks than the file holds reads what is there.
    while smf.tracks.len() < usize::from(count) && bytes.len().saturating_sub(at) >= 8 {
        // Unknown chunks are skipped, as the standard asks.
        loop {
            // Trailing unknown chunks or padding after the last track end the file.
            if bytes.len().saturating_sub(at) < 8 {
                break;
            }
            let kind = slice(bytes, &mut at, 4)?;
            let len = u32::from_be_bytes(slice(bytes, &mut at, 4)?.try_into().expect("4 bytes"));
            let data = slice(bytes, &mut at, len as usize)?;
            if kind == b"MTrk" {
                let parsed = track(data, scale, &mut smf)?;
                smf.tracks.push(parsed);
                break;
            }
        }
    }
    smf.tempos.sort_by(|a, b| a.0.total_cmp(&b.0));
    smf.meters.sort_by(|a, b| a.0.total_cmp(&b.0));
    Ok(smf)
}

fn track(data: &[u8], scale: f64, smf: &mut Smf) -> Result<SmfTrack> {
    let mut at = 0;
    let mut tick = 0u64;
    let mut running = 0u8;
    let mut result = SmfTrack::default();
    // Open notes per (channel, pitch), oldest first: a note-off ends the oldest.
    let mut open: BTreeMap<(u8, u8), VecDeque<(f64, u8)>> = BTreeMap::new();
    while at < data.len() {
        tick += varlen(data, &mut at)? as u64;
        let position = tick as f64 * scale;
        let mut status = byte(data, &mut at)?;
        if status & 0x80 == 0 {
            if running == 0 {
                return Err(malformed("data byte without a status"));
            }
            status = running;
            at -= 1;
        }
        match status {
            0xff => {
                // Meta and SysEx events cancel running status.
                running = 0;
                let kind = byte(data, &mut at)?;
                let len = varlen(data, &mut at)?;
                let body = slice(data, &mut at, len)?;
                match (kind, body) {
                    (0x03, name) if result.name.is_none() => {
                        result.name = Some(String::from_utf8_lossy(name).into_owned());
                    }
                    (0x51, [a, b, c]) => smf
                        .tempos
                        .push((position, u32::from_be_bytes([0, *a, *b, *c]).max(1))),
                    (0x58, [numerator, power, ..]) if *numerator > 0 && *power <= 7 => {
                        smf.meters
                            .push((position, u32::from(*numerator), 1 << u32::from(*power)));
                    }
                    (0x2f, _) => break,
                    _ => {}
                }
            }
            0xf0 | 0xf7 => {
                running = 0;
                let len = varlen(data, &mut at)?;
                slice(data, &mut at, len)?;
            }
            0xf1..=0xfe => return Err(malformed("system message inside a track")),
            _ => {
                running = status;
                let data_len = if matches!(status & 0xf0, 0xc0 | 0xd0) {
                    1
                } else {
                    2
                };
                let body = slice(data, &mut at, data_len)?;
                if body.iter().any(|b| b & 0x80 != 0) {
                    return Err(malformed("status byte where a data byte belongs"));
                }
                let key = (status & 0x0f, body[0]);
                let kind = status & 0xf0;
                if kind == 0x90 && body[1] > 0 {
                    open.entry(key).or_default().push_back((position, body[1]));
                } else if kind == 0x80 || kind == 0x90 {
                    if let Some((start, velocity)) =
                        open.get_mut(&key).and_then(VecDeque::pop_front)
                    {
                        result.notes.push(RawNote {
                            start,
                            end: position,
                            pitch: key.1,
                            velocity,
                        });
                    }
                }
            }
        }
    }
    // A note never released ends where the track ends.
    let end = tick as f64 * scale;
    result
        .notes
        .extend(open.into_iter().flat_map(|((_, pitch), starts)| {
            starts
                .into_iter()
                .map(move |(start, velocity)| RawNote {
                    start,
                    end,
                    pitch,
                    velocity,
                })
        }));
    result
        .notes
        .sort_by(|a, b| a.start.total_cmp(&b.start).then(a.pitch.cmp(&b.pitch)));
    Ok(result)
}

#[cfg(test)]
#[path = "smf_test.rs"]
mod tests;
