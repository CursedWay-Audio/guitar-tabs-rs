//! The baseline element each element of a current bar is compared with: the one
//! of the same origin in the same bar of the baseline, or else, for a copy or a
//! moved one, a rendering of that origin that says the same.

use std::collections::HashMap;

use thiserror::Error as ThisError;

use super::edits::score_order;
use crate::model::{Bar, Beat, Document, Note, Origin};

/// Why [`super::Gp::write_edits`] refuses an edit; it is the source of the
/// [`crate::Error::Format`] returned.
#[derive(Debug, Clone, PartialEq, Eq, ThisError)]
#[non_exhaustive]
pub enum EditsError {
    /// Saved into the file's own voices, a beat or note of these bars would
    /// sound at another time than the edit puts it. Passing them back as
    /// `as_shown` writes them as `current` has them.
    #[error(
        "a beat or note would not be saved where it was put, in {}",
        places(bars)
    )]
    Misplaced {
        /// Every such bar and its track, counted from one.
        bars: Vec<(usize, usize)>,
    },
}

fn places(bars: &[(usize, usize)]) -> String {
    let places: Vec<String> = bars
        .iter()
        .map(|(bar, track)| format!("bar {bar}, track {track}"))
        .collect();
    places.join("; ")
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

/// The rendering for an element with no partner in its bar: the first of those
/// closest to it, by the first of `ladder` that any meets.
fn elsewhere<'a, T>(
    renderings: Option<&Vec<&'a T>>,
    element: &T,
    ladder: &[fn(&T, &T) -> bool],
) -> Option<&'a T> {
    let list = renderings?;
    let close = |same: &fn(&T, &T) -> bool| list.iter().find(|other| same(element, other));
    ladder
        .iter()
        .find_map(close)
        .or_else(|| list.first())
        .copied()
}

fn same_length_and_notes(one: &Beat, other: &Beat) -> bool {
    let origins = |beat: &Beat| beat.notes.iter().map(|n| n.origin).collect::<Vec<_>>();
    one.rhythm == other.rhythm && origins(one) == origins(other)
}

fn same_length(one: &Beat, other: &Beat) -> bool {
    one.rhythm == other.rhythm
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
        let order = score_order(baseline).into_iter();
        let beats = order.flat_map(|(i, ..)| &baseline.bars[i].voices);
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

    /// The counterparts of the beats of `bar`, voice after voice.
    pub(super) fn pair(&self, bar: &Bar, base_bar: Option<&'a Bar>) -> Vec<Counterpart<'a>> {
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
                let found = found.or_else(|| {
                    let renderings = beat.origin.and_then(|o| self.beats.get(&o));
                    let ladder = [same_beat, same_length_and_notes, same_length];
                    elsewhere(renderings, beat, &ladder)
                });
                let notes: Vec<&Note> = beat.notes.iter().collect();
                let base: Vec<&Note> = found.iter().flat_map(|b| &b.notes).collect();
                let notes = within(&notes, &base, |note| note.origin, same_note)
                    .into_iter()
                    .zip(&beat.notes)
                    .map(|(found, note)| {
                        found.or_else(|| {
                            let renderings = note.origin.and_then(|o| self.notes.get(&o));
                            elsewhere(renderings, note, &[same_note])
                        })
                    })
                    .collect();
                (found, notes)
            })
            .collect()
    }
}

#[cfg(test)]
#[path = "edits_pairs_test.rs"]
mod tests;
