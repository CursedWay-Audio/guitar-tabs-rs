//! Which uses of the source elements of one bar the current document holds.

use std::collections::{HashMap, HashSet};

use crate::model::{Bar, Origin, Voice};

/// A beat of one bar: voice, beat.
pub(super) type At = (usize, usize);
/// A note of one bar: voice, beat, note.
pub(super) type At3 = (usize, usize, usize);

/// The uses of source elements in one bar, and which of them the current
/// document holds. A score refers to one element for every use that says the
/// same, so they are counted one by one.
pub(super) struct Holders<'a> {
    voices: &'a [Voice],
    /// Where each beat is used, in voice order.
    beats: HashMap<Origin, Vec<At>>,
    shown_beats: HashMap<Origin, usize>,
    shown_notes: HashMap<Origin, usize>,
    /// How often the current document used each beat so far.
    used: HashMap<Origin, usize>,
    claimed: HashSet<At>,
    claimed_notes: HashSet<At3>,
    /// Uses the caller was not shown, which stay.
    pub(super) kept: HashSet<At>,
    pub(super) kept_notes: HashSet<At3>,
}

fn counted(origins: impl Iterator<Item = Origin>) -> HashMap<Origin, usize> {
    let mut out = HashMap::new();
    for origin in origins {
        *out.entry(origin).or_insert(0) += 1;
    }
    out
}

impl<'a> Holders<'a> {
    pub(super) fn new(
        bar: &'a Bar,
        shown_beats: impl Iterator<Item = Origin>,
        shown_notes: impl Iterator<Item = Origin>,
    ) -> Self {
        let mut beats: HashMap<Origin, Vec<At>> = HashMap::new();
        for (y, voice) in bar.voices.iter().enumerate() {
            for (z, beat) in voice.beats.iter().enumerate() {
                if let Some(origin) = beat.origin {
                    beats.entry(origin).or_default().push((y, z));
                }
            }
        }
        Self {
            voices: &bar.voices,
            beats,
            shown_beats: counted(shown_beats),
            shown_notes: counted(shown_notes),
            used: HashMap::new(),
            claimed: HashSet::new(),
            claimed_notes: HashSet::new(),
            kept: HashSet::new(),
            kept_notes: HashSet::new(),
        }
    }

    /// The source use the next current beat of `origin` stands for, and its
    /// voice; a copy has no use of its own and goes where the last shown one is.
    pub(super) fn claim(&mut self, origin: Option<Origin>) -> (Option<At>, Option<usize>) {
        let Some((origin, uses)) = origin.and_then(|o| Some((o, self.beats.get(&o)?))) else {
            return (None, None);
        };
        let next = self.used.entry(origin).or_insert(0);
        let at = *next;
        *next += 1;
        let shown = self.shown_beats.get(&origin).copied().unwrap_or(0);
        match uses.get(at).filter(|_| shown == 0 || at < shown) {
            Some(&found) => {
                self.claimed.insert(found);
                (Some(found), Some(found.0))
            }
            None => {
                let last = shown.clamp(1, uses.len()) - 1;
                (None, Some(uses[last].0))
            }
        }
    }

    fn notes(&self, (y, z): At) -> impl Iterator<Item = (At3, Origin)> + 'a {
        let notes = &self.voices[y].beats[z].notes;
        notes
            .iter()
            .enumerate()
            .filter_map(move |(w, note)| Some(((y, z, w), note.origin?)))
    }

    /// Claims a note of `origin` on the source beat at `at`.
    pub(super) fn take(&mut self, at: At, origin: Option<Origin>) -> bool {
        let found = self
            .notes(at)
            .find(|(note, own)| Some(*own) == origin && !self.claimed_notes.contains(note));
        found.is_some_and(|(note, _)| self.claimed_notes.insert(note))
    }

    fn places(&self) -> impl Iterator<Item = At> + 'a {
        let voices = self.voices.iter().enumerate();
        voices.flat_map(|(y, voice)| (0..voice.beats.len()).map(move |z| (y, z)))
    }

    /// A source beat of another voice than `voice` that stays and holds a note
    /// of `origin` nobody claimed; the note is claimed.
    pub(super) fn holder(&mut self, origin: Option<Origin>, voice: usize) -> Option<At> {
        let found = self
            .places()
            .filter(|at| at.0 != voice)
            .filter(|at| self.claimed.contains(at) || self.kept.contains(at))
            .find(|at| {
                self.notes(*at)
                    .any(|(note, own)| Some(own) == origin && !self.claimed_notes.contains(&note))
            })?;
        self.take(found, origin);
        Some(found)
    }

    pub(super) fn keep_unshown_beats(&mut self) {
        for (origin, uses) in &self.beats {
            let shown = self.shown_beats.get(origin).copied().unwrap_or(0);
            let claimed = uses.iter().filter(|at| self.claimed.contains(at)).count();
            let unshown = uses.len().saturating_sub(shown.max(claimed));
            let free = uses.iter().rev().filter(|at| !self.claimed.contains(at));
            self.kept.extend(free.take(unshown));
        }
    }

    pub(super) fn keep_unshown_notes(&mut self) {
        let mut uses: HashMap<Origin, Vec<At3>> = HashMap::new();
        for at in self.places() {
            for (note, origin) in self.notes(at) {
                uses.entry(origin).or_default().push(note);
            }
        }
        for (origin, uses) in uses {
            let shown = self.shown_notes.get(&origin).copied().unwrap_or(0);
            let taken = |note: &&At3| self.claimed_notes.contains(*note);
            let claimed = uses.iter().filter(taken).count();
            let unshown = uses.len().saturating_sub(shown.max(claimed));
            let free = uses
                .iter()
                .rev()
                .filter(|note| !self.claimed_notes.contains(*note))
                .filter(|&&(y, z, _)| {
                    self.claimed.contains(&(y, z)) || self.kept.contains(&(y, z))
                });
            self.kept_notes.extend(free.take(unshown));
        }
    }
}

#[cfg(test)]
#[path = "edits_holders_test.rs"]
mod tests;
