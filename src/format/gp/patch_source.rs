//! The two scores a patch reads: an opened one and a generated one.

use std::collections::HashMap;
use std::sync::Arc;

use super::patch::UNLIMITED;
use super::tree::{self, Node};
use crate::error::{Error, Result};
use crate::model::{Document, Rhythm, SourceState, Track};

pub(super) type BeatAt = (usize, usize, usize);
pub(super) type NoteAt = (usize, usize, usize, usize);

/// A generated score, walked by the positions of the document it was written from.
pub(super) struct Generated {
    pub(super) root: Node,
    pub(super) bars: Vec<String>,
    voices: HashMap<i64, String>,
    beats: HashMap<i64, String>,
    notes: HashMap<i64, String>,
    /// The voices of each bar, the beats of each voice, the notes of each beat.
    bar_voices: Vec<Vec<i64>>,
    voice_beats: HashMap<i64, Vec<i64>>,
    beat_notes: HashMap<i64, Vec<i64>>,
    pub(super) master_bars: Vec<Node>,
    pub(super) tracks: Vec<Node>,
}

pub(super) fn gpif(xml: &str) -> Result<Node> {
    let mut document = tree::parse_score(xml)?;
    document
        .child_mut("GPIF")
        .map(std::mem::take)
        .ok_or_else(no_root)
}

fn no_root() -> Error {
    Error::Malformed("root element is not <GPIF>".into())
}

pub(super) fn rows<'a>(root: &'a Node, table: &str) -> impl Iterator<Item = &'a Node> {
    root.child(table).into_iter().flat_map(Node::nodes)
}

/// The rows of one table as written, by id.
pub(super) fn by_id(root: &Node, table: &str) -> HashMap<i64, String> {
    rows(root, table)
        .filter_map(|node| Some((i64::from(node.id()?), node.xml())))
        .collect()
}

/// The numbers each row lists in its child `list`.
fn lists(rows: &HashMap<i64, String>, list: &str) -> Result<HashMap<i64, Vec<i64>>> {
    rows.iter()
        .map(|(id, xml)| Ok((*id, tree::row(xml)?.refs(list))))
        .collect()
}

pub(super) fn slots(node: &Node, list: &str) -> Vec<i64> {
    node.refs(list).into_iter().filter(|id| *id >= 0).collect()
}

impl Generated {
    pub(super) fn new(xml: &str) -> Result<Self> {
        let root = gpif(xml)?;
        let bars: Vec<String> = rows(&root, "Bars").map(Node::xml).collect();
        let bar_voices = bars
            .iter()
            .map(|bar| Ok(slots(&tree::row(bar)?, "Voices")))
            .collect::<Result<_>>()?;
        let voices = by_id(&root, "Voices");
        let beats = by_id(&root, "Beats");
        Ok(Self {
            bar_voices,
            voice_beats: lists(&voices, "Beats")?,
            beat_notes: lists(&beats, "Notes")?,
            bars,
            voices,
            beats,
            notes: by_id(&root, "Notes"),
            master_bars: rows(&root, "MasterBars").cloned().collect(),
            tracks: rows(&root, "Tracks").cloned().collect(),
            root,
        })
    }

    /// How many voices the bar at `bar` has.
    pub(super) fn voice_count(&self, bar: usize) -> usize {
        self.bar_voices.get(bar).map_or(0, Vec::len)
    }

    fn voice_id(&self, bar: usize, voice: usize) -> Option<i64> {
        self.bar_voices.get(bar)?.get(voice).copied()
    }

    fn beat_id(&self, (bar, voice, beat): BeatAt) -> Option<i64> {
        let voice = self.voice_id(bar, voice)?;
        self.voice_beats.get(&voice)?.get(beat).copied()
    }

    pub(super) fn voice(&self, bar: usize, voice: usize) -> Option<&str> {
        let id = self.voice_id(bar, voice)?;
        self.voices.get(&id).map(String::as_str)
    }

    pub(super) fn beat(&self, at: BeatAt) -> Option<&str> {
        let id = self.beat_id(at)?;
        self.beats.get(&id).map(String::as_str)
    }

