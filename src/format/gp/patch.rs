//! Writes a document back into the score it was read from. Each node with an
//! origin keeps its source element, changed only where the node changed; the
//! rest is written as for a new file.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;

use super::dom::XmlLimits;
use super::edits::{Placed, Plan};
use super::edits_automations::on_file;
use super::merge::{merge, says, strip, strip_removed};
use super::patch_source::{rows, slots, BeatAt, Generated, NoteAt, Source};
use super::tables::Table;
use super::tree::{self, Node};
use crate::error::{Error, Result};
use crate::model::{Automation, Beat, Document, Note, Origin, Rhythm, SourceState, Technique};

/// Children that the patch writes itself, or `automations::patch` does.
const SKIP: [&str; 8] = [
    "Notes",
    "Rhythm",
    "Beats",
    "Voices",
    "Bars",
    "Automations",
    "Items",
    "Chord",
];

/// A score already validated when it was opened, so read without limits.
pub(super) const UNLIMITED: XmlLimits = XmlLimits {
    max_xml_bytes: usize::MAX,
    max_depth: usize::MAX,
    max_nodes: usize::MAX,
};

#[path = "patch_staves.rs"]
mod staves;

struct Patch<'a> {
    doc: &'a Document,
    sources: Vec<Source>,
    new: Generated,
    lyrics_kept: bool,
    /// What the document is compared with: the baseline and, written, its
    /// tracks, master bars and score.
    baseline: Arc<Document>,
    written_baseline: Generated,
    /// The counterpart of every bar, beat and note at its own position, when
    /// the caller gave a baseline of its own.
    cells: Option<(Document, Generated)>,
    tracks: Vec<Node>,
    bars: Table,
    voices: Table,
    beats: Table,
    notes: Table,
    rhythms: Table,
    /// The index in the document of each bar, by id.
    bar_index: HashMap<u32, usize>,
}

/// Where a beat stands in the current document.
struct Place {
    at: BeatAt,
    track: Option<usize>,
}

impl<'a> Patch<'a> {
    fn source(&self, origin: Option<Origin>) -> Option<(&Source, i64)> {
        let origin = origin?;
        let source = self.sources.iter().find(|s| s.id == origin.source)?;
        Some((source, i64::from(origin.id)))
    }

    fn primary(&self) -> &Source {
        &self.sources[0]
    }

    fn tracks(&self) -> Vec<Node> {
        let lyrics: &[&str] = if self.lyrics_kept { &["Lyrics"] } else { &[] };
        let skip = [&SKIP[..], lyrics].concat();
        let tracks: Vec<(Node, bool)> = self
            .doc
            .tracks
            .iter()
            .enumerate()
            .map(|(t, track)| {
                let written = self.new.tracks[t].clone();
                let patched = self.source(track.origin).and_then(|(source, id)| {
                    let index = *source.tracks.get(&u32::try_from(id).ok()?)?;
                    let mut node = source
                        .tree()?
                        .child("Tracks")?
                        .named("Track")
                        .nth(index)?
                        .clone();
                    let (base, was) = if source.primary {
                        let same = |t: &crate::model::Track| t.origin == track.origin;
                        match self.baseline.tracks.iter().position(same) {
                            Some(at) => (
                                self.written_baseline.tracks.get(at)?,
                                Some(self.baseline.tracks[at].id),
                            ),
                            None => (source.base.tracks.get(index)?, None),
                        }
                    } else {
                        (source.base.tracks.get(index)?, None)
                    };
                    merge(&mut node, base, &written, &skip);
                    // The caller's own numbering is not an edit.
                    Some((node, was == Some(track.id)))
                });
                patched.unwrap_or((written, false))
            })
            .collect();
        self.numbered(tracks)
    }

