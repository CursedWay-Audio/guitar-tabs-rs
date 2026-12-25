//! Note velocities written as dynamic marks, ghost notes and accents.
//!
//! The levels are the ones [`crate::format::midi::write`] strikes the marks with, so an imported
//! file plays back close to its source. A dynamic holds for a passage; a note that stands out
//! from it is a ghost or an accent. The marks of a track are chosen together: the closest
//! velocities with the fewest marks.

use crate::format::midi::velocity::{dynamic_velocity, note_velocity};
use crate::model::Technique;

const MARKS: [&str; 8] = ["PPP", "PP", "P", "MP", "MF", "F", "FF", "FFF"];
/// What the MIDI writer strikes before the first dynamic mark.
const UNMARKED: u8 = 100;
/// The price of a new dynamic mark. Errors are squared, so a price of `n * n` is worth a
/// velocity `n` steps off, and one far miss weighs more than several near ones.
const CHANGE: u64 = 16 * 16;
/// The note marks and their prices.
const NOTE_MARKS: [(Option<Technique>, u64); 4] = [
    (None, 0),
    (Some(Technique::Ghost), 12 * 12),
    (Some(Technique::Accent), 12 * 12),
    (Some(Technique::HeavyAccent), 16 * 16),
];
/// No dynamic yet, then [`MARKS`].
const LEVELS: usize = MARKS.len() + 1;

/// The marks of one struck chord.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Strike {
    pub dynamic: Option<&'static str>,
    /// The ghost or accent of every note, in the order of the velocities.
    pub marks: Vec<Option<Technique>>,
}

fn base(level: usize) -> u8 {
    level
        .checked_sub(1)
        .and_then(|mark| dynamic_velocity(MARKS[mark]))
        .unwrap_or(UNMARKED)
}

/// The cheapest mark for a note of `velocity` under the dynamic `base`.
fn note_mark(base: u8, velocity: u8) -> (u64, Option<Technique>) {
    NOTE_MARKS
        .iter()
        .map(|&(mark, price)| {
            let played = note_velocity(base, mark.as_slice());
            (u64::from(played.abs_diff(velocity)).pow(2) + price, mark)
        })
        .min_by_key(|(cost, _)| *cost)
        .unwrap_or((0, None))
}

/// Marks for the chords of a track, each given as the velocities of its notes.
pub(super) fn plan(chords: &[&[u8]]) -> Vec<Strike> {
    // `u64`: the squared errors of a long, dense track add up past 32 bits.
    // cost[level]: the cheapest way to have `level` running; there is no way back to no mark.
    let mut cost = [u64::MAX; LEVELS];
    cost[0] = 0;
    let mut from = Vec::with_capacity(chords.len());
    for velocities in chords {
        let mut next = [u64::MAX; LEVELS];
        let mut back = [0; LEVELS];
        for level in 0..LEVELS {
            let (previous, before) = (0..LEVELS)
                .filter(|&previous| level > 0 || previous == 0)
                .map(|previous| {
                    let change = if previous == level { 0 } else { CHANGE };
                    (previous, cost[previous].saturating_add(change))
                })
                .min_by_key(|&(previous, total)| (total, previous != level))
                .unwrap_or((0, u64::MAX));
            let notes: u64 = velocities
                .iter()
                .map(|&velocity| note_mark(base(level), velocity).0)
                .sum();
            next[level] = before.saturating_add(notes);
            back[level] = previous;
        }
        cost = next;
        from.push(back);
    }
    let mut level = (0..LEVELS).min_by_key(|&level| cost[level]).unwrap_or(0);
    let mut strikes: Vec<Strike> = chords
        .iter()
        .zip(&from)
        .rev()
        .map(|(velocities, back)| {
            let strike = Strike {
                dynamic: level.checked_sub(1).map(|mark| MARKS[mark]),
                marks: velocities
                    .iter()
                    .map(|&velocity| note_mark(base(level), velocity).1)
                    .collect(),
            };
            level = back[level];
            strike
        })
        .collect();
    strikes.reverse();
    strikes
}

#[cfg(test)]
#[path = "dynamics_test.rs"]
mod tests;
