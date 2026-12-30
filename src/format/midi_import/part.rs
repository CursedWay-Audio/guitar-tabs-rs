//! One track's notes: quantized, grouped into beats and written into bars.

use super::dynamics;
use super::fingering::{finger, playable, MAX_FRET};
use super::layout::Layout;
use super::smf::RawNote;
use super::{invalid, Dropped, Ids, Instrument, TrackSpec, WHOLE};
use crate::error::Result;
use crate::model::{Bar, Beat, Note, NoteValue, Rhythm, Technique, Voice};
use crate::pitch::names::note_name;
use std::collections::BTreeMap;

/// Notes struck together, quantized: they sound from `start` to `end`.
#[derive(Debug, Clone, PartialEq)]
struct Chord {
    start: u64,
    end: u64,
    pitches: Vec<i32>,
    /// The velocity of every pitch.
    velocities: Vec<u8>,
    /// What the keyswitch in force at `start` asks for.
    technique: Option<Technique>,
}

/// A track's quantized notes with the grid each quarter-note span uses.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Part {
    chords: Vec<Chord>,
    /// (start, length, grid step) of every span.
    spans: Vec<(u64, u64, u64)>,
}

fn gcd(a: u64, b: u64) -> u64 {
    if b == 0 {
        a
    } else {
        gcd(b, a % b)
    }
}

fn span_of<T>(spans: &[(u64, u64, T)], position: f64) -> usize {
    spans
        .partition_point(|(start, ..)| *start as f64 <= position)
        .saturating_sub(1)
}

fn snap(start: u64, len: u64, step: u64, position: f64) -> u64 {
    let steps = ((position - start as f64) / step as f64).round().max(0.0) as u64;
    (start + steps * step).min(start + len)
}

impl Part {
    /// Quantizes `notes` onto `layout`: each span takes the step from `steps`
    /// that its note starts fit best, the first on a tie. A note on a pitch in
    /// `keyswitches` is not written: it sets the technique of the chords from its
    /// grid point to the next keyswitch.
    pub fn quantize(
        layout: &Layout,
        steps: &[u64],
        notes: &[RawNote],
        keyswitches: &BTreeMap<u8, Option<Technique>>,
    ) -> Self {
        let (switches, notes): (Vec<&RawNote>, Vec<&RawNote>) = notes
            .iter()
            .partition(|note| keyswitches.contains_key(&note.pitch));
        let mut spans: Vec<(u64, u64, Vec<f64>)> = layout
            .spans()
            .into_iter()
            .map(|(start, len)| (start, len, Vec::new()))
            .collect();
        for note in &notes {
            let index = span_of(&spans, note.start);
            spans[index].2.push(note.start);
        }
        let spans: Vec<(u64, u64, u64)> = spans
            .into_iter()
            .map(|(start, len, onsets)| {
                let fitting: Vec<u64> = steps
                    .iter()
                    .copied()
                    .filter(|step| len % step == 0)
                    .collect();
                // A short final span no grid divides falls back to their common step.
                let step = if fitting.is_empty() {
                    gcd(steps[0], len)
                } else {
                    let error = |step: u64| -> f64 {
                        onsets
                            .iter()
                            .map(|at| (at - snap(start, len, step, *at) as f64).abs())
                            .sum()
                    };
                    fitting
                        .iter()
                        .copied()
                        .fold((f64::INFINITY, fitting[0]), |best, step| {
                            let error = error(step);
                            if error < best.0 - 1e-9 {
                                (error, step)
                            } else {
                                best
                            }
                        })
                        .1
                };
                (start, len, step)
            })
            .collect();
        let quantize = |position: f64| {
            let (start, len, step) = spans[span_of(&spans, position)];
            snap(start, len, step, position)
        };
        let mut chords: BTreeMap<u64, (u64, BTreeMap<i32, u8>)> = BTreeMap::new();
        for note in &notes {
            let start = quantize(note.start);
            if start >= layout.end {
                continue;
            }
            let (_, _, step) = spans[span_of(&spans, start as f64)];
            let end = quantize(note.end).max(start + step).min(layout.end);
            let chord = chords.entry(start).or_insert((end, BTreeMap::new()));
            chord.0 = chord.0.max(end);
            let velocity = chord.1.entry(i32::from(note.pitch)).or_default();
            *velocity = (*velocity).max(note.velocity);
        }
        // Stable: of two keyswitches on one grid point the later one holds.
        let mut switches: Vec<(u64, f64, u8)> = switches
            .iter()
            .map(|note| (quantize(note.start), note.start, note.pitch))
            .collect();
        switches.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
        let starts: Vec<u64> = chords.keys().copied().collect();
        let chords = chords
            .into_iter()
            .enumerate()
            .map(|(index, (start, (end, notes)))| {
                let (pitches, velocities) = notes.into_iter().unzip();
                // One voice: a chord stops where the next one starts.
                let end = starts.get(index + 1).map_or(end, |next| end.min(*next));
                let held = switches.partition_point(|(at, ..)| *at <= start);
                let technique = switches[..held]
                    .last()
                    .and_then(|(.., pitch)| keyswitches[pitch]);
                Chord {
                    start,
                    end,
                    pitches,
                    velocities,
                    technique,
                }
            })
            .collect();
        Self { chords, spans }
    }

