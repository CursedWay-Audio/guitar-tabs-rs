//! Automations: timed changes of tempo, mixer and sound.
//!
//! [`Document::automations`] and [`Document::tempo_map`] describe the same tempo.
//! The automations hold exact positions, the map one tempo per bar line. While
//! the map is what the tempo automations derive ([`tempo_map_of`]) they stand;
//! once the map is edited it wins and they are rebuilt from it at bar lines.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::{Document, TempoChange};
use crate::edits::EditError;

/// The note value a marked tempo counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize, Serialize)]
pub enum BeatUnit {
    /// Eighth note.
    Eighth,
    /// Quarter note.
    Quarter,
    /// Dotted quarter note.
    DottedQuarter,
    /// Half note.
    Half,
    /// Dotted half note.
    DottedHalf,
}

impl BeatUnit {
    /// Length in quarter notes.
    pub fn quarters(self) -> f64 {
        match self {
            Self::Eighth => 0.5,
            Self::Quarter => 1.0,
            Self::DottedQuarter => 1.5,
            Self::Half => 2.0,
            Self::DottedHalf => 3.0,
        }
    }
}

/// What an automation changes, and to what.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
pub enum AutomationValue {
    /// Score tempo.
    Tempo {
        /// Quarter notes per minute, whatever unit is marked.
        bpm: f64,
        /// The note value the score marks the tempo in.
        unit: BeatUnit,
    },
    /// Track fader, in the units of [`Track::volume`](super::Track::volume).
    Volume(f64),
    /// Track pan, in the units of [`Track::pan`](super::Track::pan).
    Pan(f64),
    /// Change to another sound of the track, named `path;name;role`.
    Sound(String),
    /// Any other automation, kept by the file's own name for it.
    Other {
        /// The file's automation type, such as `SyncPoint`.
        kind: String,
        /// Plain value; empty when the value is made of `fields`.
        value: String,
        /// Named parts of a structured value, in file order.
        fields: Vec<(String, String)>,
    },
}

impl AutomationValue {
    fn rank(&self) -> u8 {
        match self {
            Self::Tempo { .. } => 0,
            Self::Volume(_) => 1,
            Self::Pan(_) => 2,
            Self::Sound(_) => 3,
            Self::Other { .. } => 4,
        }
    }

    /// Whether the value stays in force until the next one of its rank.
    fn holds(&self) -> bool {
        !matches!(self, Self::Other { .. })
    }
}

/// One timed change.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
pub struct Automation {
    /// Id of the track it belongs to; `None` for the whole score.
    pub track: Option<u32>,
    /// Zero-based master bar.
    pub bar: usize,
    /// Position in the bar as the file states it: for tempo, the elapsed
    /// fraction of the bar.
    pub position: f64,
    /// Whether the change is gradual.
    pub linear: bool,
    /// Whether the editor shows it.
    pub visible: bool,
    /// Text shown with it, such as a tempo name.
    pub label: Option<String>,
    /// What changes.
    pub value: AutomationValue,
}

/// One tempo per bar line from the tempo automations, sorted by bar.
///
/// A change takes the nearest bar line (at or past the midpoint of its bar, the
/// next one) and the later of two on one line wins. The earliest change in bar 0
/// governs bar 0. A change past the last of `bar_count` bars is left out.
pub fn tempo_map_of(automations: &[Automation], bar_count: usize) -> Vec<TempoChange> {
    let mut found: Vec<(&Automation, TempoChange)> = automations
        .iter()
        .filter_map(|a| match a.value {
            AutomationValue::Tempo { bpm, .. } => Some((
                a,
                TempoChange {
                    at_bar: a.bar.saturating_add(usize::from(a.position >= 0.5)),
                    bpm,
                    linear: a.linear,
                },
            )),
            _ => None,
        })
        .collect();
    if let Some(first) = found
        .iter_mut()
        .filter(|(a, _)| a.bar == 0)
        .min_by(|a, b| a.0.position.total_cmp(&b.0.position))
    {
        first.1.at_bar = 0;
    }
    found.sort_by(|a, b| {
        a.1.at_bar
            .cmp(&b.1.at_bar)
            .then(a.0.bar.cmp(&b.0.bar))
            .then(a.0.position.total_cmp(&b.0.position))
    });
    let mut out: Vec<TempoChange> = Vec::new();
    for (_, change) in found {
        if bar_count > 0 && change.at_bar >= bar_count {
            continue;
        }
        match out.last_mut() {
            Some(last) if last.at_bar == change.at_bar => *last = change,
            _ => out.push(change),
        }
    }
    out
}