    /// Gives each track its id: a kept one keeps the file's, and another takes
    /// the document's unless that is taken.
    fn numbered(&self, tracks: Vec<(Node, bool)>) -> Vec<Node> {
        let kept = tracks.iter().filter(|(_, kept)| *kept);
        let mut taken: HashSet<u32> = kept.filter_map(|(node, _)| node.id()).collect();
        tracks
            .into_iter()
            .zip(&self.doc.tracks)
            .map(|((mut node, kept), track)| {
                if !kept {
                    let mut id = track.id;
                    if !taken.insert(id) {
                        id = taken.iter().max().map_or(0, |max| max + 1);
                        taken.insert(id);
                    }
                    node.set_attr("id", &id.to_string());
                }
                node
            })
            .collect()
    }

    fn counterpart_bar(&self, x: usize) -> Option<&str> {
        let (cells, written) = self.cells.as_ref()?;
        cells.bars.get(x)?.origin?;
        written.bars.get(x).map(String::as_str)
    }

    fn counterpart_beat(&self, at: BeatAt, origin: Option<Origin>) -> Option<(&str, &Beat)> {
        let (cells, written) = self.cells.as_ref()?;
        let (x, y, z) = at;
        let beat = cells.bars.get(x)?.voices.get(y)?.beats.get(z)?;
        (beat.origin == origin)
            .then(|| written.beat(at).map(|xml| (xml, beat)))
            .flatten()
    }

    fn counterpart_note(&self, at: NoteAt, origin: Option<Origin>) -> Option<&str> {
        let (cells, written) = self.cells.as_ref()?;
        let (x, y, z, w) = at;
        let beat = cells.bars.get(x)?.voices.get(y)?.beats.get(z)?;
        (beat.notes.get(w)?.origin == origin)
            .then(|| written.note(at))
            .flatten()
    }

    fn rhythm(&mut self, value: Rhythm, own: Option<(u64, i64)>) -> i64 {
        let primary = &self.sources[0];
        let holds = |id: i64| {
            primary
                .rhythms
                .iter()
                .any(|(other, r)| i64::from(*other) == id && *r == value)
        };
        let kept = own
            .filter(|(source, id)| *source == primary.id && holds(*id))
            .map(|(_, id)| id)
            .or_else(|| {
                primary
                    .rhythms
                    .iter()
                    .find(|(_, r)| *r == value)
                    .map(|(id, _)| i64::from(*id))
            });
        match kept.and_then(|id| Some((id, primary.row("Rhythms", id)?.to_string()))) {
            Some((id, xml)) => self.rhythms.keep(id, xml),
            None => {
                let xml = super::write::rhythm_xml(0, value);
                let written = tree::parse(&xml).ok();
                let node = written.and_then(|root| root.child("Rhythm").cloned());
                self.rhythms.shared(node.unwrap_or_default())
            }
        }
    }

    /// The beats of an empty bar.
    fn rest_beats(&mut self, time: (u32, u32)) -> Vec<i64> {
        super::write::bar_rest(time)
            .into_iter()
            .map(|rest| {
                let rhythm = self.rhythm(rest, None);
                let mut child = Node::leaf("Rhythm", "");
                child.set_attr("ref", &rhythm.to_string());
                let mut beat = Node::leaf("Beat", "");
                beat.items = vec![tree::Item::Node(child)];
                self.beats.emit(None, beat.xml())
            })
            .collect()
    }

    fn note(&mut self, note: &Note, at: NoteAt, ring: bool) -> i64 {
        let written = self.new.note(at).unwrap_or_default();
        let patched = self.source(note.origin).and_then(|(source, id)| {
            let row = source.row("Notes", id)?;
            let own = *source.notes.get(&u32::try_from(id).ok()?)?;
            let base = match self.counterpart_note(at, note.origin) {
                Some(base) => base,
                None => source.base.note(own)?,
            };
            let xml = if same_content(base, written) {
                row.to_string()
            } else {
                let mut node = tree::row(row).ok()?;
                let base = tree::row(base).ok()?;
                let written = tree::row(written).ok()?;
                merge(&mut node, &base, &written, &SKIP);
                strip_removed(&mut node, &base, &written);
                node.xml()
            };
            Some((xml, source.keep(id)))
        });
        let (mut xml, keep) = patched.unwrap_or_else(|| (written.to_string(), None));
        if ring && note.techniques.contains(&Technique::LetRing) {
            if let Ok(mut node) = tree::row(&xml) {
                if node.child("LetRing").is_none() {
                    node.insert(None, Node::leaf("LetRing", ""));
                    xml = node.xml();
                }
            }
        }
        self.notes.emit(keep, xml)
    }