    /// Takes notes out of every chord that cannot be struck with one note per
    /// string, keeping them from the lowest up while they fit, and says which. A note outside the tuning's
    /// range stays an error of [`Part::bars`].
    pub fn drop_unplayable(&mut self, layout: &Layout, spec: &TrackSpec) -> Vec<Dropped> {
        let tuning = &spec.tuning;
        let (Some(&low), Some(&high)) = (tuning.iter().min(), tuning.iter().max()) else {
            return Vec::new();
        };
        let mut dropped = Vec::new();
        for chord in &mut self.chords {
            let in_range = |pitch: &i32| (low..=high + MAX_FRET).contains(pitch);
            if spec.instrument == Instrument::Drums
                || !chord.pitches.iter().all(in_range)
                || playable(&chord.pitches, tuning)
            {
                continue;
            }
            // shortcut: greedy from the lowest note, not the largest playable
            // subset; search subsets if it drops more than a player would.
            let mut kept = Vec::new();
            let mut velocities = Vec::new();
            let mut lost = Vec::new();
            for (&pitch, &velocity) in chord.pitches.iter().zip(&chord.velocities) {
                kept.push(pitch);
                if playable(&kept, tuning) {
                    velocities.push(velocity);
                } else {
                    kept.pop();
                    lost.push(pitch);
                }
            }
            chord.pitches = kept;
            chord.velocities = velocities;
            dropped.push(Dropped {
                track: spec.name.clone(),
                bar: layout.bar_of(chord.start) + 1,
                notes: lost,
            });
        }
        dropped
    }

    /// Where the last note ends.
    pub fn end(&self) -> u64 {
        self.chords.last().map_or(0, |chord| chord.end)
    }

    /// The written bars of this part, one per bar of `layout`.
    pub fn bars(&self, layout: &Layout, spec: &TrackSpec, ids: &mut Ids) -> Result<Vec<Bar>> {
        let notes = self.notes(layout, spec)?;
        let mut beats: Vec<Vec<Beat>> = vec![Vec::new(); layout.bars.len()];
        let mut cursor = 0;
        let velocities: Vec<&[u8]> = self
            .chords
            .iter()
            .map(|chord| chord.velocities.as_slice())
            .collect();
        for ((chord, mut notes), strike) in self
            .chords
            .iter()
            .zip(notes)
            .zip(dynamics::plan(&velocities))
        {
            self.fill(
                layout,
                spec,
                ids,
                &mut beats,
                cursor,
                chord.start,
                &[],
                None,
            )?;
            for (note, mark) in notes.iter_mut().zip(strike.marks) {
                note.techniques.extend(mark);
                note.techniques.extend(chord.technique);
            }
            self.fill(
                layout,
                spec,
                ids,
                &mut beats,
                chord.start,
                chord.end,
                &notes,
                strike.dynamic,
            )?;
            cursor = chord.end;
        }
        self.fill(layout, spec, ids, &mut beats, cursor, layout.end, &[], None)?;
        let clef = match spec.instrument {
            Instrument::Guitar => "G2",
            Instrument::Bass => "F4",
            Instrument::Drums => "Neutral",
        };
        Ok(beats
            .into_iter()
            .map(|beats| {
                let id = Ids::next(&mut ids.bar);
                Bar {
                    origin: None,
                    extended_properties: Vec::new(),
                    id,
                    clef: Some(clef.into()),
                    voices: vec![Voice { id, beats }],
                }
            })
            .collect())
    }