/// Score order: the score's own first, then track by track, each by time.
pub(crate) fn sort(list: &mut [Automation], doc: &Document) {
    let owner = |a: &Automation| {
        a.track
            .map(|id| 1 + doc.tracks.iter().position(|t| t.id == id).unwrap_or(0))
            .unwrap_or(0)
    };
    list.sort_by(|a, b| {
        owner(a)
            .cmp(&owner(b))
            .then(a.bar.cmp(&b.bar))
            .then(a.position.total_cmp(&b.position))
            .then(a.value.rank().cmp(&b.value.rank()))
    });
}

/// The automations of bars `start..end`, renumbered from `offset`. A value still
/// in force at `start` is restated there.
pub(crate) fn window(
    list: &[Automation],
    start: usize,
    end: usize,
    offset: usize,
) -> Vec<Automation> {
    let same = |a: &Automation, b: &Automation| {
        a.track == b.track && a.value.rank() == b.value.rank() && a.value.holds()
    };
    let mut out: Vec<Automation> = Vec::new();
    for earlier in list.iter().filter(|a| a.bar < start && a.value.holds()) {
        let restated = list
            .iter()
            .any(|a| a.bar == start && a.position == 0.0 && same(a, earlier));
        let superseded = list.iter().any(|a| {
            a.bar < start
                && same(a, earlier)
                && (a.bar, a.position) > (earlier.bar, earlier.position)
        });
        if !restated && !superseded && start < end {
            out.push(Automation {
                bar: offset,
                position: 0.0,
                linear: false,
                ..earlier.clone()
            });
        }
    }
    out.extend(
        list.iter()
            .filter(|a| (start..end).contains(&a.bar))
            .map(|a| Automation {
                bar: offset + (a.bar - start),
                ..a.clone()
            }),
    );
    out
}

fn invalid(what: &str) -> EditError {
    EditError::InvalidRange(format!("automation {what}"))
}

