//! The two scores a patch reads: an opened one and a generated one.

use std::collections::HashMap;

use super::patch::UNLIMITED;
use super::tree::{self, Node};
use crate::error::{Error, Result};
use crate::model::{Document, Rhythm, SourceState, Track};

pub(super) type BeatAt = (usize, usize, usize);
pub(super) type NoteAt = (usize, usize, usize, usize);

/// A generated score, walked by the positions of the document it was written from.
pub(super) struct Generated {
    pub(super) root: Node,
    pub(super) bars: Vec<Node>,
    pub(super) voices: HashMap<i64, Node>,
    pub(super) beats: HashMap<i64, Node>,
    pub(super) notes: HashMap<i64, Node>,
    pub(super) master_bars: Vec<Node>,
    pub(super) tracks: Vec<Node>,
}

pub(super) fn gpif(xml: &str) -> Result<Node> {
    tree::parse(xml)?
        .child("GPIF")
        .cloned()
        .ok_or_else(|| Error::Malformed("root element is not <GPIF>".into()))
}

pub(super) fn rows(root: &Node, table: &str) -> Vec<Node> {
    root.child(table)
        .map(|table| table.nodes().cloned().collect())
        .unwrap_or_default()
}

pub(super) fn by_id(root: &Node, table: &str) -> HashMap<i64, Node> {
    rows(root, table)
        .into_iter()
        .filter_map(|node| Some((i64::from(node.id()?), node)))
        .collect()
}

pub(super) fn slots(node: &Node, list: &str) -> Vec<i64> {
    node.refs(list).into_iter().filter(|id| *id >= 0).collect()
}

impl Generated {
    pub(super) fn new(xml: &str) -> Result<Self> {
        let root = gpif(xml)?;
        Ok(Self {
            bars: rows(&root, "Bars"),
            voices: by_id(&root, "Voices"),
            beats: by_id(&root, "Beats"),
            notes: by_id(&root, "Notes"),
            master_bars: rows(&root, "MasterBars"),
            tracks: rows(&root, "Tracks"),
            root,
        })
    }

    pub(super) fn voice(&self, bar: usize, voice: usize) -> Option<&Node> {
        let id = *slots(self.bars.get(bar)?, "Voices").get(voice)?;
        self.voices.get(&id)
    }

    pub(super) fn beat(&self, (bar, voice, beat): BeatAt) -> Option<&Node> {
        let id = *self.voice(bar, voice)?.refs("Beats").get(beat)?;
        self.beats.get(&id)
    }

    pub(super) fn note(&self, (bar, voice, beat, note): NoteAt) -> Option<&Node> {
        let id = *self.beat((bar, voice, beat))?.refs("Notes").get(note)?;
        self.notes.get(&id)
    }
}

/// One opened score: its tree, what was read from it and how that is written.
pub(super) struct Source {
    pub(super) id: u64,
    pub(super) primary: bool,
    pub(super) tree: Node,
    pub(super) base: Generated,
    pub(super) imported: Document,
    pub(super) bars: HashMap<u32, usize>,
    pub(super) beats: HashMap<u32, BeatAt>,
    pub(super) notes: HashMap<u32, NoteAt>,
    pub(super) tracks: HashMap<u32, usize>,
    /// Source elements by id, per table.
    pub(super) rows: HashMap<&'static str, HashMap<i64, Node>>,
    pub(super) rhythms: Vec<(u32, Rhythm)>,
}

impl Source {
    pub(super) fn new(state: &SourceState, primary: bool) -> Result<Self> {
        let imported = super::parse::parse_with_limits(&state.payload, UNLIMITED)?;
        let tree = gpif(&state.payload)?;
        let dom = super::dom::parse_xml_with_limits(&state.payload, UNLIMITED)?;
        let (mut beats, mut notes, mut bars) = (HashMap::new(), HashMap::new(), HashMap::new());
        for (x, bar) in imported.bars.iter().enumerate() {
            bars.entry(bar.id).or_insert(x);
            for (y, voice) in bar.voices.iter().enumerate() {
                for (z, beat) in voice.beats.iter().enumerate() {
                    beats.entry(beat.id).or_insert((x, y, z));
                    for (w, note) in beat.notes.iter().enumerate() {
                        notes.entry(note.id).or_insert((x, y, z, w));
                    }
                }
            }
        }
        let tracks = imported
            .tracks
            .iter()
            .enumerate()
            .map(|(t, track)| (track.id, t))
            .collect();
        let rows = ["Bars", "Voices", "Beats", "Notes", "Rhythms"]
            .into_iter()
            .map(|table| (table, by_id(&tree, table)))
            .collect();
        Ok(Self {
            id: state.id,
            primary,
            base: Generated::new(&state.baseline)?,
            rhythms: super::parse::rhythm_table(&dom),
            tree,
            imported,
            bars,
            beats,
            notes,
            tracks,
            rows,
        })
    }

    pub(super) fn row(&self, table: &str, id: i64) -> Option<&Node> {
        self.rows.get(table)?.get(&id)
    }

    /// The id to keep for an element of this source: only the opened file has one.
    pub(super) fn keep(&self, id: i64) -> Option<i64> {
        self.primary.then_some(id)
    }

    pub(super) fn master_bar(&self, index: u32) -> Option<&Node> {
        self.tree
            .child("MasterBars")?
            .named("MasterBar")
            .nth(index as usize)
    }

    /// The track whose first staff holds the bar with this id.
    pub(super) fn track_of(&self, bar: u32) -> Option<&Track> {
        self.imported.master_bars.iter().find_map(|master| {
            let at = master
                .bar_ids
                .iter()
                .position(|id| i64::from(*id) == i64::from(bar))?;
            self.imported.tracks.get(at)
        })
    }

    pub(super) fn staves(&self) -> Vec<usize> {
        rows(&self.tree, "Tracks")
            .iter()
            .map(|track| {
                track
                    .named("Staves")
                    .flat_map(|staves| staves.named("Staff"))
                    .count()
                    .max(1)
            })
            .collect()
    }
}

#[cfg(test)]
#[path = "patch_source_test.rs"]
mod tests;