    /// The notes of every chord: string and fret for a fretted instrument,
    /// the drum pitch as articulation for drums. Ids are set when written.
    fn notes(&self, layout: &Layout, spec: &TrackSpec) -> Result<Vec<Vec<Note>>> {
        let note = |midi: i32| Note {
            origin: None,
            id: 0,
            midi: Some(midi),
            string: None,
            fret: None,
            articulation: None,
            techniques: Vec::new(),
        };
        if spec.instrument == Instrument::Drums {
            if let Some(chord) = self.chords.iter().find(|chord| {
                chord
                    .pitches
                    .iter()
                    .any(|pitch| crate::percussion::midi_note(*pitch).is_none())
            }) {
                return Err(invalid(format!(
                    "track {:?}, bar {}: drum pitches {:?} include one outside General MIDI 35 to 81",
                    spec.name,
                    layout.bar_of(chord.start) + 1,
                    chord.pitches
                )));
            }
            return Ok(self
                .chords
                .iter()
                .map(|chord| {
                    chord
                        .pitches
                        .iter()
                        .map(|&pitch| Note {
                            articulation: Some(pitch),
                            ..note(pitch)
                        })
                        .collect()
                })
                .collect());
        }
        let tuning = &spec.tuning;
        let (Some(&low), Some(&high)) = (tuning.iter().min(), tuning.iter().max()) else {
            return Err(invalid(format!("track {:?} has no tuning", spec.name)));
        };
        let place = |chord: &Chord| {
            format!(
                "track {:?}, bar {}",
                spec.name,
                layout.bar_of(chord.start) + 1
            )
        };
        let names = |pitches: &[i32]| {
            pitches
                .iter()
                .map(|p| note_name(*p))
                .collect::<Vec<_>>()
                .join(" ")
        };
        for chord in &self.chords {
            for &pitch in &chord.pitches {
                if pitch < low {
                    return Err(invalid(format!(
                        "{}: {} is below the lowest string ({})",
                        place(chord),
                        note_name(pitch),
                        note_name(low)
                    )));
                }
                if pitch > high + MAX_FRET {
                    return Err(invalid(format!(
                        "{}: {} is above fret {MAX_FRET} of the highest string ({})",
                        place(chord),
                        note_name(pitch),
                        note_name(high)
                    )));
                }
            }
            if chord.pitches.len() > tuning.len() {
                return Err(invalid(format!(
                    "{}: {} notes at once ({}) on {} strings",
                    place(chord),
                    chord.pitches.len(),
                    names(&chord.pitches),
                    tuning.len()
                )));
            }
        }
        let pitches: Vec<Vec<i32>> = self
            .chords
            .iter()
            .map(|chord| chord.pitches.clone())
            .collect();
        let placements = finger(&pitches, tuning).map_err(|index| {
            let chord = &self.chords[index];
            invalid(format!(
                "{}: chord {} cannot be played with one note per string",
                place(chord),
                names(&chord.pitches)
            ))
        })?;
        Ok(self
            .chords
            .iter()
            .zip(placements)
            .map(|(chord, placement)| {
                chord
                    .pitches
                    .iter()
                    .zip(placement)
                    .map(|(&pitch, (string, fret))| Note {
                        string: Some(string),
                        fret: Some(fret),
                        ..note(pitch)
                    })
                    .collect()
            })
            .collect())
    }