    fn beat(&mut self, beat: &Beat, place: &Place) -> i64 {
        let written = self.new.beat(place.at).unwrap_or_default().to_string();
        let lyrics: &[&str] = if self.lyrics_kept { &["Lyrics"] } else { &[] };
        let skip = [&SKIP[..], lyrics].concat();
        let found = self.source(beat.origin).and_then(|(source, id)| {
            let own_at = *source.beats.get(&u32::try_from(id).ok()?)?;
            let mut node = source.node("Beats", id)?;
            let (base, was) = match self.counterpart_beat(place.at, beat.origin) {
                Some(found) => found,
                None => {
                    let (x, y, z) = own_at;
                    let was = &source.imported.bars[x].voices[y].beats[z];
                    (source.base.beat(own_at)?, was)
                }
            };
            if !same_content(base, &written) {
                let base = tree::row(base).ok()?;
                let written = tree::row(&written).ok()?;
                merge(&mut node, &base, &written, &skip);
                strip_removed(&mut node, &base, &written);
            }
            let rings = |beat: &Beat| {
                beat.notes
                    .iter()
                    .filter(|n| n.techniques.contains(&Technique::LetRing))
                    .count()
            };
            // A let ring of the whole beat cannot stay when a note lost it.
            let beat_ring = says(&node, "LetRing") && rings(beat) < beat.notes.len();
            let ring = beat_ring && rings(was) > 0;
            let own = node
                .child("Rhythm")
                .and_then(|r| Some((source.id, r.attr("ref")?.parse().ok()?)));
            // An unedited rhythm stays the file's, whatever the baseline made of it.
            let rhythm = own
                .filter(|_| beat.rhythm == was.rhythm)
                .and_then(|(_, id): (u64, i64)| source.rhythm(id));
            // The `<Chord>` id means something only in the table of its own track.
            let read_on = source.track_of(source.imported.bars[own_at.0].id);
            let now_on = place.track.and_then(|t| self.doc.tracks[t].origin);
            let chord = (
                was.chord_diagram.clone(),
                now_on.is_some() && read_on.and_then(|track| track.origin) == now_on,
            );
            Some((node, source.keep(id), own, rhythm, ring, chord))
        });
        let (mut node, keep, own, value, ring, chord) = match found {
            Some((mut node, keep, own, value, ring, (was, same_track))) => {
                if ring {
                    strip(&mut node, "LetRing");
                }
                let changed = was != beat.chord_diagram || !same_track;
                (node, keep, own, value.unwrap_or(beat.rhythm), ring, changed)
            }
            None => {
                let mut node = tree::row(&written).unwrap_or_default();
                if self.lyrics_kept {
                    node.replace_all("Lyrics", Vec::new());
                }
                node.replace_all("Chord", Vec::new());
                (node, None, None, beat.rhythm, false, true)
            }
        };
        if chord {
            self.chord(&mut node, beat, place.track);
        }
        let ids: Vec<i64> = beat
            .notes
            .iter()
            .enumerate()
            .map(|(w, note)| {
                let (x, y, z) = place.at;
                self.note(note, (x, y, z, w), ring)
            })
            .collect();
        let rhythm = self.rhythm(value, own).to_string();
        match node.child_mut("Rhythm") {
            Some(child) => child.set_attr("ref", &rhythm),
            None => {
                let written = tree::row(&written).unwrap_or_default();
                let mut child = written.child("Rhythm").cloned().unwrap_or_default();
                child.set_attr("ref", &rhythm);
                node.insert(None, child);
            }
        }
        if ids.is_empty() {
            if !node.refs("Notes").is_empty() {
                node.replace_all("Notes", Vec::new());
            }
        } else {
            if node.child("Notes").is_none() {
                let after = node.position(|n| n.name == "Rhythm", 0).map(|at| at + 1);
                node.insert(after, Node::leaf("Notes", ""));
            }
            node.set_refs("Notes", &ids);
        }
        self.beats.emit(keep, node.xml())
    }

