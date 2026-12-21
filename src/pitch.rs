//! Deterministic pitch, tuning, capo, and key transformations, plus the note
//! and string names in [`names`].

use crate::model::{Document, KeySignature};

#[path = "pitch/names.rs"]
pub mod names;
pub use names::{note_name, pitch_class_name, string_labels, tuning_name};
#[path = "pitch/restring.rs"]
pub mod restring;
pub use restring::{restring, RestringMode};
#[path = "pitch/tuning.rs"]
pub mod tuning;
pub use tuning::{
    preset_name_for_tuning, resolve_tuning_preset, PitchTarget, TuningPreset, TuningPresetError,
    TUNING_PRESETS,
};

/// Failure raised when a requested retuning cannot represent a note on its string.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PitchError {
    /// A track or bar selection was outside the document.
    #[error("invalid selection: {0}")]
    InvalidSelection(String),
    /// A note would require a negative fret or a string not present in the tuning.
    #[error("note {note} in track {track}, bar {bar} cannot be played in the target tuning")]
    Unplayable {
        /// Zero-based track index.
        track: usize,
        /// Zero-based master-bar index.
        bar: usize,
        /// Id of the note that cannot be placed.
        note: u32,
    },
    /// A target tuning is empty or contains an invalid pitch.
    #[error("target tuning is empty or contains an invalid pitch")]
    InvalidTuning,
    /// The requested named tuning preset does not exist.
    #[error(transparent)]
    UnknownTuningPreset(TuningPresetError),
}

fn scale(key: KeySignature) -> [i32; 7] {
    if key.minor {
        [0, 2, 3, 5, 7, 8, 10]
    } else {
        [0, 2, 4, 5, 7, 9, 11]
    }
}

/// Returns the chromatic interval represented by a number of diatonic steps.
pub fn diatonic_interval(key: KeySignature, steps: i32) -> i32 {
    let degrees = scale(key);
    let octave = steps.div_euclid(7);
    let degree = usize::try_from(steps.rem_euclid(7)).unwrap_or(0);
    octave * 12 + degrees[degree]
}

fn note_indices(
    doc: &Document,
    track: Option<usize>,
    start: usize,
    end: usize,
) -> Result<Vec<(usize, usize, usize, usize)>, PitchError> {
    if start > end || end >= doc.master_bars.len() {
        return Err(PitchError::InvalidSelection("bar range".into()));
    }
    let tracks: Vec<usize> = match track {
        Some(index) if index < doc.tracks.len() => vec![index],
        Some(_) => return Err(PitchError::InvalidSelection("track index".into())),
        None => (0..doc.tracks.len()).collect(),
    };
    let mut result = Vec::new();
    for track_index in tracks {
        for bar_index in start..=end {
            let Some(id) = doc.master_bars[bar_index].bar_ids.get(track_index).copied() else {
                continue;
            };
            let Some(bar) = doc.bars.iter().position(|bar| bar.id == id as u32) else {
                continue;
            };
            for (voice, beats) in doc.bars[bar]
                .voices
                .iter()
                .map(|v| v.beats.len())
                .enumerate()
            {
                for beat in 0..beats {
                    result.push((track_index, bar_index, bar, voice * 1_000_000 + beat));
                }
            }
        }
    }
    Ok(result)
}

fn each_note_mut<F>(
    doc: &mut Document,
    track: Option<usize>,
    start: usize,
    end: usize,
    mut f: F,
) -> Result<(), PitchError>
where
    F: FnMut(usize, usize, &mut crate::model::Note),
{
    let indices = note_indices(doc, track, start, end)?;
    for (track_index, bar_index, bar_index_in_doc, packed) in indices {
        let voice_index = packed / 1_000_000;
        let beat_index = packed % 1_000_000;
        for note in &mut doc.bars[bar_index_in_doc].voices[voice_index].beats[beat_index].notes {
            f(track_index, bar_index, note);
        }
    }
    Ok(())
}

