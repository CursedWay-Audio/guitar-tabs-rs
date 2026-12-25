//! Turns a caller's `baseline` and `current` documents into what the patch
//! writes: `current` with every element in its source voice, and, position by
//! position, the baseline element each of its elements is compared with.

use std::collections::{HashMap, HashSet};

use crate::error::{Error, Result};
use crate::model::{Bar, Beat, Document, Note, Origin, SourceState, Track, Voice};

/// The documents the patch compares. `current` and `cells` have the same bars,
/// voices, beats and notes; an element of `cells` without an origin has no
/// counterpart in the baseline.
pub(super) struct Plan {
    pub(super) current: Document,
    pub(super) cells: Document,
}

/// A beat of one bar: voice, beat.
type At = (usize, usize);
/// A note of one bar: voice, beat, note.
type At3 = (usize, usize, usize);
/// A beat of the source: bar, voice, beat.
type InScore = (usize, usize, usize);

/// The bars of a document in score order, then those no master bar names, each
/// with its master bar and track number.
fn score_order(doc: &Document) -> Vec<(usize, usize, usize)> {
    let index: HashMap<i64, usize> = doc
        .bars
        .iter()
        .enumerate()
        .map(|(i, bar)| (i64::from(bar.id), i))
        .collect();
    let mut seen = HashSet::new();
    let mut order = Vec::new();
    for (m, master) in doc.master_bars.iter().enumerate() {
        for (t, id) in master.bar_ids.iter().enumerate() {
            if let Some(&i) = index.get(&i64::from(*id)) {
                if seen.insert(i) {
                    order.push((i, m, t));
                }
            }
        }
    }
    order.extend(
        (0..doc.bars.len())
            .filter(|i| !seen.contains(i))
            .map(|i| (i, 0, 0)),
    );
    order
}

/// A beat without the ids, to tell whether two say the same.
fn said(beat: &Beat) -> Beat {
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

fn said_bar(bar: &Bar) -> (Option<&str>, Vec<Vec<Beat>>) {
    let voices = bar
        .voices
        .iter()
        .map(|voice| voice.beats.iter().map(said).collect())
        .collect();
    (bar.clef.as_deref(), voices)
}

/// The elements of one kind that share an origin.
struct Uses<'a, T> {
    baseline: HashMap<Origin, Vec<&'a T>>,
    /// Those whose baseline uses differ.
    differing: HashSet<Origin>,
    /// How many of each the current document holds.
    current: HashMap<Origin, usize>,
    /// How many of them were paired so far.
    paired: HashMap<Origin, usize>,
}

impl<'a, T: PartialEq> Uses<'a, T> {
    fn new(baseline: impl Iterator<Item = (Origin, &'a T)>, said: impl Fn(&T) -> T) -> Self {
        let mut map: HashMap<Origin, Vec<&T>> = HashMap::new();
        for (origin, element) in baseline {
            map.entry(origin).or_default().push(element);
        }
        let differing = map
            .iter()
            .filter(|(_, list)| {
                list.len() > 1 && {
                    let first = said(list[0]);
                    list.iter().any(|other| said(other) != first)
                }
            })
            .map(|(origin, _)| *origin)
            .collect();
        Self {
            baseline: map,
            differing,
            current: HashMap::new(),
            paired: HashMap::new(),
        }
    }

    /// The baseline element the next current use of `origin` is compared with.
    /// `None` when the baseline has none; `Err` when it has several that differ
    /// and the current document holds another number of them.
    fn pair(&mut self, origin: Origin) -> std::result::Result<Option<&'a T>, (usize, usize)> {
        let Some(list) = self.baseline.get(&origin) else {
            return Ok(None);
        };
        let next = self.paired.entry(origin).or_insert(0);
        let at = *next;
        *next += 1;
        if !self.differing.contains(&origin) {
            return Ok(Some(list[0]));
        }
        let now = self.current.get(&origin).copied().unwrap_or(0);
        if now != list.len() {
            return Err((list.len(), now));
        }
        Ok(list.get(at).copied())
    }
}

