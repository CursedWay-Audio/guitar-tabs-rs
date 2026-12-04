//! Structural differences between two versions of a score.
//!
//! [`diff`] compares two documents by position: track *n* with track *n*,
//! master bar *n* with master bar *n*. It compares musical content, not
//! identity, so renumbered ids are not a change. Every index in the result is
//! zero-based, like the rest of the model.
//!
//! ```
//! use guitar_tabs::{diff::diff, fixtures, pitch};
//!
//! let before = fixtures::power_chords();
//! let mut after = before.clone();
//! pitch::transpose_track(&mut after, 0, 1, 1, 2)?; // second bar, up a tone
//! let changes = diff(&before, &after);
//! assert_eq!(changes.bars.len(), 1);
//! assert_eq!((changes.bars[0].track, changes.bars[0].bar), (0, 1));
//! # Ok::<(), guitar_tabs::pitch::PitchError>(())
//! ```

use serde::Serialize;

use crate::model::{Bar, Beat, Document, Note};

/// Everything that differs between two documents.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ScoreDiff {
    /// `(left, right)` when the titles differ.
    pub title: Option<(String, String)>,
    /// `(left, right)` when the artists differ.
    pub artist: Option<(String, String)>,
    /// Number of master bars in `(left, right)`.
    pub bar_count: (usize, usize),
    /// Tracks added, removed, renamed or retuned, by position.
    pub tracks: Vec<TrackChange>,
    /// Bars whose section marker differs, over the bars both documents have.
    pub sections: Vec<SectionChange>,
    /// Bars whose time signature differs, over the bars both documents have.
    pub meters: Vec<MeterChange>,
    /// Bars where a tempo change was added, removed or altered.
    pub tempo: Vec<TempoDiff>,
    /// Bars whose content differs, in track-then-bar order.
    pub bars: Vec<BarChange>,
}

impl ScoreDiff {
    /// Whether the two documents are musically the same.
    pub fn is_empty(&self) -> bool {
        self.title.is_none()
            && self.artist.is_none()
            && self.bar_count.0 == self.bar_count.1
            && self.tracks.is_empty()
            && self.sections.is_empty()
            && self.meters.is_empty()
            && self.tempo.is_empty()
            && self.bars.is_empty()
    }
}

/// A difference in the track list, by zero-based position.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum TrackChange {
    /// The right document has a track at this position and the left does not.
    Added {
        /// Zero-based track index.
        track: usize,
    },
    /// The left document has a track at this position and the right does not.
    Removed {
        /// Zero-based track index.
        track: usize,
    },
    /// The track name differs.
    Renamed {
        /// Zero-based track index.
        track: usize,
        /// Name in the left document.
        from: String,
        /// Name in the right document.
        to: String,
    },
    /// The open-string MIDI pitches differ.
    Retuned {
        /// Zero-based track index.
        track: usize,
        /// Tuning in the left document.
        from: Vec<i32>,
        /// Tuning in the right document.
        to: Vec<i32>,
    },
}

/// A section marker that differs at one master bar.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SectionChange {
    /// Zero-based master-bar index.
    pub bar: usize,
    /// Marker in the left document.
    pub from: Option<String>,
    /// Marker in the right document.
    pub to: Option<String>,
}

/// A time signature that differs at one master bar.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct MeterChange {
    /// Zero-based master-bar index.
    pub bar: usize,
    /// `(numerator, denominator)` in the left document.
    pub from: (u32, u32),
    /// `(numerator, denominator)` in the right document.
    pub to: (u32, u32),
}

/// A tempo change that differs at one master bar.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TempoDiff {
    /// Zero-based master-bar index where the tempo change sits.
    pub bar: usize,
    /// Beats per minute in the left document, if it changes tempo here.
    pub from: Option<f64>,
    /// Beats per minute in the right document, if it changes tempo here.
    pub to: Option<f64>,
}

/// One track's bar that differs between the documents.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct BarChange {
    /// Zero-based track index.
    pub track: usize,
    /// Zero-based master-bar index.
    pub bar: usize,
    /// What differs.
    #[serde(flatten)]
    pub kind: BarChangeKind,
}

/// How a bar differs.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum BarChangeKind {
    /// Only the right document has this bar.
    Added,
    /// Only the left document has this bar.
    Removed,
    /// Both have the bar and its content differs.
    Changed {
        /// Zero-based beat positions, counted across voices in order, whose
        /// rhythm, dynamic or notes differ.
        beats: Vec<usize>,
        /// Notes in the right bar with no equal note in the left bar.
        notes_added: usize,
        /// Notes in the left bar with no equal note in the right bar.
        notes_removed: usize,
    },
}

/// Compares two documents and returns every difference.
pub fn diff(left: &Document, right: &Document) -> ScoreDiff {
    let changed = |a: &String, b: &String| (a != b).then(|| (a.clone(), b.clone()));
    let common_bars = left.master_bars.len().min(right.master_bars.len());
    ScoreDiff {
        title: changed(&left.title, &right.title),
        artist: changed(&left.artist, &right.artist),
        bar_count: (left.master_bars.len(), right.master_bars.len()),
        tracks: track_changes(left, right),
        sections: (0..common_bars)
            .filter(|&bar| left.master_bars[bar].section != right.master_bars[bar].section)
            .map(|bar| SectionChange {
                bar,
                from: left.master_bars[bar].section.clone(),
                to: right.master_bars[bar].section.clone(),
            })
            .collect(),
        meters: (0..common_bars)
            .filter(|&bar| left.master_bars[bar].time != right.master_bars[bar].time)
            .map(|bar| MeterChange {
                bar,
                from: left.master_bars[bar].time,
                to: right.master_bars[bar].time,
            })
            .collect(),
        tempo: tempo_changes(left, right),
        bars: bar_changes(left, right),
    }
}