fn transpose_selected(
    doc: &mut Document,
    track: Option<usize>,
    start: usize,
    end: usize,
    semitones: i32,
) -> Result<(), PitchError> {
    let tunings = doc
        .tracks
        .iter()
        .map(|track| track.tuning.clone())
        .collect::<Vec<_>>();
    let percussion = doc
        .tracks
        .iter()
        .map(crate::model::Track::is_percussion)
        .collect::<Vec<_>>();
    each_note_mut(doc, track, start, end, |track_index, bar_index, note| {
        if percussion[track_index] {
            return;
        }
        if let Some(midi) = note.midi {
            note.midi = Some(midi + semitones);
            if let (Some(string), Some(fret)) = (note.string, note.fret) {
                let open =
                    crate::model::open_pitch(&tunings[track_index], string).unwrap_or(i32::MIN);
                note.fret = Some(fret + semitones);
                if open == i32::MIN || fret + semitones < 0 {
                    let _ = (bar_index, note.id);
                }
            }
        }
    })
    .and_then(|_| validate_playability(doc, track, start, end))
}

fn validate_playability(
    doc: &Document,
    track: Option<usize>,
    start: usize,
    end: usize,
) -> Result<(), PitchError> {
    for (track_index, bar_index, bar, packed) in note_indices(doc, track, start, end)? {
        let voice = packed / 1_000_000;
        let beat = packed % 1_000_000;
        for note in &doc.bars[bar].voices[voice].beats[beat].notes {
            if doc.tracks[track_index].is_percussion() {
                continue;
            }
            if let (Some(string), Some(fret)) = (note.string, note.fret) {
                if fret < 0
                    || crate::model::open_pitch(&doc.tracks[track_index].tuning, string).is_none()
                {
                    return Err(PitchError::Unplayable {
                        track: track_index,
                        bar: bar_index,
                        note: note.id,
                    });
                }
            }
        }
    }
    Ok(())
}

/// Transposes every pitched note chromatically, preserving its string where possible.
///
/// To retune a track whose frets cannot follow instead of failing, use
/// [`transpose_with`] with [`OffFretboard::Retune`].
///
/// # Errors
///
/// Returns [`PitchError::InvalidSelection`] if the document has no bars, and
/// [`PitchError::Unplayable`] if a shifted note ends up with a negative fret or a missing string.
pub fn transpose(doc: &mut Document, semitones: i32) -> Result<(), PitchError> {
    let end = doc
        .master_bars
        .len()
        .checked_sub(1)
        .ok_or_else(|| PitchError::InvalidSelection("empty document".into()))?;
    transpose_selected(doc, None, 0, end, semitones)
}
/// What [`transpose_with`] does with a track whose written frets cannot follow
/// the interval, because a shifted note would land below the nut.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum OffFretboard {
    /// Refuse the whole edit with [`PitchError::Unplayable`], as [`transpose`] does.
    #[default]
    Strict,
    /// Move every string of that track's tuning by the interval and keep its
    /// written strings and frets, as a guitarist tuning down would. The capo
    /// stays. Tracks whose frets can follow are transposed as with [`transpose`].
    Retune,
}

