//! A tablature document built from a MIDI transcription.
//!
//! [`import`] reads a standard MIDI file (format 0 or 1) with one track per
//! instrument and builds a [`Document`] that the Guitar Pro writer can save:
//!
//! - Every time-signature change is kept, so the bars are the MIDI bars. A
//!   change that does not fall on a barline is an error.
//! - The tempo map is kept at bar resolution: each bar gets the tempo that
//!   gives it the length in seconds it has in the MIDI file, so a tempo that
//!   changes inside a bar (a beat-tracked map) still keeps every bar in place.
//! - Note starts and ends are quantized to the grid. With several grids
//!   (`[16, 12]`), each quarter-note span of each track takes the grid that fits
//!   its note starts best. Notes are written with the closest rhythms that grid
//!   allows, tied across barlines, with rests where nothing sounds.
//! - Notes that start together form one beat; a note still sounding when the
//!   next beat starts is cut there, so each track is a single voice. A beat
//!   lasts as long as its longest note.
//! - Guitar and bass notes get a string and fret each (see `fingering`); a note
//!   the tuning cannot reach is an error naming the bar.
//! - Drum notes keep their General MIDI pitch as the articulation.
//! - A chord that cannot be played with one note per string is an error;
//!   [`import_dropping`] takes notes out of it instead and says which.
//! - [`Options::keyswitches`] turns chosen pitches into techniques such as palm
//!   mute; MIDI has no mark of its own for them.
//! - Velocities become dynamic marks, ghost notes and accents, at the levels the
//!   MIDI writer strikes them with; they are rounded to those levels. A track at
//!   velocity 100 gets no marks.

use crate::error::{Error, Result};
use crate::model::{Document, MasterBar, Technique, Track};
use std::collections::BTreeMap;

#[path = "midi_import/dynamics.rs"]
mod dynamics;
#[path = "midi_import/fingering.rs"]
mod fingering;
#[path = "midi_import/smf.rs"]
mod smf;

use smf::{RawNote, Smf};

/// Output ticks in a whole note.
const WHOLE: u64 = 1920;
/// The grids [`Options::grids`] accepts.
const GRIDS: [u32; 8] = [4, 8, 12, 16, 24, 32, 48, 64];
/// The most bars an import builds.
const MAX_BARS: u64 = 10_000;

/// The kind of instrument a track is written for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Instrument {
    /// A fretted guitar: notes get a string and a fret.
    Guitar,
    /// A fretted bass: notes get a string and a fret.
    Bass,
    /// A drum kit: notes keep their General MIDI drum pitch.
    Drums,
}

/// Which MIDI track a [`TrackSpec`] reads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Source {
    /// The track chunk at this zero-based index, counting every `MTrk` chunk.
    Index(usize),
    /// The first track chunk with this track name.
    Name(String),
}

/// One output track and where its notes come from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackSpec {
    /// The MIDI track to read.
    pub source: Source,
    /// Name of the written track.
    pub name: String,
    /// What the track is played on.
    pub instrument: Instrument,
    /// Open-string MIDI pitches, lowest string first. Ignored for drums.
    pub tuning: Vec<i32>,
}

/// What [`import`] builds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Options {
    /// The written tracks, in order.
    pub tracks: Vec<TrackSpec>,
    /// Allowed grids as divisions of a whole note: `16` for sixteenths, `12`
    /// for eighth-note triplets. Each must be 4, 8, 12, 16, 24, 32, 48 or 64.
    pub grids: Vec<u32>,
    /// Keyswitch pitches of guitar and bass tracks. Such a note is not written:
    /// its technique (`None` for a plain sustain) holds for the notes of its
    /// track from there to the next keyswitch.
    pub keyswitches: BTreeMap<u8, Option<Technique>>,
}

/// Notes [`import_dropping`] left out of one chord.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dropped {
    /// Name of the written track.
    pub track: String,
    /// One-based bar.
    pub bar: usize,
    /// MIDI pitches left out.
    pub notes: Vec<i32>,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            tracks: Vec::new(),
            grids: vec![16],
            keyswitches: BTreeMap::new(),
        }
    }
}

fn invalid(message: String) -> Error {
    Error::Malformed(message)
}

/// Builds a document from the MIDI file `bytes`.
///
/// # Errors
///
/// [`Error::Malformed`] when the file is not a format 0 or 1 MIDI file, an
/// option is invalid, a track is not found, a time signature changes inside a
/// bar, or a note is outside the instrument's range (the message names the
/// track and the one-based bar). [`Error::LimitExceeded`] past 10 000 bars.
pub fn import(bytes: &[u8], options: &Options) -> Result<Document> {
    build(bytes, options, None)
}

/// [`import`], but a chord that cannot be played with one note per string
/// loses notes instead of failing the import: from the lowest note up, each one
/// that no longer fits is left out. Also returns what was left out. A note outside the tuning's range is still an error.
///
/// # Errors
///
/// As [`import`], except for unplayable chords.
pub fn import_dropping(bytes: &[u8], options: &Options) -> Result<(Document, Vec<Dropped>)> {
    let mut dropped = Vec::new();
    let document = build(bytes, options, Some(&mut dropped))?;
    Ok((document, dropped))
}

