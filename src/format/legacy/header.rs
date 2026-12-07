//! The score-wide part of a GP3/GP4/GP5 file: version, information, mixer
//! channels, measure headers and track headers.

use super::cursor::Cursor;
use super::Losses;
use crate::error::{Error, Result};
use crate::model::LyricLine;

/// A file version, as `(major, minor)` from the text `v5.10` -> `(5, 10)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Version {
    pub major: u8,
    pub minor: u8,
}

const VERSION_PREFIX: &[u8] = b"FICHIER GUITAR PRO v";

/// Reads the version string without consuming input.
pub(crate) fn sniff_version(bytes: &[u8]) -> Option<Version> {
    let length = usize::from(*bytes.first()?);
    let text = bytes.get(1..1 + length.min(30))?;
    let rest = text.strip_prefix(VERSION_PREFIX)?;
    let rest = std::str::from_utf8(rest).ok()?;
    let (major, minor) = rest.split_once('.')?;
    Some(Version {
        major: major.parse().ok()?,
        minor: minor.parse().ok()?,
    })
}

pub(crate) fn read_version(c: &mut Cursor) -> Result<Version> {
    let version = sniff_version(c.rest())
        .ok_or_else(|| Error::Malformed("not a Guitar Pro 3-5 file".into()))?;
    c.skip(31)?;
    Ok(version)
}

/// One of the 64 mixer channels (4 ports of 16).
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Channel {
    pub instrument: i32,
    pub volume: u8,
    pub balance: u8,
}