fn beats(doc: &Document) -> impl Iterator<Item = &Beat> {
    score_order(doc)
        .into_iter()
        .flat_map(|(i, ..)| &doc.bars[i].voices)
        .flat_map(|voice| &voice.beats)
}

/// The elements of the source, by origin.
struct Read<'a> {
    bars: HashMap<Origin, &'a Bar>,
    beats: HashMap<Origin, InScore>,
}

impl<'a> Read<'a> {
    fn new(doc: &'a Document) -> Self {
        let mut read = Self {
            bars: HashMap::new(),
            beats: HashMap::new(),
        };
        for (x, bar) in doc.bars.iter().enumerate() {
            if let Some(origin) = bar.origin {
                read.bars.entry(origin).or_insert(bar);
            }
            for (y, voice) in bar.voices.iter().enumerate() {
                for (z, beat) in voice.beats.iter().enumerate() {
                    if let Some(origin) = beat.origin {
                        read.beats.entry(origin).or_insert((x, y, z));
                    }
                }
            }
        }
        read
    }
}

/// One beat of the current document with the baseline one it is compared with.
struct Pair {
    current: Beat,
    base: Beat,
    /// The notes of both, together so that they keep their places.
    notes: Vec<(Note, Note)>,
}

impl Pair {
    fn new(current: &Beat, base: Option<&Beat>) -> Self {
        let empty = |beat: &Beat| Beat {
            notes: Vec::new(),
            ..beat.clone()
        };
        // Without a counterpart the base has no origin.
        let base = base.map(empty).unwrap_or_else(|| Beat {
            origin: None,
            ..empty(current)
        });
        Self {
            current: empty(current),
            base,
            notes: Vec::new(),
        }
    }

    fn push(&mut self, note: Note, base: Option<&Note>) {
        let base = base.cloned().unwrap_or_else(|| Note {
            origin: None,
            ..note.clone()
        });
        self.notes.push((note, base));
    }

    fn split(mut self) -> (Beat, Beat) {
        (self.current.notes, self.base.notes) = self.notes.into_iter().unzip();
        (self.current, self.base)
    }
}

/// The uses of source elements in one bar, and which of them the current
/// document holds. A score refers to one element for every use that says the
/// same, so they are counted one by one.
struct Holders<'a> {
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
    kept: HashSet<At>,
    kept_notes: HashSet<At3>,
}

fn counted(origins: impl Iterator<Item = Origin>) -> HashMap<Origin, usize> {
    let mut out = HashMap::new();
    for origin in origins {
        *out.entry(origin).or_insert(0) += 1;
    }
    out
}

