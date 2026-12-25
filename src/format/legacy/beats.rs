//! The measures of a GP3/GP4/GP5 file: beats, notes and their effects.

use std::collections::HashSet;

use super::cursor::Cursor;
use super::header::{MeasureHeader, Song, TrackHeader, Version};
use super::Losses;
use crate::error::{Error, Result};
use crate::model::*;

/// Everything read from the measure section.
pub(crate) struct Measures {
    /// `bars[track][measure]`, without ids assigned.
    pub bars: Vec<Vec<Bar>>,
    /// `(measure, quarter-note tempo)` from mixer changes inside bars.
    pub tempo_changes: Vec<(usize, f64)>,
}

#[derive(Default)]
struct Ids {
    note: u32,
    beat: u32,
    voice: u32,
}

/// What a track remembers from beat to beat.
struct TrackState {
    /// Last fret per string, highest string first, for tied notes.
    last_fret: Vec<i32>,
    /// The previous note on each string, so a tie can mark its origin.
    last_id: Vec<Option<u32>>,
    /// A hammer-on or pull-off started on the string and awaits its target.
    hammer: Vec<bool>,
    dynamic: u8,
}

/// Effects of a beat that apply to each of its notes.
#[derive(Default)]
struct BeatFx {
    vibrato: bool,
    tapping: bool,
    harmonic: Option<HarmonicKind>,
    pick_stroke: Option<PickStroke>,
}

struct Reader<'a, 'b> {
    c: &'a mut Cursor<'b>,
    v: Version,
    lost: &'a mut Losses,
    ids: Ids,
    tempo_changes: Vec<(usize, f64)>,
    /// Notes that continue a tie, and notes that start one.
    tie_destinations: HashSet<u32>,
    tie_origins: HashSet<u32>,
    hammer_destinations: HashSet<u32>,
}

/// Reads every measure of every track.
pub(crate) fn read_measures(
    c: &mut Cursor,
    v: Version,
    song: &Song,
    headers: &[MeasureHeader],
    tracks: &[TrackHeader],
    lost: &mut Losses,
) -> Result<Measures> {
    let mut r = Reader {
        c,
        v,
        lost,
        ids: Ids::default(),
        tempo_changes: Vec::new(),
        tie_destinations: HashSet::new(),
        tie_origins: HashSet::new(),
        hammer_destinations: HashSet::new(),
    };
    let mut states: Vec<TrackState> = tracks
        .iter()
        .map(|t| TrackState {
            last_fret: vec![0; t.tuning.len()],
            last_id: vec![None; t.tuning.len()],
            hammer: vec![false; t.tuning.len()],
            dynamic: 6,
        })
        .collect();
    let mut bars: Vec<Vec<Bar>> = tracks.iter().map(|_| Vec::new()).collect();
    for measure in 0..song.measure_count.min(headers.len()) {
        for (t, track) in tracks.iter().enumerate() {
            let voices = if v.major >= 5 { 2 } else { 1 };
            let mut bar = Bar {
                origin: None,
                extended_properties: Vec::new(),
                id: 0,
                clef: None,
                voices: Vec::new(),
            };
            for voice in 0..voices {
                let beats = r.voice(&mut states[t], track, measure, voice)?;
                if voice == 0 || !beats.is_empty() {
                    let id = r.ids.voice;
                    r.ids.voice += 1;
                    bar.voices.push(Voice { id, beats });
                }
            }
            if v.major >= 5 && r.c.remaining() > 0 {
                r.c.skip(1)?; // line break; 5.10 files omit the very last one
            }
            bars[t].push(bar);
        }
    }
    let (origins, destinations, hammers) =
        (r.tie_origins, r.tie_destinations, r.hammer_destinations);
    for note in bars
        .iter_mut()
        .flatten()
        .flat_map(|b| &mut b.voices)
        .flat_map(|v| &mut v.beats)
        .flat_map(|b| &mut b.notes)
    {
        if origins.contains(&note.id) {
            note.techniques.push(Technique::TieOrigin);
        }
        if destinations.contains(&note.id) {
            note.techniques.push(Technique::TieDestination);
        }
        if hammers.contains(&note.id) {
            note.techniques.push(Technique::HammerDestination);
        }
    }
    Ok(Measures {
        bars,
        tempo_changes: r.tempo_changes,
    })
}

impl Reader<'_, '_> {
    fn voice(
        &mut self,
        ts: &mut TrackState,
        track: &TrackHeader,
        measure: usize,
        voice: usize,
    ) -> Result<Vec<Beat>> {
        let count = self.c.count("beat")?;
        let mut beats = Vec::new();
        for _ in 0..count {
            if let Some(beat) = self.beat(ts, track, measure, voice)? {
                beats.push(beat);
            }
        }
        Ok(beats)
    }