    fn chord(&mut self, node: &mut Node, beat: &Beat, track: Option<usize>) {
        let id = beat.chord_diagram.as_ref().and_then(|diagram| {
            let track = self.tracks.get_mut(track?)?;
            super::chords::item_id(track, diagram)
        });
        match id {
            Some(id) => match node.child_mut("Chord") {
                Some(chord) => *chord = Node::leaf("Chord", &id),
                None => {
                    let before = node.position(|n| n.name == "Rhythm", 0);
                    node.insert(before, Node::leaf("Chord", &id));
                }
            },
            None => node.replace_all("Chord", Vec::new()),
        }
    }

    fn bar(&mut self, index: usize, track: Option<usize>) -> i64 {
        let bar = &self.doc.bars[index];
        let written = self.new.bars.get(index).map(String::as_str);
        let written = written.unwrap_or_default();
        let found = self.source(bar.origin).and_then(|(source, id)| {
            let at = *source.bars.get(&u32::try_from(id).ok()?)?;
            let mut node = source.node("Bars", id)?;
            let base = match self.counterpart_bar(index) {
                Some(base) => base,
                None => source.base.bars.get(at)?,
            };
            if !same_content(base, written) {
                let base = tree::row(base).ok()?;
                merge(&mut node, &base, &tree::row(written).ok()?, &SKIP);
            }
            let voices: Vec<_> = slots(&node, "Voices")
                .into_iter()
                .map(|voice| Some((source.node("Voices", voice)?, source.keep(voice))))
                .collect();
            let empty = source.imported.bars[at].voices.is_empty();
            Some((node, source.keep(id), voices, empty))
        });
        let (mut node, keep, mut voices, empty) = found.unwrap_or_else(|| {
            let node = tree::row(written).unwrap_or_default();
            (node, None, Vec::new(), false)
        });
        let old = node.refs("Voices");
        // A bar without voices was written with a rest, which the file did not have.
        if !(bar.voices.is_empty() && empty) {
            let count = if bar.voices.is_empty() {
                self.new.voice_count(index)
            } else {
                bar.voices.len()
            };
            let ids: Vec<i64> = (0..count)
                .map(|y| {
                    let source = voices.get_mut(y).and_then(Option::take);
                    self.voice(index, y, track, source)
                })
                .collect();
            let list = if old.iter().filter(|id| **id >= 0).count() == ids.len() {
                let mut ids = ids.into_iter();
                old.iter()
                    .map(|slot| match slot {
                        0.. => ids.next().unwrap_or(-1),
                        _ => *slot,
                    })
                    .collect()
            } else {
                let mut list = ids;
                list.resize(list.len().max(4), -1);
                list
            };
            node.set_refs("Voices", &list);
        }
        self.bars.emit(keep, node.xml())
    }

    fn voice(
        &mut self,
        bar: usize,
        voice: usize,
        track: Option<usize>,
        source: Option<(Node, Option<i64>)>,
    ) -> i64 {
        let (mut node, keep) = source.unwrap_or_else(|| {
            let written = self.new.voice(bar, voice).unwrap_or_default();
            (tree::row(written).unwrap_or_default(), None)
        });
        let ids: Vec<i64> = match self.doc.bars[bar].voices.get(voice) {
            Some(current) => current
                .beats
                .iter()
                .enumerate()
                .map(|(z, beat)| {
                    let at = (bar, voice, z);
                    self.beat(beat, &Place { at, track })
                })
                .collect(),
            // A bar without voices gets a rest, as the writer gives it.
            None => {
                let id = i64::from(self.doc.bars[bar].id);
                let time = self
                    .doc
                    .master_bars
                    .iter()
                    .find(|m| m.bar_ids.iter().any(|b| i64::from(*b) == id))
                    .map_or((4, 4), |m| m.time);
                self.rest_beats(time)
            }
        };
        node.set_refs("Beats", &ids);
        self.voices.emit(keep, node.xml())
    }

