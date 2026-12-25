//! When the beats and notes of a bar sound, and when an edit needs them to.

use std::collections::HashMap;

use crate::model::{Bar, Beat, Note, Origin, Rhythm, Technique};

/// A part of a bar, as a fraction of a whole note.
pub(super) type Time = (u64, u64);

pub(super) const START: Time = (0, 1);

fn gcd(a: u64, b: u64) -> u64 {
    if b == 0 {
        a.max(1)
    } else {
        gcd(b, a % b)
    }
}

pub(super) fn add((num, den): Time, (a, b): Time) -> Time {
    let (num, den) = (num * b + a * den, den * b);
    let common = gcd(num, den);
    (num / common, den / common)
}

/// `to` less `from`, which is not after it.
pub(super) fn sub((num, den): Time, (a, b): Time) -> Time {
    let (num, den) = (num * b - a * den, den * b);
    let common = gcd(num, den);
    (num / common, den / common)
}

/// `time` after a beat of `notes`, played for `rhythm`; a grace beat takes none.
pub(super) fn after_beat<'a>(
    time: Time,
    notes: impl IntoIterator<Item = &'a Note>,
    rhythm: Rhythm,
) -> Time {
    let mut techniques = notes.into_iter().flat_map(|note| &note.techniques);
    if techniques.any(|t| matches!(t, Technique::Grace { .. })) {
        return time;
    }
    add(time, rhythm.as_fraction())
}

/// Each beat of a bar with its voice and its start there.
pub(super) fn starts(bar: &Bar) -> Vec<(usize, Time, &Beat)> {
    let mut out = Vec::new();
    for (y, voice) in bar.voices.iter().enumerate() {
        let mut time = START;
        for beat in &voice.beats {
            out.push((y, time, beat));
            time = after_beat(time, &beat.notes, beat.rhythm);
        }
    }
    out
}

/// The time something has to be saved at: it is met by a time that, with
/// `minus`, makes `plus`.
#[derive(Debug, Clone, Copy)]
pub(super) struct Due {
    plus: Time,
    minus: Time,
}

impl Due {
    /// Where the caller has it: for what the file has no time of its own for.
    pub(super) fn at(time: Time) -> Self {
        Self {
            plus: time,
            minus: START,
        }
    }

    /// As far from its time in the file as `now` is from `was`, the caller's
    /// times after and before the edit.
    pub(super) fn shifted(file: Time, was: Time, now: Time) -> Self {
        Self {
            plus: add(file, now),
            minus: was,
        }
    }

    pub(super) fn met(self, saved: Time) -> bool {
        add(saved, self.minus) == self.plus
    }
}

/// Where the beats and notes of a baseline bar stand, and where the file has
/// each of its notes.
#[derive(Default)]
pub(super) struct Anchors {
    beats: HashMap<*const Beat, Time>,
    notes: HashMap<*const Note, (Time, Time)>,
}

pub(super) fn earlier(a: &Time, b: &Time) -> std::cmp::Ordering {
    (a.0 * b.1).cmp(&(b.0 * a.1))
}

impl Anchors {
    /// One note of the file may be used several times in a bar: the uses that
    /// stand at the same time are one another's, then the rest in time order.
    pub(super) fn new(file: &Bar, base: &Bar) -> Self {
        let mut out = Self::default();
        let mut uses: HashMap<Origin, Vec<Time>> = HashMap::new();
        for (_, time, beat) in starts(file) {
            for origin in beat.notes.iter().filter_map(|n| n.origin) {
                uses.entry(origin).or_default().push(time);
            }
        }
        for list in uses.values_mut() {
            list.sort_by(earlier);
        }
        let mut shown: Vec<(Time, &Note)> = Vec::new();
        for (_, time, beat) in starts(base) {
            out.beats.insert(std::ptr::from_ref(beat), time);
            shown.extend(beat.notes.iter().map(|note| (time, note)));
        }
        shown.sort_by(|a, b| earlier(&a.0, &b.0));
        for exact in [true, false] {
            for &(time, note) in &shown {
                let key = std::ptr::from_ref(note);
                let Some(list) = note.origin.and_then(|o| uses.get_mut(&o)) else {
                    continue;
                };
                if out.notes.contains_key(&key) {
                    continue;
                }
                let at = list.iter().position(|other| !exact || *other == time);
                if let Some(at) = at {
                    out.notes.insert(key, (time, list.remove(at)));
                }
            }
        }
        out
    }

    /// The start of a beat of the baseline bar.
    pub(super) fn beat(&self, beat: &Beat) -> Option<Time> {
        self.beats.get(&std::ptr::from_ref(beat)).copied()
    }

    /// The start of a note of the baseline bar, and its time in the file.
    pub(super) fn note(&self, note: &Note) -> Option<(Time, Time)> {
        self.notes.get(&std::ptr::from_ref(note)).copied()
    }
}

#[cfg(test)]
#[path = "edits_time_test.rs"]
mod tests;