    fn beat(
        &mut self,
        ts: &mut TrackState,
        track: &TrackHeader,
        measure: usize,
        voice: usize,
    ) -> Result<Option<Beat>> {
        let flags = self.c.u8()?;
        let status = if flags & 0x40 != 0 { self.c.u8()? } else { 1 };
        let rhythm = self.duration(flags)?;
        if flags & 0x02 != 0 {
            self.chord()?;
            self.lost.add("chord diagrams");
        }
        if flags & 0x04 != 0 {
            self.c.int_byte_string()?;
            self.lost.add("beat text");
        }
        let mut fx = BeatFx::default();
        if flags & 0x08 != 0 {
            self.beat_effects(&mut fx)?;
        }
        if flags & 0x10 != 0 {
            self.mix_table(measure)?;
        }
        let notes = self.notes(ts, track, &fx)?;
        if self.v.major >= 5 {
            let extra = self.c.i16()?;
            if extra & 0x0800 != 0 {
                self.c.skip(1)?;
            }
        }
        // An "empty" beat is a placeholder; in the first voice it still takes time.
        if status == 0 && voice > 0 {
            return Ok(None);
        }
        let id = self.ids.beat;
        self.ids.beat += 1;
        let notes = if status == 1 { notes } else { Vec::new() };
        Ok(Some(Beat {
            origin: None,
            extended_properties: Vec::new(),
            id,
            rhythm,
            notes,
            dynamic: dynamic_name(ts.dynamic),
            pick_stroke: fx.pick_stroke,
            chord_diagram: None,
        }))
    }

    fn duration(&mut self, flags: u8) -> Result<Rhythm> {
        let value = match self.c.i8()? {
            -2 => NoteValue::Whole,
            -1 => NoteValue::Half,
            0 => NoteValue::Quarter,
            1 => NoteValue::Eighth,
            2 => NoteValue::Sixteenth,
            3 => NoteValue::ThirtySecond,
            4 => NoteValue::SixtyFourth,
            other => return Err(Error::Malformed(format!("unknown note value {other}"))),
        };
        let tuplet = if flags & 0x20 != 0 {
            match self.c.i32()? {
                3 => Some((3, 2)),
                5 => Some((5, 4)),
                6 => Some((6, 4)),
                7 => Some((7, 4)),
                9 => Some((9, 8)),
                10 => Some((10, 8)),
                11 => Some((11, 8)),
                12 => Some((12, 8)),
                13 => Some((13, 8)),
                _ => {
                    self.lost.add("tuplets other than 3, 5, 6, 7 and 9 to 13");
                    None
                }
            }
        } else {
            None
        };
        Ok(Rhythm {
            value,
            dots: u8::from(flags & 0x01 != 0),
            tuplet,
        })
    }

    /// Reads and discards a chord diagram.
    fn chord(&mut self) -> Result<()> {
        if self.v.major >= 5 {
            // header, name, frets and fingering have one fixed size
            return self.c.skip(17 + 22 + 4 + 4 + 28 + 32);
        }
        if self.c.bool()? {
            return self.c.skip(16 + 22 + 4 + 4 + 28 + 32);
        }
        self.c.int_byte_string()?;
        if self.c.i32()? != 0 {
            self.c.skip(6 * 4)?;
        }
        Ok(())
    }

    fn beat_effects(&mut self, fx: &mut BeatFx) -> Result<()> {
        let flags = self.c.u8()?;
        let flags2 = if self.v.major >= 4 { self.c.u8()? } else { 0 };
        fx.vibrato = flags & 0x03 != 0;
        if flags & 0x10 != 0 {
            self.lost.add("fade in");
        }
        if self.v.major == 3 {
            if flags & 0x20 != 0 {
                let kind = self.c.u8()?;
                self.c.skip(4)?;
                match kind {
                    0 => self.lost.add("tremolo bar"),
                    1 => fx.tapping = true,
                    _ => self.lost.add("slap and pop"),
                }
            }
            if flags & 0x40 != 0 {
                self.c.skip(2)?;
                self.lost.add("strokes");
            }
            if flags & 0x04 != 0 {
                fx.harmonic = Some(HarmonicKind::Natural);
            }
            if flags & 0x08 != 0 {
                fx.harmonic = Some(HarmonicKind::Artificial);
            }
            return Ok(());
        }
        if flags & 0x20 != 0 {
            match self.c.i8()? {
                1 => fx.tapping = true,
                _ => self.lost.add("slap and pop"),
            }
        }
        if flags2 & 0x04 != 0 {
            self.bend()?;
            self.lost.add("tremolo bar");
        }
        if flags & 0x40 != 0 {
            self.c.skip(2)?;
            self.lost.add("strokes");
        }
        if flags2 & 0x02 != 0 {
            // The direction byte: 1 is an upstroke, 2 a downstroke.
            match self.c.i8()? {
                1 => fx.pick_stroke = Some(PickStroke::Up),
                2 => fx.pick_stroke = Some(PickStroke::Down),
                0 => {}
                _ => self.lost.add("pick strokes"),
            }
        }
        Ok(())
    }