fn track_changes(left: &Document, right: &Document) -> Vec<TrackChange> {
    let mut changes = Vec::new();
    for track in 0..left.tracks.len().max(right.tracks.len()) {
        match (left.tracks.get(track), right.tracks.get(track)) {
            (Some(a), Some(b)) => {
                if a.name != b.name {
                    changes.push(TrackChange::Renamed {
                        track,
                        from: a.name.clone(),
                        to: b.name.clone(),
                    });
                }
                if a.tuning != b.tuning {
                    changes.push(TrackChange::Retuned {
                        track,
                        from: a.tuning.clone(),
                        to: b.tuning.clone(),
                    });
                }
            }
            (None, Some(_)) => changes.push(TrackChange::Added { track }),
            (Some(_), None) => changes.push(TrackChange::Removed { track }),
            (None, None) => {}
        }
    }
    changes
}

fn tempo_at(doc: &Document, bar: usize) -> Option<f64> {
    doc.tempo_map
        .iter()
        .rev()
        .find(|change| change.at_bar == bar)
        .map(|change| change.bpm)
}

fn tempo_changes(left: &Document, right: &Document) -> Vec<TempoDiff> {
    let mut bars: Vec<usize> = left
        .tempo_map
        .iter()
        .chain(&right.tempo_map)
        .map(|change| change.at_bar)
        .collect();
    bars.sort_unstable();
    bars.dedup();
    bars.into_iter()
        .filter_map(|bar| {
            let (from, to) = (tempo_at(left, bar), tempo_at(right, bar));
            (from != to).then_some(TempoDiff { bar, from, to })
        })
        .collect()
}

fn bar_of(doc: &Document, bar: usize, track: usize) -> Option<&Bar> {
    let id = u32::try_from(*doc.master_bars.get(bar)?.bar_ids.get(track)?).ok()?;
    doc.bars.iter().find(|candidate| candidate.id == id)
}

fn same_note(a: &Note, b: &Note) -> bool {
    a.midi == b.midi
        && a.string == b.string
        && a.fret == b.fret
        && a.articulation == b.articulation
        && a.techniques == b.techniques
}

fn same_beat(a: &Beat, b: &Beat) -> bool {
    a.rhythm == b.rhythm
        && a.dynamic == b.dynamic
        && a.notes.len() == b.notes.len()
        && unmatched(&a.notes, &b.notes) == 0
}

/// Notes of `from` with no equal note left in `against`, matching each note once.
fn unmatched(from: &[Note], against: &[Note]) -> usize {
    let mut pool: Vec<&Note> = against.iter().collect();
    from.iter()
        .filter(
            |note| match pool.iter().position(|other| same_note(note, other)) {
                Some(index) => {
                    pool.swap_remove(index);
                    false
                }
                None => true,
            },
        )
        .count()
}

fn beats(bar: Option<&Bar>) -> Vec<&Beat> {
    bar.map(|bar| bar.voices.iter().flat_map(|voice| &voice.beats).collect())
        .unwrap_or_default()
}

fn compare_bar(left: Option<&Bar>, right: Option<&Bar>) -> Option<BarChangeKind> {
    let (a, b) = (beats(left), beats(right));
    let changed_beats: Vec<usize> = (0..a.len().max(b.len()))
        .filter(|&index| match (a.get(index), b.get(index)) {
            (Some(x), Some(y)) => !same_beat(x, y),
            _ => true,
        })
        .collect();
    if changed_beats.is_empty() {
        return None;
    }
    let notes = |beats: &[&Beat]| -> Vec<Note> {
        beats
            .iter()
            .flat_map(|beat| beat.notes.iter().cloned())
            .collect()
    };
    let (left_notes, right_notes) = (notes(&a), notes(&b));
    Some(BarChangeKind::Changed {
        beats: changed_beats,
        notes_added: unmatched(&right_notes, &left_notes),
        notes_removed: unmatched(&left_notes, &right_notes),
    })
}

fn bar_changes(left: &Document, right: &Document) -> Vec<BarChange> {
    let tracks = left.tracks.len().min(right.tracks.len());
    let (left_bars, right_bars) = (left.master_bars.len(), right.master_bars.len());
    let mut changes = Vec::new();
    for track in 0..tracks {
        for bar in 0..left_bars.max(right_bars) {
            let kind = if bar >= left_bars {
                Some(BarChangeKind::Added)
            } else if bar >= right_bars {
                Some(BarChangeKind::Removed)
            } else {
                compare_bar(bar_of(left, bar, track), bar_of(right, bar, track))
            };
            if let Some(kind) = kind {
                changes.push(BarChange { track, bar, kind });
            }
        }
    }
    changes
}

#[cfg(test)]
#[path = "diff_test.rs"]
mod tests;