    fn master_bars(&mut self) -> Vec<Node> {
        (0..self.doc.master_bars.len())
            .map(|x| {
                let written = self.new.master_bars[x].clone();
                let origin = self.doc.master_bars[x].origin;
                let patched = self.source(origin).and_then(|(source, id)| {
                    let mut node = source.master_bar(u32::try_from(id).ok()?)?.clone();
                    let base = self
                        .baseline
                        .master_bars
                        .iter()
                        .position(|m| source.primary && m.origin == origin)
                        .and_then(|at| self.written_baseline.master_bars.get(at))
                        .or_else(|| source.base.master_bars.get(usize::try_from(id).ok()?))?;
                    merge(&mut node, base, &written, &SKIP);
                    strip_removed(&mut node, base, &written);
                    Some(node)
                });
                let mut node = patched.unwrap_or(written);
                let list = self.bar_list(x);
                node.set_refs("Bars", &list);
                node
            })
            .collect()
    }
}

/// Every element the master bars of a score lead to, by table.
fn reachable(source: &Source) -> BTreeMap<&'static str, Vec<i64>> {
    let mut found: BTreeMap<&'static str, Vec<i64>> = BTreeMap::new();
    for master in source
        .tree()
        .into_iter()
        .flat_map(|t| rows(t, "MasterBars"))
    {
        found.entry("Bars").or_default().extend(master.refs("Bars"));
    }
    for (table, list, next) in [
        ("Bars", "Voices", "Voices"),
        ("Voices", "Beats", "Beats"),
        ("Beats", "Notes", "Notes"),
    ] {
        let (mut children, mut rhythms) = (Vec::new(), Vec::new());
        for &id in found.get(table).into_iter().flatten() {
            let Some(node) = source.node(table, id) else {
                continue;
            };
            children.extend(node.refs(list));
            if table == "Beats" {
                let rhythm = node.child("Rhythm").and_then(|r| r.attr("ref"));
                rhythms.extend(rhythm.and_then(|id| id.parse::<i64>().ok()));
            }
        }
        found.insert(next, children);
        if table == "Beats" {
            found.insert("Rhythms", rhythms);
        }
    }
    found
}

/// Whether two generated elements differ at most in their own id.
fn same_content(one: &str, other: &str) -> bool {
    let body = |xml: &str| xml.split_once('>').map(|(_, body)| body.to_string());
    body(one) == body(other)
}

fn write_placed(doc: &Document, lyrics: &Placed) -> String {
    let lyrics = lyrics
        .iter()
        .map(|(at, verses)| (*at, verses.iter().map(String::as_str).collect()))
        .collect();
    super::write::write_placed(doc, &lyrics)
}

/// What a caller's edit is compared with in place of the file's own rendering.
struct Against {
    baseline: Arc<Document>,
    cells: Document,
    written: Generated,
    new: String,
    automations: Vec<Automation>,
}

/// The score of `doc`, written into the score of `primary`.
pub(super) fn patch(
    doc: &Document,
    primary: &SourceState,
    donors: &[&SourceState],
) -> Result<String> {
    patch_against(doc, primary, donors, None)
}

/// [`patch`], comparing with the caller's baseline rather than with what the
/// score was read as.
pub(super) fn patch_edits(
    plan: Plan,
    baseline: &Document,
    primary: &SourceState,
    donors: &[&SourceState],
) -> Result<String> {
    let written = Generated::new(&write_placed(&plan.cells, &plan.cells_lyrics))?;
    let new = write_placed(&plan.current, &plan.current_lyrics);
    let against = Against {
        baseline: Arc::new(baseline.clone()),
        cells: plan.cells,
        written,
        new,
        automations: plan.automations,
    };
    patch_against(&plan.current, primary, donors, Some(against))
}