    pub(super) fn note(&self, (bar, voice, beat, note): NoteAt) -> Option<&str> {
        let beat = self.beat_id((bar, voice, beat))?;
        let id = *self.beat_notes.get(&beat)?.get(note)?;
        self.notes.get(&id).map(String::as_str)
    }
}

/// One opened score: its tree, what was read from it and how that is written.
pub(super) struct Source {
    pub(super) id: u64,
    pub(super) primary: bool,
    /// The whole payload; the rows of its long tables are unparsed.
    pub(super) document: Node,
    pub(super) base: Generated,
    pub(super) imported: Arc<Document>,
    pub(super) bars: HashMap<u32, usize>,
    pub(super) beats: HashMap<u32, BeatAt>,
    pub(super) notes: HashMap<u32, NoteAt>,
    pub(super) tracks: HashMap<u32, usize>,
    /// How many staves each `<Track>` has.
    pub(super) staves: Vec<usize>,
    /// The track index of each bar that is the first staff of a track.
    bar_tracks: HashMap<i64, usize>,
    /// Source elements by id, per table.
    pub(super) rows: HashMap<&'static str, HashMap<i64, String>>,
    pub(super) rhythms: Vec<(u32, Rhythm)>,
}

impl Source {
    pub(super) fn new(state: &SourceState, primary: bool) -> Result<Self> {
        let imported = Arc::clone(&state.imported);
        let document = tree::parse_score(&state.payload)?;
        let tree = document.child("GPIF").ok_or_else(no_root)?;
        let rhythms = match tree.child("Rhythms") {
            Some(table) => {
                let xml = format!("<GPIF>{}</GPIF>", table.xml());
                let dom = super::dom::parse_xml_with_limits(&xml, UNLIMITED)?;
                super::parse::rhythm_table(&dom)
            }
            None => Vec::new(),
        };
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
        let mut bar_tracks = HashMap::new();
        for master in &imported.master_bars {
            for (at, id) in master.bar_ids.iter().enumerate() {
                bar_tracks.entry(i64::from(*id)).or_insert(at);
            }
        }
        let tracks = imported
            .tracks
            .iter()
            .enumerate()
            .map(|(t, track)| (track.id, t))
            .collect();
        let staves = rows(tree, "Tracks")
            .map(|track| {
                track
                    .named("Staves")
                    .flat_map(|staves| staves.named("Staff"))
                    .count()
                    .max(1)
            })
            .collect();
        let rows = ["Bars", "Voices", "Beats", "Notes", "Rhythms"]
            .into_iter()
            .map(|table| (table, by_id(tree, table)))
            .collect();
        Ok(Self {
            id: state.id,
            primary,
            base: Generated::new(&state.baseline)?,
            rhythms,
            document,
            imported,
            bars,
            beats,
            notes,
            tracks,
            staves,
            bar_tracks,
            rows,
        })
    }

    /// The `<GPIF>` element.
    pub(super) fn tree(&self) -> Option<&Node> {
        self.document.child("GPIF")
    }

    /// The element as written.
    pub(super) fn row(&self, table: &str, id: i64) -> Option<&str> {
        self.rows.get(table)?.get(&id).map(String::as_str)
    }

    /// The value of the rhythm with this id.
    pub(super) fn rhythm(&self, id: i64) -> Option<Rhythm> {
        let found = self.rhythms.iter().find(|(own, _)| i64::from(*own) == id);
        found.map(|(_, value)| *value)
    }

    /// The element, parsed.
    pub(super) fn node(&self, table: &str, id: i64) -> Option<Node> {
        tree::row(self.row(table, id)?).ok()
    }

    /// The id to keep for an element of this source: only the opened file has one.
    pub(super) fn keep(&self, id: i64) -> Option<i64> {
        self.primary.then_some(id)
    }

    pub(super) fn master_bar(&self, index: u32) -> Option<&Node> {
        self.tree()?
            .child("MasterBars")?
            .named("MasterBar")
            .nth(index as usize)
    }

    /// The track whose first staff holds the bar with this id.
    pub(super) fn track_of(&self, bar: u32) -> Option<&Track> {
        let at = *self.bar_tracks.get(&i64::from(bar))?;
        self.imported.tracks.get(at)
    }
}

#[cfg(test)]
#[path = "patch_source_test.rs"]
mod tests;