fn element_name(name: &str) -> bool {
    name.starts_with(|c: char| c.is_ascii_alphabetic())
        && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

fn validate(a: &Automation, doc: &Document) -> Result<(), EditError> {
    if a.bar >= doc.master_bars.len() {
        return Err(invalid("bar"));
    }
    if !a.position.is_finite() || a.position < 0.0 {
        return Err(invalid("position"));
    }
    if a.track
        .is_some_and(|id| doc.tracks.iter().all(|t| t.id != id))
    {
        return Err(invalid("track"));
    }
    // These two are a track's starting state, which its own fields hold.
    let opening = a.track.is_some() && a.bar == 0 && a.position == 0.0;
    let ok = match &a.value {
        AutomationValue::Tempo { bpm, .. } => {
            a.track.is_none() && a.position <= 1.0 && bpm.is_finite() && *bpm > 0.0
        }
        AutomationValue::Volume(v) | AutomationValue::Pan(v) => {
            a.track.is_some() && v.is_finite() && !(opening && !a.visible)
        }
        AutomationValue::Sound(_) => a.track.is_some() && !opening,
        AutomationValue::Other { kind, fields, .. } => {
            !kind.is_empty()
                && !matches!(
                    kind.as_str(),
                    "Tempo" | "Sound" | "DSPParam_11" | "DSPParam_12"
                )
                && !(opening && !a.visible && kind.starts_with("DSPParam_"))
                && fields.iter().all(|(name, _)| element_name(name))
        }
    };
    if ok {
        Ok(())
    } else {
        Err(invalid("value"))
    }
}

impl Document {
    /// Every automation: the score's own first, then track by track, each in
    /// time order. Tempo entries always agree with [`Document::tempo_map`].
    pub fn automations(&self) -> Vec<Automation> {
        let bars = self.master_bars.len();
        if tempo_map_of(&self.automations, bars) == self.tempo_map {
            return self.automations.clone();
        }
        let mut out: Vec<Automation> = self
            .tempo_map
            .iter()
            .map(|tempo| Automation {
                track: None,
                bar: tempo.at_bar,
                position: 0.0,
                linear: tempo.linear,
                visible: true,
                label: None,
                value: AutomationValue::Tempo {
                    bpm: tempo.bpm,
                    unit: BeatUnit::Quarter,
                },
            })
            .collect();
        out.extend(
            self.automations
                .iter()
                .filter(|a| !matches!(a.value, AutomationValue::Tempo { .. }))
                .cloned(),
        );
        sort(&mut out, self);
        out
    }

    /// Returns a new document with these automations, and the tempo map they give.
    ///
    /// A track's bar-zero sound and hidden bar-zero mixer values are its
    /// starting state ([`Track`](super::Track) fields), not automations.
    ///
    /// # Errors
    ///
    /// Returns [`EditError::InvalidRange`] for a bar or track the document does not have, a
    /// position or value out of range, or a kind on the wrong owner.
    pub fn with_automations(&self, mut list: Vec<Automation>) -> Result<Self, EditError> {
        for a in &list {
            validate(a, self)?;
        }
        sort(&mut list, self);
        let mut out = self.clone();
        out.tempo_map = tempo_map_of(&list, out.master_bars.len());
        out.automations = list;
        Ok(out)
    }

    /// Replaces the automations after a structural edit; `list` is in the
    /// document's new bar numbers.
    pub(crate) fn set_moved_automations(&mut self, mut list: Vec<Automation>) {
        sort(&mut list, self);
        self.tempo_map = tempo_map_of(&list, self.master_bars.len());
        self.automations = list;
    }
}

/// Moves `doc`'s automations into `out`, its cut to bars `start..=end`.
pub(crate) fn slice(out: &mut Document, doc: &Document, start: usize, end: usize) {
    if !doc.automations.is_empty() {
        out.set_moved_automations(window(&doc.automations(), start, end + 1, 0));
    }
}

/// Renames another document's tracks to the destination's, by position.
fn retracked(list: Vec<Automation>, source: &Document, destination: &Document) -> Vec<Automation> {
    list.into_iter()
        .filter_map(|mut a| {
            if let Some(id) = a.track {
                let index = source.tracks.iter().position(|t| t.id == id)?;
                a.track = Some(destination.tracks.get(index)?.id);
            }
            Some(a)
        })
        .collect()
}

/// The list after `source`'s bars replace `destination`'s from `at`, `count` of
/// them from `from`; `at == destination.master_bars.len()` appends. `None` when
/// neither document stores automations, so the tempo map is left alone.
pub(crate) fn replaced(
    destination: &Document,
    at: usize,
    source: &Document,
    from: usize,
    count: usize,
) -> Option<Vec<Automation>> {
    if destination.automations.is_empty() && source.automations.is_empty() {
        return None;
    }
    let before = destination.automations();
    let len = destination.master_bars.len();
    let appending = at == len;
    let mut list = if appending {
        before.clone()
    } else {
        window(&before, 0, at, 0)
    };
    list.extend(retracked(
        window(&source.automations(), from, from + count, at),
        source,
        destination,
    ));
    if !appending {
        list.extend(window(&before, at + count, len, at + count));
    }
    Some(list)
}

/// Gives the track at `to` a copy of the automations of the one at `from`.
pub(crate) fn copy_track(doc: &mut Document, from: usize, to: usize) {
    let (from, to) = (doc.tracks[from].id, doc.tracks[to].id);
    let copies: Vec<Automation> = doc
        .automations
        .iter()
        .filter(|a| a.track == Some(from))
        .map(|a| Automation {
            track: Some(to),
            ..a.clone()
        })
        .collect();
    doc.automations.extend(copies);
}

/// Follows track ids through `ids` (old to new), dropping the other tracks'.
pub(crate) fn renumber_tracks(doc: &mut Document, ids: &BTreeMap<u32, u32>) {
    doc.automations.retain_mut(|a| match a.track {
        Some(id) => ids.get(&id).map(|new| a.track = Some(*new)).is_some(),
        None => true,
    });
}

#[cfg(test)]
#[path = "automation_test.rs"]
mod tests;