fn patch_against(
    doc: &Document,
    primary: &SourceState,
    donors: &[&SourceState],
    against: Option<Against>,
) -> Result<String> {
    let mut sources = vec![Source::new(primary, true)?];
    for donor in donors {
        sources.push(Source::new(donor, false)?);
    }
    let used = reachable(&sources[0]);
    let table = |name: &'static str| {
        let ids = used.get(name).map(Vec::as_slice).unwrap_or_default();
        let rows = sources[0].rows.get(name).cloned().unwrap_or_default();
        Table::new(name, rows, ids)
    };
    let (bars, voices, beats, notes, rhythms) = (
        table("Bars"),
        table("Voices"),
        table("Beats"),
        table("Notes"),
        table("Rhythms"),
    );
    let (baseline, cells, new, automations) = match against {
        Some(against) => (
            against.baseline,
            Some((against.cells, against.written)),
            against.new,
            Some((Arc::clone(&sources[0].imported), against.automations)),
        ),
        None => {
            let new = super::write::write(doc);
            (Arc::clone(&sources[0].imported), None, new, None)
        }
    };
    let written_baseline = match &cells {
        Some(_) => Generated::new(&super::write::write(&baseline))?,
        None => Generated::new(&primary.baseline)?,
    };
    let mut patch = Patch {
        doc,
        new: Generated::new(&new)?,
        lyrics_kept: doc.lyrics == baseline.lyrics,
        baseline,
        written_baseline,
        cells,
        sources,
        tracks: Vec::new(),
        bars,
        voices,
        beats,
        notes,
        rhythms,
        bar_index: doc
            .bars
            .iter()
            .enumerate()
            .map(|(i, bar)| (bar.id, i))
            .collect(),
    };
    patch.tracks = patch.tracks();
    let master_bars = patch.master_bars();

    let mut root = patch.primary().tree().cloned().unwrap_or_default();
    if let Some(score) = root.child_mut("Score") {
        let base = patch.written_baseline.root.child("Score");
        if let (Some(base), Some(new)) = (base, patch.new.root.child("Score")) {
            merge(score, base, new, &SKIP);
        }
    }
    let ids = |doc: &Document| doc.tracks.iter().map(|t| t.id).collect::<Vec<_>>();
    if ids(doc) != ids(&patch.baseline) {
        let list: Vec<i64> = patch
            .tracks
            .iter()
            .filter_map(|t| t.id().map(i64::from))
            .collect();
        if let Some(master) = root.child_mut("MasterTrack") {
            if master.child("Tracks").is_some() {
                master.set_refs("Tracks", &list);
            }
        }
    }
    // For a caller's edit the file's own automations are the ones to compare
    // with, and `now` says what they became.
    let (was, now) = match automations {
        Some((file, list)) => {
            let ids = patch.tracks.iter().map(Node::id).collect::<Vec<_>>();
            on_file(&file, doc, list, &ids)
        }
        None => ((*patch.baseline).clone(), doc.clone()),
    };
    // Automations need a `<MasterTrack>` with content to be written into.
    let edited = now.tempo_map != was.tempo_map || now.automations() != was.automations();
    if let Some(master) = patch.new.root.child("MasterTrack").filter(|_| edited) {
        match root.child_mut("MasterTrack") {
            Some(old) if old.nodes().next().is_none() => *old = master.clone(),
            Some(_) => {}
            None => {
                let before = root.position(|n| n.name == "Tracks", 0);
                root.insert(before, master.clone());
            }
        }
    }
    if let Some(tracks) = root.child_mut("Tracks") {
        tracks.replace_all("Track", std::mem::take(&mut patch.tracks));
    }
    if let Some(list) = root.child_mut("MasterBars") {
        list.replace_all("MasterBar", master_bars);
    }
    for table in [
        patch.bars,
        patch.voices,
        patch.beats,
        patch.notes,
        patch.rhythms,
    ] {
        table.write_into(&mut root);
    }

    // The declaration and whatever else surrounds the root stays as it was.
    let mut document = std::mem::take(&mut patch.sources[0].document);
    if let Some(old) = document.child_mut("GPIF") {
        *old = root;
    }
    super::automations::patch(&document.xml(), &was, &now)
        .ok_or_else(|| Error::Malformed("the score has no place for an automation".into()))
}

#[cfg(test)]
#[path = "patch_test.rs"]
mod tests;