/// Transposes every pitched note chromatically and decides with `off` what
/// happens to a track whose fretting cannot follow.
///
/// Returns the zero-based indexes of the tracks that were retuned instead of
/// refretted (always empty with [`OffFretboard::Strict`]). The document is
/// changed only when the whole edit succeeds.
///
/// ```
/// use guitar_tabs::{fixtures, pitch::{self, OffFretboard}};
///
/// // Power chords on drop B start on the open low string.
/// let mut doc = fixtures::power_chords();
/// pitch::retune_preserve_fingering(&mut doc, 0, "Drop B")?;
/// assert!(pitch::transpose_with(&mut doc.clone(), -2, OffFretboard::Strict).is_err());
/// assert_eq!(pitch::transpose_with(&mut doc, -2, OffFretboard::Retune)?, vec![0]);
/// assert_eq!(pitch::preset_name_for_tuning(&doc.tracks[0].tuning), Some("Drop A"));
/// # Ok::<(), pitch::PitchError>(())
/// ```
///
/// # Errors
///
/// Returns [`PitchError::InvalidSelection`] if the document has no bars,
/// [`PitchError::Unplayable`] if a note ends up off the fretboard (with
/// [`OffFretboard::Strict`], or on a string the tuning does not have), and
/// [`PitchError::InvalidTuning`] if retuning would move an open string outside 0..=127.
pub fn transpose_with(
    doc: &mut Document,
    semitones: i32,
    off: OffFretboard,
) -> Result<Vec<usize>, PitchError> {
    let end = doc
        .master_bars
        .len()
        .checked_sub(1)
        .ok_or_else(|| PitchError::InvalidSelection("empty document".into()))?;
    let mut retuned = Vec::new();
    if off == OffFretboard::Retune {
        for track in 0..doc.tracks.len() {
            if !doc.tracks[track].is_percussion() && !frets_follow(doc, track, end, semitones)? {
                retuned.push(track);
            }
        }
    }
    let mut result = doc.clone();
    for track in 0..result.tracks.len() {
        if !retuned.contains(&track) {
            transpose_selected(&mut result, Some(track), 0, end, semitones)?;
            continue;
        }
        let tuning = &mut result.tracks[track].tuning;
        for open in tuning.iter_mut() {
            *open += semitones;
        }
        if tuning.iter().any(|open| !(0..=127).contains(open)) {
            return Err(PitchError::InvalidTuning);
        }
        each_note_mut(&mut result, Some(track), 0, end, |_, _, note| {
            note.midi = note.midi.map(|midi| midi + semitones);
        })?;
        validate_playability(&result, Some(track), 0, end)?;
    }
    *doc = result;
    Ok(retuned)
}

/// Whether every fretted note of `track` stays at or above the nut when its
/// fret moves by `semitones`, as [`transpose`] moves it.
fn frets_follow(
    doc: &Document,
    track: usize,
    end: usize,
    semitones: i32,
) -> Result<bool, PitchError> {
    for (_, _, bar, packed) in note_indices(doc, Some(track), 0, end)? {
        let beat = &doc.bars[bar].voices[packed / 1_000_000].beats[packed % 1_000_000];
        if beat
            .notes
            .iter()
            .any(|note| note.midi.is_some() && note.fret.is_some_and(|fret| fret + semitones < 0))
        {
            return Ok(false);
        }
    }
    Ok(true)
}