/// Score information and global settings.
#[derive(Debug, Default)]
pub(crate) struct Song {
    pub title: String,
    pub artist: String,
    pub tempo: i32,
    /// Key signature as a count of sharps (positive) or flats (negative).
    pub key: i32,
    pub channels: Vec<Channel>,
    /// Navigation signs as `(1-based measure, direction)`.
    pub directions: Vec<(usize, &'static str)>,
    pub measure_count: usize,
    pub track_count: usize,
    pub lyrics: Option<(usize, Vec<LyricLine>)>,
}

const DIRECTIONS: [&str; 19] = [
    "Coda",
    "DoubleCoda",
    "Segno",
    "SegnoSegno",
    "Fine",
    "DaCapo",
    "DaCapoAlCoda",
    "DaCapoAlDoubleCoda",
    "DaCapoAlFine",
    "DaSegno",
    "DaSegnoAlCoda",
    "DaSegnoAlDoubleCoda",
    "DaSegnoAlFine",
    "DaSegnoSegno",
    "DaSegnoSegnoAlCoda",
    "DaSegnoSegnoAlDoubleCoda",
    "DaSegnoSegnoAlFine",
    "DaCoda",
    "DaDoubleCoda",
];

fn read_info(c: &mut Cursor, v: Version, song: &mut Song, lost: &mut Losses) -> Result<()> {
    song.title = c.int_byte_string()?;
    let subtitle = c.int_byte_string()?;
    song.artist = c.int_byte_string()?;
    let album = c.int_byte_string()?;
    let words = c.int_byte_string()?;
    let music = if v.major >= 5 {
        c.int_byte_string()?
    } else {
        String::new()
    };
    let rest = [
        c.int_byte_string()?,
        c.int_byte_string()?,
        c.int_byte_string()?,
    ];
    let notices = c.count("notice")?;
    for _ in 0..notices {
        c.int_byte_string()?;
    }
    let extra = [subtitle, album, words, music]
        .iter()
        .chain(rest.iter())
        .filter(|s| !s.is_empty())
        .count();
    lost.add_n("score information fields (subtitle, album, credits)", extra);
    lost.add_n("notice lines", notices);
    Ok(())
}

fn read_channels(c: &mut Cursor) -> Result<Vec<Channel>> {
    (0..64)
        .map(|_| {
            let instrument = c.i32()?;
            let volume = c.u8()?;
            let balance = c.u8()?;
            c.skip(6)?; // chorus, reverb, phaser, tremolo, two blanks
            Ok(Channel {
                instrument,
                volume,
                balance,
            })
        })
        .collect()
}

fn read_lyrics(c: &mut Cursor) -> Result<Option<(usize, Vec<LyricLine>)>> {
    let track = c.i32()?;
    let mut lines = Vec::with_capacity(5);
    for _ in 0..5 {
        let start = c.i32()?;
        lines.push(LyricLine {
            start_bar: usize::try_from(start.saturating_sub(1)).unwrap_or_default(),
            text: c.int_string()?,
        });
    }
    Ok(usize::try_from(track.saturating_sub(1))
        .ok()
        .filter(|_| lines.iter().any(|line| !line.text.is_empty()))
        .map(|track| (track, lines)))
}

/// Reads everything before the measure headers.
pub(crate) fn read_song(c: &mut Cursor, v: Version, lost: &mut Losses) -> Result<Song> {
    let mut song = Song::default();
    read_info(c, v, &mut song, lost)?;
    match v.major {
        3 => {
            c.skip(1)?; // triplet feel
            song.tempo = c.i32()?;
            song.key = c.i32()?;
        }
        4 => {
            c.skip(1)?; // triplet feel
            song.lyrics = read_lyrics(c)?;
            song.tempo = c.i32()?;
            song.key = c.i32()?;
            c.skip(1)?; // octave
        }
        _ => {
            song.lyrics = read_lyrics(c)?;
            if v.minor > 0 {
                c.skip(4 + 4 + 11)?; // master volume, reverb, equaliser
            }
            c.skip(30)?; // page geometry
            for _ in 0..10 {
                c.int_byte_string()?; // page header and footer texts
            }
            c.int_byte_string()?; // tempo name
            song.tempo = c.i32()?;
            if v.minor > 0 {
                c.skip(1)?; // hide tempo
            }
            song.key = i32::from(c.i8()?);
            c.skip(3 + 1)?; // reserved, octave
        }
    }
    song.channels = read_channels(c)?;
    if v.major >= 5 {
        for name in DIRECTIONS {
            let measure = c.i16()?;
            if let Ok(measure) = usize::try_from(measure) {
                if measure > 0 {
                    song.directions.push((measure, name));
                }
            }
        }
        c.skip(4)?; // master reverb
    }
    song.measure_count = c.count("measure")?;
    song.track_count = c.count("track")?;
    if song
        .lyrics
        .as_ref()
        .is_some_and(|(track, _)| *track >= song.track_count)
    {
        song.lyrics = None;
        lost.add("lyrics with an invalid track reference");
    }
    Ok(song)
}

/// What a measure header says; unset fields repeat the previous bar.
#[derive(Debug, Clone, Default)]
pub(crate) struct MeasureHeader {
    pub time: (u32, u32),
    pub repeat_start: bool,
    pub repeat_end: Option<u32>,
    pub alternate: u32,
    pub marker: Option<String>,
    pub double_bar: bool,
    pub direction: Option<&'static str>,
    /// Key signature set at this bar, as `(sharps, minor)`.
    pub key: Option<(i32, bool)>,
}

/// Reads the headers of all measures.
pub(crate) fn read_measure_headers(
    c: &mut Cursor,
    v: Version,
    song: &Song,
    lost: &mut Losses,
) -> Result<Vec<MeasureHeader>> {
    let mut headers: Vec<MeasureHeader> = Vec::with_capacity(song.measure_count);
    let mut time = (4, 4);
    let mut current_key = (song.key, false);
    for number in 1..=song.measure_count {
        if v.major >= 5 && number > 1 {
            c.skip(1)?;
        }
        let flags = c.u8()?;
        if flags & 0x01 != 0 {
            time.0 = u32::from(c.u8()?);
        }
        if flags & 0x02 != 0 {
            time.1 = u32::from(c.u8()?);
        }
        if time.0 == 0 || time.1 == 0 {
            return Err(Error::Malformed("time signature must be non-zero".into()));
        }
        let mut header = MeasureHeader {
            time,
            repeat_start: flags & 0x04 != 0,
            double_bar: flags & 0x80 != 0,
            ..MeasureHeader::default()
        };
        if flags & 0x08 != 0 {
            let count = c.i8()?;
            header.repeat_end = Some(u32::try_from(count).unwrap_or(0).max(2));
        }
        let mut alternate = None;
        if v.major < 5 && flags & 0x10 != 0 {
            alternate = Some(c.u8()?);
        }
        if flags & 0x20 != 0 {
            header.marker = Some(c.int_byte_string()?);
            c.skip(4)?; // colour
        }
        if flags & 0x40 != 0 {
            let fifths = i32::from(c.i8()?);
            let minor = c.u8()? != 0;
            if (fifths, minor) != current_key {
                if !headers.is_empty() {
                    lost.add("key signature changes");
                }
                current_key = (fifths, minor);
            }
            header.key = Some(current_key);
        }
        if v.major >= 5 {
            if flags & 0x03 != 0 {
                c.skip(4)?; // beam grouping
            }
            let raw = c.u8()?;
            alternate = (flags & 0x10 != 0).then_some(raw);
            c.skip(1)?; // triplet feel
        }
        header.alternate = alternate.map_or(0, |value| {
            if v.major >= 5 {
                u32::from(value)
            } else {
                alternate_mask(value, &headers)
            }
        });
        header.direction = song
            .directions
            .iter()
            .find(|(measure, _)| *measure == number)
            .map(|(_, name)| *name);
        headers.push(header);
    }
    Ok(headers)
}

/// GP3 and GP4 store the count of the ending; the mask excludes endings the
/// preceding bars of the same repeat already took.
fn alternate_mask(value: u8, earlier: &[MeasureHeader]) -> u32 {
    let mut existing = 0;
    for h in earlier.iter().rev() {
        if h.repeat_start {
            break;
        }
        existing |= h.alternate;
    }
    let all = (1u32 << u32::from(value).min(31)) - 1;
    all & !existing
}

/// A track header.
#[derive(Debug, Clone)]
pub(crate) struct TrackHeader {
    pub name: String,
    /// String pitches, highest string first, as the file stores them.
    pub tuning: Vec<i32>,
    pub percussion: bool,
    pub mute: bool,
    pub solo: bool,
    /// Zero-based mixer channel index (port * 16 + channel).
    pub channel: Option<usize>,
    pub capo: i32,
    pub color: (u8, u8, u8),
}

fn read_track(c: &mut Cursor, v: Version, number: usize, lost: &mut Losses) -> Result<TrackHeader> {
    if v.major >= 5 && (number == 1 || v.minor == 0) {
        c.skip(1)?;
    }
    let flags = c.u8()?;
    let name = c.byte_string(40)?;
    let strings = usize::try_from(c.i32()?)
        .ok()
        .filter(|n| (1..=7).contains(n) || *n == 0)
        .ok_or_else(|| Error::Malformed("track string count is out of range".into()))?;
    let mut tuning = Vec::new();
    for i in 0..7 {
        let pitch = c.i32()?;
        if i < strings {
            tuning.push(pitch);
        }
    }
    c.skip(4)?; // port
    let channel = c.i32()?;
    c.skip(4)?; // effects channel
    c.skip(4)?; // fret count
    let capo = c.i32()?;
    let color = (c.u8()?, c.u8()?, c.u8()?);
    c.skip(1)?;
    if v.major >= 5 {
        c.skip(2 + 1 + 1)?; // display flags, auto accentuation, bank
        c.skip(1 + 12 + 12)?; // humanize, reserved
        c.skip(4 + 4 + 4)?; // sound engine instrument
        c.skip(if v.minor == 0 { 3 } else { 4 })?;
        if v.minor > 0 {
            c.skip(4)?; // sound engine equaliser
            c.int_byte_string()?;
            c.int_byte_string()?;
        }
        lost.add("sound engine settings");
    }
    let channel = channel
        .checked_sub(1)
        .and_then(|i| usize::try_from(i).ok())
        .filter(|i| *i < 64);
    Ok(TrackHeader {
        name,
        tuning,
        percussion: flags & 0x01 != 0 || channel.is_some_and(|i| i % 16 == 9),
        mute: v.major >= 5 && flags & 0x20 != 0,
        solo: v.major >= 5 && flags & 0x10 != 0,
        channel,
        capo,
        color,
    })
}

/// Reads all track headers and the padding after them.
pub(crate) fn read_tracks(
    c: &mut Cursor,
    v: Version,
    song: &Song,
    lost: &mut Losses,
) -> Result<Vec<TrackHeader>> {
    let mut tracks = Vec::with_capacity(song.track_count);
    for number in 1..=song.track_count {
        tracks.push(read_track(c, v, number, lost)?);
    }
    if v.major >= 5 {
        c.skip(if v.minor == 0 { 2 } else { 1 })?;
    }
    Ok(tracks)
}

#[cfg(test)]
#[path = "header_test.rs"]
mod tests;