    /// Writes `notes` (a rest when empty) from `from` to `to`, split at
    /// barlines and into written rhythms, the pieces tied together.
    #[allow(clippy::too_many_arguments)]
    fn fill(
        &self,
        layout: &Layout,
        spec: &TrackSpec,
        ids: &mut Ids,
        beats: &mut [Vec<Beat>],
        from: u64,
        to: u64,
        notes: &[Note],
        dynamic: Option<&str>,
    ) -> Result<()> {
        let mut pieces = Vec::new();
        let mut at = from;
        while at < to {
            let bar = layout.bar_of(at);
            let end = to.min(layout.bar_end(bar));
            for rhythm in self.rhythms(layout, bar, at, end).ok_or_else(|| {
                invalid(format!(
                    "track {:?}, bar {}: no written rhythm fills ticks {at}..{end}",
                    spec.name,
                    bar + 1
                ))
            })? {
                pieces.push((bar, rhythm));
            }
            at = end;
        }
        let count = pieces.len();
        for (index, (bar, rhythm)) in pieces.into_iter().enumerate() {
            let notes = notes
                .iter()
                .map(|note| {
                    let mut note = note.clone();
                    note.id = Ids::next(&mut ids.note);
                    if index + 1 < count {
                        note.techniques.push(Technique::TieOrigin);
                    }
                    if index > 0 {
                        // A tied note is not struck again.
                        note.techniques.retain(|technique| {
                            !matches!(
                                technique,
                                Technique::Ghost | Technique::Accent | Technique::HeavyAccent
                            )
                        });
                        note.techniques.push(Technique::TieDestination);
                    }
                    note
                })
                .collect();
            beats[bar].push(Beat {
                origin: None,
                extended_properties: Vec::new(),
                id: Ids::next(&mut ids.beat),
                rhythm,
                notes,
                dynamic: dynamic.map(str::to_string),
                pick_stroke: None,
                chord_diagram: None,
            });
        }
        Ok(())
    }

    /// The fewest written rhythms from `from` to `to` inside bar `bar`, each
    /// ending on a grid point, longest first.
    fn rhythms(&self, layout: &Layout, bar: usize, from: u64, to: u64) -> Option<Vec<Rhythm>> {
        let (bar_start, bar_end) = (layout.bars[bar].0, layout.bar_end(bar));
        let first = self.spans.partition_point(|(start, ..)| *start < bar_start);
        let mut points: Vec<u64> = self.spans[first..]
            .iter()
            .take_while(|(start, ..)| *start < bar_end)
            .flat_map(|&(start, len, step)| (0..len / step).map(move |k| start + k * step))
            .chain([bar_end, from, to])
            .filter(|point| (from..=to).contains(point))
            .collect();
        points.sort_unstable();
        points.dedup();
        let durations = durations();
        // Fewest pieces from each point to `to`, filled from the end.
        let mut fewest: BTreeMap<u64, usize> = BTreeMap::from([(to, 0)]);
        for &point in points.iter().rev().skip(1) {
            let best = durations
                .iter()
                .filter_map(|(ticks, _)| fewest.get(&(point + ticks)))
                .min();
            if let Some(best) = best {
                fewest.insert(point, best + 1);
            }
        }
        let mut result = Vec::new();
        let mut at = from;
        while at < to {
            let need = fewest.get(&at)? - 1;
            let (ticks, rhythm) = durations
                .iter()
                .find(|(ticks, _)| fewest.get(&(at + ticks)) == Some(&need))?;
            result.push(*rhythm);
            at += ticks;
        }
        Some(result)
    }
}

/// Written rhythms with their length in output ticks, longest first: plain,
/// dotted and triplet values from a whole note down to a sixty-fourth.
fn durations() -> Vec<(u64, Rhythm)> {
    let values = [
        NoteValue::Whole,
        NoteValue::Half,
        NoteValue::Quarter,
        NoteValue::Eighth,
        NoteValue::Sixteenth,
        NoteValue::ThirtySecond,
        NoteValue::SixtyFourth,
    ];
    let mut out: Vec<(u64, Rhythm)> = values
        .into_iter()
        .flat_map(|value| {
            [(0, None), (1, None), (0, Some((3, 2)))].map(|(dots, tuplet)| Rhythm {
                value,
                dots,
                tuplet,
            })
        })
        .map(|rhythm| {
            let (n, d) = rhythm.as_fraction();
            (WHOLE * n / d, rhythm)
        })
        .collect();
    out.sort_by_key(|(ticks, _)| std::cmp::Reverse(*ticks));
    out
}

#[cfg(test)]
#[path = "part_test.rs"]
mod tests;