/// Transposes one track over an inclusive bar range.
///
/// # Errors
///
/// Returns [`PitchError::InvalidSelection`] if `track` or the bar range is outside the document,
/// and [`PitchError::Unplayable`] if a shifted note ends up with a negative fret or a missing
/// string.
pub fn transpose_track(
    doc: &mut Document,
    track: usize,
    start: usize,
    end: usize,
    semitones: i32,
) -> Result<(), PitchError> {
    transpose_selected(doc, Some(track), start, end, semitones)
}
/// Transposes one track by a key-aware diatonic interval.
///
/// # Errors
///
/// Returns the same errors as [`transpose_track`] for the resulting chromatic interval.
pub fn transpose_diatonic(
    doc: &mut Document,
    track: usize,
    start: usize,
    end: usize,
    key: KeySignature,
    steps: i32,
) -> Result<(), PitchError> {
    let interval = diatonic_interval(key, steps);
    transpose_track(doc, track, start, end, interval)
}
/// Applies a capo offset to one track while keeping fretting unchanged.
///
/// # Errors
///
/// Returns [`PitchError::InvalidSelection`] if `track` or the bar range is outside the document.
pub fn apply_capo(
    doc: &mut Document,
    track: usize,
    start: usize,
    end: usize,
    semitones: i32,
) -> Result<(), PitchError> {
    each_note_mut(doc, Some(track), start, end, |_, _, note| {
        if let Some(midi) = note.midi {
            note.midi = Some(midi + semitones);
        }
    })
}
/// Maps a pitch class from one tonic to another, preserving its octave and scale degree.
pub fn map_pitch_class(pitch_class: i32, from: KeySignature, to: KeySignature) -> i32 {
    (pitch_class + to.tonic as i32 - from.tonic as i32).rem_euclid(12)
}
/// Retunes a track while preserving sounding pitches and string assignments.
///
/// The track's [`capo`](crate::model::Track::capo) stays, and the new frets count
/// from it: `open + capo + fret` is the kept pitch.
///
/// # Errors
///
/// Returns [`PitchError::UnknownTuningPreset`] if a named target is not a preset,
/// [`PitchError::InvalidTuning`] if the tuning is empty or has a pitch outside 0..=127,
/// [`PitchError::InvalidSelection`] if the document has no bars or `track` is outside it, and
/// [`PitchError::Unplayable`] if a note cannot be placed on its string in the new tuning.
pub fn retune_preserve_pitch<'a>(
    doc: &mut Document,
    track: usize,
    tuning: impl Into<PitchTarget<'a>>,
) -> Result<(), PitchError> {
    let tuning = tuning::resolve_pitch_target(tuning.into())
        .map_err(PitchError::UnknownTuningPreset)?
        .into_owned();
    if tuning.is_empty() || tuning.iter().any(|pitch| !(*pitch >= 0 && *pitch <= 127)) {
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
    // Frets count from the capo, which stays where it is.
    let capo = doc.tracks[track].capo;
    each_note_mut(doc, Some(track), 0, end, |_, bar, note| {
        if let (Some(string), Some(midi)) = (note.string, note.midi) {
            if let Some(open) = crate::model::open_pitch(&tuning, string) {
                note.fret = Some(midi - open - capo);
            } else {
                note.fret = Some(-1);
            }
        }
        let _ = bar;
    })
    .and_then(|_| {
        doc.tracks[track].tuning = tuning.clone();
        validate_playability(doc, Some(track), 0, end)
    })
}
/// Retunes a track while preserving the written string and fret fingering.
///
/// The track's [`capo`](crate::model::Track::capo) stays, so the new pitch is
/// `open + capo + fret`.
///
/// # Errors
///
/// Returns [`PitchError::UnknownTuningPreset`] if a named target is not a preset,
/// [`PitchError::InvalidTuning`] if the tuning is empty or has a pitch outside 0..=127,
/// [`PitchError::InvalidSelection`] if the document has no bars or `track` is outside it, and
/// [`PitchError::Unplayable`] if a note cannot be placed on its string in the new tuning.
pub fn retune_preserve_fingering<'a>(
    doc: &mut Document,
    track: usize,
    tuning: impl Into<PitchTarget<'a>>,
) -> Result<(), PitchError> {
    let tuning = tuning::resolve_pitch_target(tuning.into())
        .map_err(PitchError::UnknownTuningPreset)?
        .into_owned();
    if tuning.is_empty() || tuning.iter().any(|pitch| !(*pitch >= 0 && *pitch <= 127)) {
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
    let capo = doc.tracks[track].capo;
    each_note_mut(doc, Some(track), 0, end, |_, _, note| {
        // The fingering is what is preserved, so only the sounding pitch moves.
        // The old tuning is not consulted: it was, through a lookup that
        // resolved to None for string 0 and silently skipped the whole update,
        // which is why this function appeared to be a no-op.
        if let (Some(string), Some(fret)) = (note.string, note.fret) {
            if let Some(open) = crate::model::open_pitch(&tuning, string) {
                note.midi = Some(open + capo + fret);
            }
        }
    })
    .and_then(|_| {
        doc.tracks[track].tuning = tuning.clone();
        validate_playability(doc, Some(track), 0, end)
    })
}

#[cfg(test)]
#[path = "pitch_test.rs"]
mod tests;