fn build(
    bytes: &[u8],
    options: &Options,
    mut dropped: Option<&mut Vec<Dropped>>,
) -> Result<Document> {
    let smf = smf::parse(bytes)?;
    let steps = grid_steps(&options.grids)?;
    if options.tracks.is_empty() {
        return Err(invalid("no track to import".into()));
    }
    for spec in &options.tracks {
        if spec.instrument != Instrument::Drums
            && spec.tuning.iter().any(|pitch| !(0..=127).contains(pitch))
        {
            return Err(invalid(format!(
                "track {:?}: tuning {:?} is outside MIDI pitches 0 to 127",
                spec.name, spec.tuning
            )));
        }
    }
    let sources = options
        .tracks
        .iter()
        .map(|spec| resolve(&smf, spec))
        .collect::<Result<Vec<_>>>()?;
    let last = sources
        .iter()
        .flat_map(|notes| notes.iter().map(|note| note.end))
        .fold(0.0, f64::max);
    let mut layout = Layout::new(&smf, last)?;
    let mut parts = Vec::new();
    let none = BTreeMap::new();
    for (spec, notes) in options.tracks.iter().zip(&sources) {
        let keyswitches = if spec.instrument == Instrument::Drums {
            &none
        } else {
            &options.keyswitches
        };
        let mut part = Part::quantize(&layout, &steps, notes, keyswitches);
        if let Some(dropped) = dropped.as_deref_mut() {
            dropped.extend(part.drop_unplayable(&layout, spec));
        }
        parts.push(part);
    }
    let end = parts.iter().map(|part| part.end()).max().unwrap_or(0);
    layout.trim(end);
    let mut ids = Ids::default();
    let mut document = Document {
        donors: Vec::new(),
        title: String::new(),
        artist: String::new(),
        tracks: Vec::new(),
        master_bars: layout
            .bars
            .iter()
            .enumerate()
            .map(|(index, (_, time))| MasterBar {
                origin: None,
                extended_properties: Vec::new(),
                index,
                time: *time,
                section: None,
                double_bar: false,
                bar_ids: Vec::new(),
                repeat_start: false,
                repeat_end: None,
                alternate_ending: 0,
                direction: None,
                key: None,
            })
            .collect(),
        bars: Vec::new(),
        tempo_map: layout.tempo_map(&smf),
        key: None,
        automations: Vec::new(),
        stylesheet: None,
        extra_staves: Default::default(),
        lyrics: Default::default(),
        source: None,
    };
    for (index, (spec, part)) in options.tracks.iter().zip(&parts).enumerate() {
        let bars = part.bars(&layout, spec, &mut ids)?;
        for (bar_index, bar) in bars.into_iter().enumerate() {
            document.master_bars[bar_index].bar_ids.push(bar.id as i32);
            document.bars.push(bar);
        }
        document.tracks.push(track(index, spec));
    }
    Ok(document)
}

fn grid_steps(grids: &[u32]) -> Result<Vec<u64>> {
    if grids.is_empty() {
        return Err(invalid("no grid given".into()));
    }
    grids
        .iter()
        .map(|&grid| {
            // Grids whose step the written rhythms can always fill.
            if !GRIDS.contains(&grid) {
                Err(invalid(format!(
                    "grid {grid} is not one of 4, 8, 12, 16, 24, 32, 48, 64"
                )))
            } else {
                Ok(WHOLE / u64::from(grid))
            }
        })
        .collect()
}

fn resolve<'a>(smf: &'a Smf, spec: &TrackSpec) -> Result<&'a [RawNote]> {
    let found = match &spec.source {
        Source::Index(index) => smf.tracks.get(*index),
        Source::Name(name) => smf
            .tracks
            .iter()
            .find(|track| track.name.as_deref() == Some(name.as_str())),
    };
    let names = smf
        .tracks
        .iter()
        .enumerate()
        .map(|(index, track)| format!("{} {:?}", index + 1, track.name.as_deref().unwrap_or("")))
        .collect::<Vec<_>>()
        .join(", ");
    match found {
        Some(track) => Ok(&track.notes),
        None => Err(invalid(format!(
            "no MIDI track {:?} for {:?}; the file has, numbered from 1 (Source::Index is the number minus 1): {names}",
            spec.source, spec.name
        ))),
    }
}

fn track(index: usize, spec: &TrackSpec) -> Track {
    let drums = spec.instrument == Instrument::Drums;
    Track {
        origin: None,
        id: index as u32,
        name: spec.name.clone(),
        color: None,
        tuning: if drums {
            Vec::new()
        } else {
            spec.tuning.clone()
        },
        midi_program: (spec.instrument == Instrument::Bass).then_some(33),
        midi_channel: drums.then_some(9),
        pan: None,
        volume: None,
        mute: false,
        solo: false,
        percussion_articulations: Vec::new(),
        generator_metadata: None,
        capo: 0,
    }
}

#[derive(Default)]
struct Ids {
    note: u32,
    beat: u32,
    bar: u32,
}

impl Ids {
    fn next(counter: &mut u32) -> u32 {
        *counter += 1;
        *counter - 1
    }
}

#[path = "midi_import/layout.rs"]
mod layout;
use layout::Layout;

#[path = "midi_import/part.rs"]
mod part;
use part::Part;

#[cfg(test)]
#[path = "midi_import_test.rs"]
mod tests;