    /// Reads a bend curve and returns its points as `(position, value)`.
    fn bend(&mut self) -> Result<Vec<(i32, i32)>> {
        self.c.skip(1 + 4)?; // kind, peak value
        let n = self.c.count("bend point")?;
        let mut points = Vec::with_capacity(n);
        for _ in 0..n {
            let position = self.c.i32()?;
            let value = self.c.i32()?;
            self.c.skip(1)?; // vibrato
            points.push((position, value));
        }
        Ok(points)
    }

    fn mix_table(&mut self, measure: usize) -> Result<()> {
        let c = &mut *self.c;
        c.skip(1)?; // instrument
        if self.v.major >= 5 {
            c.skip(16)?;
        }
        let mut changes = [0i8; 6]; // volume, balance, chorus, reverb, phaser, tremolo
        for change in &mut changes {
            *change = c.i8()?;
        }
        if self.v.major >= 5 {
            c.int_byte_string()?; // tempo name
        }
        let tempo = c.i32()?;
        for change in changes {
            if change >= 0 {
                c.skip(1)?;
            }
        }
        if tempo >= 0 {
            c.skip(1)?;
            if self.v.major >= 5 && self.v.minor > 0 {
                c.skip(1)?;
            }
            self.tempo_changes.push((measure, f64::from(tempo)));
        }
        if self.v.major == 4 {
            c.skip(1)?; // applies-to-all-tracks flags
        }
        if self.v.major >= 5 {
            c.skip(2)?; // applies-to-all-tracks flags, wah
            if self.v.minor > 0 {
                c.int_byte_string()?;
                c.int_byte_string()?;
            }
        }
        if changes.iter().any(|c| *c >= 0) {
            self.lost.add("mixer changes inside bars");
        }
        Ok(())
    }

    fn notes(
        &mut self,
        ts: &mut TrackState,
        track: &TrackHeader,
        fx: &BeatFx,
    ) -> Result<Vec<Note>> {
        let flags = self.c.u8()?;
        let strings = track.tuning.len();
        let mut notes = Vec::new();
        for i in 0..strings.min(7) {
            if flags & (0x80 >> (i + 1)) != 0 {
                notes.push(self.note(ts, track, i, fx)?);
            }
        }
        Ok(notes)
    }

    /// Reads one note on file string `i` (0 is the highest string).
    fn note(
        &mut self,
        ts: &mut TrackState,
        track: &TrackHeader,
        i: usize,
        fx: &BeatFx,
    ) -> Result<Note> {
        let flags = self.c.u8()?;
        let mut techniques = Vec::new();
        if flags & 0x02 != 0 {
            techniques.push(Technique::HeavyAccent);
        }
        if flags & 0x40 != 0 {
            techniques.push(Technique::Accent);
        }
        if flags & 0x04 != 0 {
            techniques.push(Technique::Ghost);
        }
        let kind = if flags & 0x20 != 0 { self.c.u8()? } else { 1 };
        if self.v.major < 5 && flags & 0x01 != 0 {
            self.c.skip(2)?;
        }
        if flags & 0x10 != 0 {
            ts.dynamic = u8::try_from(self.c.i8()?).unwrap_or(6).clamp(1, 8);
        }
        let mut fret = 0;
        if flags & 0x20 != 0 {
            fret = i32::from(self.c.i8()?).clamp(0, 99);
        }
        if flags & 0x80 != 0 {
            self.c.skip(2)?;
            self.lost.add("fingering");
        }
        if self.v.major >= 5 {
            if flags & 0x01 != 0 {
                self.c.skip(8)?;
            }
            self.c.skip(1)?;
        }
        let id = self.ids.note;
        self.ids.note += 1;
        let mut hammer = false;
        if flags & 0x08 != 0 {
            hammer = self.note_effects(&mut techniques)?;
        }
        match kind {
            2 => {
                fret = ts.last_fret[i];
                self.tie_destinations.insert(id);
                if let Some(origin) = ts.last_id[i] {
                    self.tie_origins.insert(origin);
                }
            }
            3 => techniques.push(Technique::Dead),
            _ => {}
        }
        if fx.vibrato {
            techniques.push(Technique::Vibrato);
        }
        if fx.tapping {
            techniques.push(Technique::Tapped);
        }
        if let Some(kind) = fx.harmonic {
            techniques.push(Technique::Harmonic { kind, fret: None });
        }
        if kind != 2 && ts.hammer[i] {
            self.hammer_destinations.insert(id);
        }
        ts.hammer[i] = hammer;
        if hammer {
            techniques.push(Technique::HammerOrigin);
        }
        ts.last_fret[i] = fret;
        ts.last_id[i] = Some(id);
        Ok(self.make_note(id, track, i, fret, techniques))
    }

