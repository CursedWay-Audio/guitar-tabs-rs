//! The rests of the file that a caller's model does not show, and what is left
//! of one when something new takes its time.

use std::collections::HashSet;

use super::edits_time::{add, earlier, sub, Time};
use super::tree::{self, Node};
use super::write::bar_rest;
use crate::model::Rhythm;

/// What Guitar Pro writes on any beat: how it is stemmed and the loudness it
/// was entered at. A beat with anything else is more than silence.
const SILENT: [&str; 7] = [
    "Rhythm",
    "Dynamic",
    "Notes",
    "Properties",
    "TransposedPitchStemOrientation",
    "ConcertPitchStemOrientation",
    "UserTransposedPitchStemOrientation",
];

fn is_plain(beat: &Node) -> bool {
    let properties = beat.child("Properties").into_iter().flat_map(Node::nodes);
    beat.nodes().all(|n| SILENT.contains(&n.name.as_str()))
        && beat.refs("Notes").is_empty()
        && properties.into_iter().all(|p| {
            matches!(
                p.attr("name"),
                Some("PrimaryPickupVolume" | "PrimaryPickupTone")
            )
        })
}

/// The beats of a score that are silence and nothing else, by id.
pub(super) fn plain_rests(payload: &str) -> HashSet<u32> {
    let Ok(root) = tree::parse(payload) else {
        return HashSet::new();
    };
    let beats = root.child("GPIF").and_then(|score| score.child("Beats"));
    beats
        .into_iter()
        .flat_map(Node::nodes)
        .filter(|beat| is_plain(beat))
        .filter_map(Node::id)
        .collect()
}

/// The rests that last from `from` to `to`, each with its start; `None` when
/// no rests have that length.
fn filling(from: Time, to: Time) -> Option<Vec<(Time, Rhythm)>> {
    let (num, den) = sub(to, from);
    let bar = (u32::try_from(num).ok()?, u32::try_from(den).ok()?);
    let mut at = from;
    let rests = bar_rest(bar)
        .into_iter()
        .map(|rhythm| {
            let start = at;
            at = add(at, rhythm.as_fraction());
            (start, rhythm)
        })
        .collect();
    (at == to).then_some(rests)
}

/// The rests left of the silence from `span.0` to `span.1` once `takes` have
/// their time, each with its start. `None` when none of them touches it, or
/// what is left has no rest of its length.
pub(super) fn remaining(span: (Time, Time), takes: &[(Time, Time)]) -> Option<Vec<(Time, Rhythm)>> {
    let (start, end) = span;
    let mut over: Vec<_> = takes
        .iter()
        .filter(|(from, to)| earlier(from, &end).is_lt() && earlier(&start, to).is_lt())
        .collect();
    if over.is_empty() {
        return None;
    }
    over.sort_by(|a, b| earlier(&a.0, &b.0));
    let mut at = start;
    let mut left = Vec::new();
    for &&(from, to) in &over {
        if earlier(&at, &from).is_lt() {
            left.extend(filling(at, from)?);
        }
        if earlier(&at, &to).is_lt() {
            at = to;
        }
    }
    if earlier(&at, &end).is_lt() {
        left.extend(filling(at, end)?);
    }
    Some(left)
}

#[cfg(test)]
#[path = "edits_rests_test.rs"]
mod tests;
