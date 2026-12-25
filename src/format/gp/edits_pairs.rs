//! The baseline element each element of a current bar is compared with: the one
//! of the same origin in the same bar of the baseline, or else, for a copy or a
//! moved one, a rendering of that origin that says the same.

use std::collections::HashMap;

use thiserror::Error as ThisError;

use crate::error::{Error, Result};
use crate::model::{Bar, Beat, Document, Note, Origin};

/// Why [`super::Gp::write_edits`] refuses an edit; it is the source of the
/// [`crate::Error::Format`] returned. Bars and tracks count from one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ThisError)]
pub enum EditsError {
    /// A copied or moved beat or note says none of the several different
    /// renderings the baseline holds of its origin.
    #[error(
        "bar {bar}, track {track}: the {element} matches none of the baseline's \
         renderings of it, so it cannot be told apart"
    )]
    Ambiguous {
        /// The bar it is in.
        bar: usize,
        /// The track it is in.
        track: usize,
        /// `beat` or `note`.
        element: &'static str,
    },
    /// A new beat, or one with a changed length, would sound elsewhere in the
    /// saved bar than where the current document has it.
    #[error("bar {bar}, track {track}: a beat would not be saved where it was put")]
    Misplaced {
        /// The bar it is in.
        bar: usize,
        /// The track it is in.
        track: usize,
    },
}

/// A beat without the ids, to tell whether two say the same.
pub(super) fn said(beat: &Beat) -> Beat {
    let mut beat = beat.clone();
    beat.id = 0;
    for note in &mut beat.notes {
        note.id = 0;
    }
    beat
}

fn said_note(note: &Note) -> Note {
    Note {
        id: 0,
        ..note.clone()
    }
}

/// The baseline beat of a current one, and the baseline note of each of its notes.
pub(super) type Counterpart<'a> = (Option<&'a Beat>, Vec<Option<&'a Note>>);

/// Every rendering the baseline holds of each origin.
pub(super) struct Renderings<'a> {
    beats: HashMap<Origin, Vec<&'a Beat>>,
    notes: HashMap<Origin, Vec<&'a Note>>,
}

/// Pairs the elements of one bar: first those that say the same, then the rest
/// of an origin in order.
fn within<'a, T>(
    current: &[&T],
    base: &[&'a T],
    origin: impl Fn(&T) -> Option<Origin>,
    same: impl Fn(&T, &T) -> bool,
) -> Vec<Option<&'a T>> {
    let mut free: Vec<bool> = vec![true; base.len()];
    let mut out: Vec<Option<&T>> = vec![None; current.len()];
    for exact in [true, false] {
        for (element, found) in current.iter().zip(&mut out) {
            let Some(own) = origin(element) else {
                continue;
            };
            if found.is_some() {
                continue;
            }
            let at = (0..base.len()).find(|&i| {
                free[i] && origin(base[i]) == Some(own) && (!exact || same(element, base[i]))
            });
            if let Some(at) = at {
                free[at] = false;
                *found = Some(base[at]);
            }
        }
    }
    out
}

/// The rendering for an element with no partner in its bar. `Err` when the
/// renderings differ and it says none of them.
fn elsewhere<'a, T>(
    renderings: Option<&Vec<&'a T>>,
    element: &T,
    same: impl Fn(&T, &T) -> bool,
) -> std::result::Result<Option<&'a T>, ()> {
    let Some(list) = renderings else {
        return Ok(None);
    };
    if let Some(found) = list.iter().find(|other| same(element, other)) {
        return Ok(Some(found));
    }
    let uniform = list.iter().all(|other| same(list[0], other));
    uniform.then(|| list.first().copied()).ok_or(())
}

fn same_beat(one: &Beat, other: &Beat) -> bool {
    said(one) == said(other)
}

fn same_note(one: &Note, other: &Note) -> bool {
    said_note(one) == said_note(other)
}

impl<'a> Renderings<'a> {
    pub(super) fn new(baseline: &'a Document) -> Self {
        let mut out = Self {
            beats: HashMap::new(),
            notes: HashMap::new(),
        };
        let beats = baseline.bars.iter().flat_map(|bar| &bar.voices);
        for beat in beats.flat_map(|voice| &voice.beats) {
            if let Some(origin) = beat.origin {
                out.beats.entry(origin).or_default().push(beat);
            }
            for note in &beat.notes {
                if let Some(origin) = note.origin {
                    out.notes.entry(origin).or_default().push(note);
                }
            }
        }
        out
    }

    /// The counterparts of the beats of `bar`, voice after voice. `place` is
    /// the master bar and track of the bar, from zero.
    pub(super) fn pair(
        &self,
        bar: &Bar,
        base_bar: Option<&'a Bar>,
        place: (usize, usize),
    ) -> Result<Vec<Counterpart<'a>>> {
        let refused = |element| {
            let error = EditsError::Ambiguous {
                bar: place.0 + 1,
                track: place.1 + 1,
                element,
            };
            Error::format("gp", error)
        };
        let current: Vec<&Beat> = bar.voices.iter().flat_map(|v| &v.beats).collect();
        let base: Vec<&Beat> = base_bar
            .iter()
            .flat_map(|bar| &bar.voices)
            .flat_map(|v| &v.beats)
            .collect();
        within(&current, &base, |beat| beat.origin, same_beat)
            .into_iter()
            .zip(&current)
            .map(|(found, beat)| {
                let found = match (found, beat.origin) {
                    (None, Some(origin)) => elsewhere(self.beats.get(&origin), beat, same_beat)
                        .map_err(|()| refused("beat"))?,
                    (found, _) => found,
                };
                let notes: Vec<&Note> = beat.notes.iter().collect();
                let base: Vec<&Note> = found.iter().flat_map(|b| &b.notes).collect();
                let notes = within(&notes, &base, |note| note.origin, same_note)
                    .into_iter()
                    .zip(&beat.notes)
                    .map(|(found, note)| match (found, note.origin) {
                        (None, Some(origin)) => elsewhere(self.notes.get(&origin), note, same_note)
                            .map_err(|()| refused("note")),
                        (found, _) => Ok(found),
                    })
                    .collect::<Result<_>>()?;
                Ok((found, notes))
            })
            .collect()
    }
}

#[cfg(test)]
#[path = "edits_pairs_test.rs"]
mod tests;