    fn make_note(
        &mut self,
        id: u32,
        track: &TrackHeader,
        i: usize,
        fret: i32,
        techniques: Vec<Technique>,
    ) -> Note {
        if track.percussion {
            return Note {
                origin: None,
                id,
                midi: Some(fret),
                string: None,
                fret: None,
                articulation: Some(fret),
                techniques,
            };
        }
        let strings = track.tuning.len();
        Note {
            origin: None,
            id,
            midi: Some(
                track.tuning[i]
                    .saturating_add(track.capo)
                    .saturating_add(fret),
            ),
            string: u32::try_from(strings - 1 - i).ok(),
            fret: Some(fret),
            articulation: None,
            techniques,
        }
    }

    /// Reads note effects; returns whether a hammer-on or pull-off starts here.
    fn note_effects(&mut self, techniques: &mut Vec<Technique>) -> Result<bool> {
        let flags = self.c.u8()?;
        let flags2 = if self.v.major >= 4 { self.c.u8()? } else { 0 };
        let hammer = flags & 0x02 != 0;
        if flags & 0x08 != 0 {
            techniques.push(Technique::LetRing);
        }
        if flags & 0x01 != 0 {
            let points = self.bend()?;
            techniques.push(bend_technique(&points));
        }
        if flags & 0x10 != 0 {
            self.c.skip(if self.v.major >= 5 { 5 } else { 4 })?;
            self.lost.add("grace notes");
        }
        if self.v.major == 3 {
            if flags & 0x04 != 0 {
                techniques.push(Technique::Slide { flags: 1 });
            }
            return Ok(hammer);
        }
        if flags2 & 0x01 != 0 {
            techniques.push(Technique::Staccato);
        }
        if flags2 & 0x02 != 0 {
            techniques.push(Technique::PalmMute);
        }
        if flags2 & 0x04 != 0 {
            self.c.skip(1)?;
            self.lost.add("tremolo picking");
        }
        if flags2 & 0x08 != 0 {
            let slide = self.c.i8()?;
            let bits = if self.v.major >= 5 {
                u32::from(slide as u8)
            } else {
                1u32 << u32::from(slide.clamp(1, 8) as u8 - 1)
            };
            techniques.push(Technique::Slide { flags: bits });
        }
        if flags2 & 0x10 != 0 {
            let kind = self.harmonic()?;
            techniques.push(Technique::Harmonic { kind, fret: None });
        }
        if flags2 & 0x20 != 0 {
            self.c.skip(2)?;
            self.lost.add("trills");
        }
        if flags2 & 0x40 != 0 {
            techniques.push(Technique::Vibrato);
        }
        Ok(hammer)
    }

    fn harmonic(&mut self) -> Result<HarmonicKind> {
        let kind = self.c.i8()?;
        if self.v.major >= 5 {
            return Ok(match kind {
                2 => {
                    self.c.skip(3)?;
                    HarmonicKind::Artificial
                }
                3 => {
                    self.c.skip(1)?;
                    HarmonicKind::Tap
                }
                4 => HarmonicKind::Pinch,
                5 => HarmonicKind::Semi,
                _ => HarmonicKind::Natural,
            });
        }
        Ok(match kind {
            3 => HarmonicKind::Tap,
            4 => HarmonicKind::Pinch,
            5 => HarmonicKind::Semi,
            15 | 17 | 22 => HarmonicKind::Artificial,
            _ => HarmonicKind::Natural,
        })
    }
}

fn dynamic_name(level: u8) -> Option<String> {
    ["PPP", "PP", "P", "MP", "MF", "F", "FF", "FFF"]
        .get(usize::from(level).checked_sub(1)?)
        .map(|s| (*s).to_string())
}

/// Reduces a legacy bend curve to the model's three points.
fn bend_technique(points: &[(i32, i32)]) -> Technique {
    let value = |p: Option<&(i32, i32)>| p.map_or(0, |p| p.1);
    let middle = points
        .iter()
        .skip(1)
        .take(points.len().saturating_sub(2))
        .map(|p| p.1)
        .max()
        .unwrap_or_else(|| value(points.last()));
    Technique::Bend {
        origin: value(points.first()),
        middle,
        dest: value(points.last()),
    }
}

#[cfg(test)]
#[path = "beats_test.rs"]
mod tests;
