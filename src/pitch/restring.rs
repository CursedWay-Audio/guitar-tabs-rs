//! Moving a track to an instrument with a different string count.
//!
//! Strings are counted from the lowest, so adding or removing a string moves
//! every existing note by the difference in string count. [`restring`] either
//! keeps the shapes ([`RestringMode::Transpose`]) or keeps the pitch
//! ([`RestringMode::Adapt`]).

use super::{note_indices, PitchError};
use crate::model::{open_pitch, Document};

/// Highest fret [`RestringMode::Adapt`] will place a note on.
const MAX_FRET: i32 = 24;

/// How [`restring`] treats the notes of a track.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RestringMode {
    /// Keep the shapes: every note keeps its fret on the matching string, so
    /// the sounding pitch follows the new tuning.
    Transpose,
    /// Keep the sounding pitch and refinger it for the new tuning.
    Adapt {
        /// Move a note that sounds below the lowest string up by octaves
        /// instead of refusing the edit.
        octave_up: bool,
    },
}

/// One note of a chord, placed on a string.
type Placement = (u32, i32, i32);

/// Places the notes of one chord, in order, on distinct strings of `tuning`.
///
/// Each note takes the free string closest to its `preferred` string (lower
/// fret on a tie), at the fret that sounds its pitch under `capo`. Returns the
/// `(string, fret, midi)` of every note, or the index of the first note that
/// fits no free string.
fn place_chord(
    tuning: &[i32],
    capo: i32,
    chord: &[(u32, i32)],
    octave_up: bool,
) -> Result<Vec<Placement>, usize> {
    let lowest = tuning.iter().min().map_or(0, |open| open + capo);
    let mut used = vec![false; tuning.len()];
    let mut placed = Vec::with_capacity(chord.len());
    for (index, &(preferred, pitch)) in chord.iter().enumerate() {
        let mut midi = pitch;
        while octave_up && midi < lowest {
            midi += 12;
        }
        let best = (0..tuning.len())
            .filter(|&s| !used[s])
            .filter_map(|s| {
                let fret = midi - tuning[s] - capo;
                (0..=MAX_FRET).contains(&fret).then_some((s, fret))
            })
            .min_by_key(|&(s, fret)| (s.abs_diff(preferred as usize), fret, s))
            .ok_or(index)?;
        used[best.0] = true;
        placed.push((best.0 as u32, best.1, midi));
    }
    Ok(placed)
}

/// Moves a track to a tuning with another number of strings (a 6, 7 or 8-string
/// guitar, a 4 or 5-string bass), optionally changing the tuning at the same time.
///
/// `tuning` lists the open-string pitches from the lowest string up, as in
/// [`Track::tuning`](crate::model::Track::tuning). Existing strings keep their
/// place from the top, so with more strings the new ones are added below and
/// every note moves up by the difference in string count.
///
/// - [`RestringMode::Transpose`] keeps each note's fret on the matching string;
///   the sounding pitch follows the new tuning. A note on a string that the
///   new tuning no longer has is refused.
/// - [`RestringMode::Adapt`] keeps the sounding pitch and refingers each beat
///   on the string closest to the matching one (frets 0 to 24, capo kept), never
///   using a string twice in a beat.
///
/// The document is changed only when the whole edit succeeds.
///
/// ```
/// use guitar_tabs::{fixtures, pitch::{self, RestringMode}};
///
/// // A six-string part moves to a seven-string guitar in B standard.
/// let b_standard_7 = [35, 40, 45, 50, 55, 59, 64];
/// let mut shapes = fixtures::power_chords();
/// pitch::restring(&mut shapes, 0, &b_standard_7, RestringMode::Transpose)?;
/// let mut same_pitch = fixtures::power_chords();
/// pitch::restring(&mut same_pitch, 0, &b_standard_7, RestringMode::Adapt { octave_up: false })?;
/// assert_eq!(shapes.tracks[0].tuning.len(), 7);
/// # Ok::<(), pitch::PitchError>(())
/// ```
///
/// # Errors
///
/// Returns [`PitchError::InvalidTuning`] if the tuning is empty or has a pitch
/// outside 0..=127, [`PitchError::InvalidSelection`] if the document has no
/// bars or `track` is outside it, and [`PitchError::Unplayable`] naming the
/// bar and note that cannot be placed.
pub fn restring(
    doc: &mut Document,
    track: usize,
    tuning: &[i32],
    mode: RestringMode,
) -> Result<(), PitchError> {
    if tuning.is_empty() || tuning.iter().any(|pitch| !(0..=127).contains(pitch)) {
        return Err(PitchError::InvalidTuning);
    }
    let end = doc
        .master_bars
        .len()
        .checked_sub(1)
        .ok_or_else(|| PitchError::InvalidSelection("empty document".into()))?;
    if track >= doc.tracks.len() {
        return Err(PitchError::InvalidSelection("track index".into()));
    }
    if doc.tracks[track].is_percussion() {
        return Ok(());
    }
    let old = doc.tracks[track].tuning.clone();
    let capo = doc.tracks[track].capo;
    let shift = tuning.len() as i64 - old.len() as i64;
    let mut result = doc.clone();
    for (_, bar_index, bar, packed) in note_indices(doc, Some(track), 0, end)? {
        let beat = &mut result.bars[bar].voices[packed / 1_000_000].beats[packed % 1_000_000];
        let unplayable = |note: u32| PitchError::Unplayable {
            track,
            bar: bar_index,
            note,
        };
        // Notes with a written string and fret; the rest are left alone.
        let fretted: Vec<usize> = (0..beat.notes.len())
            .filter(|&i| beat.notes[i].string.is_some() && beat.notes[i].fret.is_some())
            .collect();
        match mode {
            RestringMode::Transpose => {
                for &i in &fretted {
                    let note = &mut beat.notes[i];
                    let (string, fret) = (note.string.unwrap_or(0), note.fret.unwrap_or(0));
                    let moved = u32::try_from(i64::from(string) + shift)
                        .map_err(|_| unplayable(note.id))?;
                    let open = open_pitch(tuning, moved).ok_or_else(|| unplayable(note.id))?;
                    note.string = Some(moved);
                    note.midi = Some(open + capo + fret);
                }
            }
            RestringMode::Adapt { octave_up } => {
                let chord: Vec<(u32, i32)> = fretted
                    .iter()
                    .map(|&i| {
                        let note = &beat.notes[i];
                        let (string, fret) = (note.string.unwrap_or(0), note.fret.unwrap_or(0));
                        let preferred =
                            (i64::from(string) + shift).clamp(0, tuning.len() as i64 - 1);
                        let pitch = note
                            .midi
                            .or_else(|| open_pitch(&old, string).map(|open| open + capo + fret))
                            .unwrap_or(0);
                        (preferred as u32, pitch)
                    })
                    .collect();
                let placed = place_chord(tuning, capo, &chord, octave_up)
                    .map_err(|at| unplayable(beat.notes[fretted[at]].id))?;
                for (&i, (string, fret, midi)) in fretted.iter().zip(placed) {
                    let note = &mut beat.notes[i];
                    (note.string, note.fret, note.midi) = (Some(string), Some(fret), Some(midi));
                }
            }
        }
    }
    result.tracks[track].tuning = tuning.to_vec();
    *doc = result;
    Ok(())
}

#[cfg(test)]
#[path = "restring_test.rs"]
mod tests;