impl<'a> Holders<'a> {
    fn new(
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
    fn claim(&mut self, origin: Option<Origin>) -> (Option<At>, Option<usize>) {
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
    fn take(&mut self, at: At, origin: Option<Origin>) -> bool {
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
    fn holder(&mut self, origin: Option<Origin>, voice: usize) -> Option<At> {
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

    fn keep_unshown_beats(&mut self) {
        for (origin, uses) in &self.beats {
            let shown = self.shown_beats.get(origin).copied().unwrap_or(0);
            let claimed = uses.iter().filter(|at| self.claimed.contains(at)).count();
            let unshown = uses.len().saturating_sub(shown.max(claimed));
            let free = uses.iter().rev().filter(|at| !self.claimed.contains(at));
            self.kept.extend(free.take(unshown));
        }
    }

    fn keep_unshown_notes(&mut self) {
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

struct Planner<'a> {
    read: Read<'a>,
    beats: Uses<'a, Beat>,
    notes: Uses<'a, Note>,
    baseline_bars: HashMap<Origin, &'a Bar>,
    /// The baseline bar of each master bar and track the file holds. One bar
    /// of the file may be played in several places, and rendered differently.
    placed: HashMap<(Origin, Origin), &'a Bar>,
}

/// Bar and track numbers, from one, for an error.
fn ambiguous(place: (usize, usize), what: &str, counts: (usize, usize)) -> Error {
    Error::Malformed(format!(
        "bar {}, track {}: the baseline holds {} different {what}s of one origin \
         and the current document {}, so they cannot be told apart",
        place.0 + 1,
        place.1 + 1,
        counts.0,
        counts.1
    ))
}

impl<'a> Planner<'a> {
    fn new(imported: &'a Document, baseline: &'a Document, current: &'a Document) -> Self {
        let notes = |doc: &'a Document| beats(doc).flat_map(|beat| &beat.notes);
        let by_beat = beats(baseline).filter_map(|b| Some((b.origin?, b)));
        let by_note = notes(baseline).filter_map(|n| Some((n.origin?, n)));
        let mut beat_uses = Uses::new(by_beat, said);
        let mut note_uses = Uses::new(by_note, said_note);
        for origin in beats(current).filter_map(|beat| beat.origin) {
            *beat_uses.current.entry(origin).or_insert(0) += 1;
        }
        for origin in notes(current).filter_map(|note| note.origin) {
            *note_uses.current.entry(origin).or_insert(0) += 1;
        }
        let mut baseline_bars = HashMap::new();
        for bar in &baseline.bars {
            if let Some(origin) = bar.origin {
                baseline_bars.entry(origin).or_insert(bar);
            }
        }
        let placed = score_order(baseline)
            .into_iter()
            .filter_map(|(i, m, t)| {
                let master = baseline.master_bars.get(m)?.origin?;
                let track = baseline.tracks.get(t)?.origin?;
                Some(((master, track), &baseline.bars[i]))
            })
            .collect();
        Self {
            placed,
            read: Read::new(imported),
            beats: beat_uses,
            notes: note_uses,
            baseline_bars,
        }
    }

    /// The baseline counterpart of a current beat, and of each of its notes.
    fn pair(
        &mut self,
        beat: &Beat,
        place: (usize, usize),
    ) -> Result<(Option<&'a Beat>, Vec<Option<&'a Note>>)> {
        let base = match beat.origin {
            Some(origin) => self
                .beats
                .pair(origin)
                .map_err(|counts| ambiguous(place, "beat", counts))?,
            None => None,
        };
        let mut own = HashMap::<Origin, usize>::new();
        let notes = beat
            .notes
            .iter()
            .map(|note| {
                let Some(origin) = note.origin else {
                    return Ok(None);
                };
                let at = own.entry(origin).or_insert(0);
                let found = base.and_then(|base| {
                    base.notes
                        .iter()
                        .filter(|n| n.origin == Some(origin))
                        .nth(*at)
                });
                *at += 1;
                match found {
                    Some(found) => Ok(Some(found)),
                    None => self
                        .notes
                        .pair(origin)
                        .map_err(|counts| ambiguous(place, "note", counts)),
                }
            })
            .collect::<Result<_>>()?;
        Ok((base, notes))
    }

    /// A bar with no element of the source to reconcile: its voices stay as given.
    fn as_given(
        &mut self,
        bar: &Bar,
        base_bar: Option<&Bar>,
        place: (usize, usize),
    ) -> Result<(Bar, Bar)> {
        let mut base = bar.clone();
        for (voice, out) in bar.voices.iter().zip(&mut base.voices) {
            out.beats.clear();
            for beat in &voice.beats {
                let (found, notes) = self.pair(beat, place)?;
                let mut pair = Pair::new(beat, found);
                for (note, was) in beat.notes.iter().zip(notes) {
                    pair.push(note.clone(), was);
                }
                out.beats.push(pair.split().1);
            }
        }
        match base_bar.map(|base| base.clef.clone()) {
            Some(clef) => base.clef = clef,
            None => base.origin = None,
        }
        Ok((bar.clone(), base))
    }

    /// The baseline bar at the same place of the file, or else of the same
    /// bar of the file.
    fn base_bar(&self, bar: &Bar, place: Option<(Origin, Origin)>) -> Option<&'a Bar> {
        let origin = bar.origin?;
        place
            .and_then(|place| self.placed.get(&place).copied())
            .filter(|base| base.origin == Some(origin))
            .or_else(|| self.baseline_bars.get(&origin).copied())
    }

    /// The bar as the patch writes it and the one it is compared with.
    fn bar(
        &mut self,
        bar: &Bar,
        base_bar: Option<&'a Bar>,
        place: (usize, usize),
    ) -> Result<(Bar, Bar)> {
        let source = bar.origin.and_then(|origin| self.read.bars.get(&origin));
        let (Some(&source), Some(base_bar)) = (source, base_bar) else {
            return self.as_given(bar, base_bar, place);
        };
        // An unedited bar is the source bar, whatever the caller's model lost.
        if said_bar(base_bar) == said_bar(bar) {
            // The pairs are still counted, so that the next bar gets the next ones.
            for beat in bar.voices.iter().flat_map(|voice| &voice.beats) {
                self.pair(beat, place)?;
            }
            let mut kept = bar.clone();
            kept.voices = source.voices.clone();
            let mut base = kept.clone();
            base.clef.clone_from(&base_bar.clef);
            return Ok((kept, base));
        }

        // What the baseline holds in this bar: a use of a source element beyond
        // that was not shown to the caller, even when another one was.
        let shown = || base_bar.voices.iter().flat_map(|voice| &voice.beats);
        let mut holders = Holders::new(
            source,
            shown().filter_map(|beat| beat.origin),
            shown()
                .flat_map(|beat| &beat.notes)
                .filter_map(|n| n.origin),
        );
        // Beats the baseline holds without an origin, such as rests that fill a bar.
        let mut filled: Vec<Beat> = shown()
            .filter(|beat| beat.origin.is_none())
            .map(said)
            .collect();

        let mut pairs: Vec<(usize, Option<At>, Pair)> = Vec::new();
        // Notes the baseline has on a beat that the source beat of it does not.
        let mut merged = Vec::new();
        for beat in bar.voices.iter().flat_map(|voice| &voice.beats) {
            if beat.origin.is_none() {
                let same = said(beat);
                if let Some(at) = filled.iter().position(|other| *other == same) {
                    filled.remove(at);
                    continue;
                }
            }
            let (found, notes) = self.pair(beat, place)?;
            let (claim, voice) = holders.claim(beat.origin);
            let voice = voice.unwrap_or_else(|| {
                let elsewhere = beat.origin.and_then(|o| self.read.beats.get(&o));
                elsewhere
                    .map(|&(_, y, _)| y)
                    .filter(|y| *y < source.voices.len())
                    .unwrap_or(0)
            });
            let mut pair = Pair::new(beat, found);
            for (note, was) in beat.notes.iter().zip(notes) {
                let own = claim.is_some_and(|at| holders.take(at, note.origin));
                let elsewhere = !own
                    && note.origin.is_some()
                    && found.is_some_and(|b| b.notes.iter().any(|n| n.origin == note.origin));
                if elsewhere {
                    merged.push((pairs.len(), note.clone(), was));
                } else {
                    pair.push(note.clone(), was);
                }
            }
            pairs.push((voice, claim, pair));
        }

        holders.keep_unshown_beats();
        // A merged note goes back to the beat that holds it in another voice.
        let mut moved: HashMap<At, Vec<(Note, Option<&Note>)>> = HashMap::new();
        for (pair, note, was) in merged {
            match holders.holder(note.origin, pairs[pair].0) {
                Some(at) => moved.entry(at).or_default().push((note, was)),
                None => pairs[pair].2.push(note, was),
            }
        }
        holders.keep_unshown_notes();

        let count = source.voices.len();
        let count = pairs.iter().fold(count, |count, p| count.max(p.0 + 1));
        let mut voices: Vec<Vec<(Option<At>, Pair)>> = (0..count).map(|_| Vec::new()).collect();
        for (voice, claim, pair) in pairs {
            voices[voice].push((claim, pair));
        }
        for (y, voice) in source.voices.iter().enumerate() {
            let mut after = 0;
            for (z, beat) in voice.beats.iter().enumerate() {
                let claimed = voices[y].iter().position(|p| p.0 == Some((y, z)));
                let at = match claimed {
                    Some(at) => at,
                    None if holders.kept.contains(&(y, z)) => {
                        // The same on both sides, so nothing of it is written anew.
                        voices[y].insert(after, (None, Pair::new(beat, Some(beat))));
                        after
                    }
                    None => continue,
                };
                after = at + 1;
                let pair = &mut voices[y][at].1;
                for (w, note) in beat.notes.iter().enumerate() {
                    if holders.kept_notes.contains(&(y, z, w)) {
                        pair.push(note.clone(), Some(note));
                    }
                }
                for (note, was) in moved.remove(&(y, z)).unwrap_or_default() {
                    pair.push(note, was);
                }
                pair.notes.sort_by_key(|(note, _)| order_in(beat, note));
            }
        }

        // A voice the edit emptied is left out when no later one needs its place.
        while voices.len() > 1
            && voices.last().is_some_and(Vec::is_empty)
            && source
                .voices
                .get(voices.len() - 1)
                .is_none_or(|voice| !voice.beats.is_empty())
        {
            voices.pop();
        }

        let (mut now, mut was) = (bar.clone(), bar.clone());
        (now.voices, was.voices) = voices
            .into_iter()
            .enumerate()
            .map(|(y, pairs)| {
                let id = y as u32;
                let (beats, base) = pairs.into_iter().map(|p| p.1.split()).unzip();
                (Voice { id, beats }, Voice { id, beats: base })
            })
            .unzip();
        was.clef.clone_from(&base_bar.clef);
        was.extended_properties
            .clone_from(&base_bar.extended_properties);
        Ok((now, was))
    }
}

/// Where a note stood on its source beat; new ones go last, in their order.
fn order_in(beat: &Beat, note: &Note) -> usize {
    note.origin
        .and_then(|origin| beat.notes.iter().position(|n| n.origin == Some(origin)))
        .unwrap_or(beat.notes.len())
}

/// The baseline track each current track is compared with.
fn base_tracks(baseline: &Document, current: &Document) -> Vec<Track> {
    current
        .tracks
        .iter()
        .map(|track| {
            let same = |other: &&Track| track.origin.is_some() && other.origin == track.origin;
            baseline.tracks.iter().find(same).unwrap_or(track).clone()
        })
        .collect()
}

pub(super) fn plan(source: &SourceState, baseline: &Document, current: &Document) -> Result<Plan> {
    let mut planner = Planner::new(&source.imported, baseline, current);
    let mut now = current.clone();
    let mut cells = current.clone();
    cells.tracks = base_tracks(baseline, current);
    cells.lyrics.clone_from(&baseline.lyrics);
    cells.key = baseline.key;
    for (i, master, track) in score_order(current) {
        let bar = &current.bars[i];
        let at = current.master_bars.get(master).and_then(|m| m.origin);
        let at = at.zip(current.tracks.get(track).and_then(|t| t.origin));
        let base_bar = planner.base_bar(bar, at);
        let (written, base) = planner.bar(bar, base_bar, (master, track))?;
        now.bars[i] = written;
        cells.bars[i] = base;
    }
    Ok(Plan {
        current: now,
        cells,
    })
}

#[cfg(test)]
#[path = "edits_test.rs"]
mod tests;
