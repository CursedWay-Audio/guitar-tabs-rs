//! Turns a caller's `baseline` and `current` documents into what the patch
//! writes: `current` with every element in its source voice, and, position by
//! position, the baseline element each of its elements is compared with.

use std::collections::{HashMap, HashSet};

use super::edits_automations;
use super::edits_holders::{At, Holders};
use super::edits_pairs::{said, EditsError, Renderings};
use crate::error::{Error, Result};
use crate::model::{
    Automation, Bar, Beat, Document, Note, Origin, Rhythm, SourceState, Technique, Track, Voice,
};

/// The documents the patch compares. `current` and `cells` have the same bars,
/// voices, beats and notes; an element of `cells` without an origin has no
/// counterpart in the baseline.
pub(super) struct Plan {
    pub(super) current: Document,
    pub(super) cells: Document,
    /// The lyrics of each beat of `current` and of `cells`: an element of the
    /// bar may stand elsewhere than in the caller's document.
    pub(super) current_lyrics: Placed,
    pub(super) cells_lyrics: Placed,
    /// What the file should hold after the edit, under `current`'s track ids.
    pub(super) automations: Vec<Automation>,
}

/// Verses by bar id, voice and beat.
pub(super) type Placed = HashMap<(u32, usize, usize), Vec<String>>;

/// The verses of each beat that has some.
type Verses = HashMap<*const Beat, Vec<String>>;

fn verses(doc: &Document) -> Verses {
    let mut out = Verses::new();
    let bars: HashMap<i64, &Bar> = doc.bars.iter().map(|b| (i64::from(b.id), b)).collect();
    for track in 0..doc.tracks.len() {
        for ((m, y, z), lines) in doc.lyrics_by_beat(track) {
            let id = doc.master_bars.get(m).and_then(|m| m.bar_ids.get(track));
            let beat = id
                .and_then(|id| bars.get(&i64::from(*id)))
                .and_then(|bar| bar.voices.get(y)?.beats.get(z));
            if let Some(beat) = beat {
                let lines = lines.into_iter().map(str::to_string).collect();
                out.insert(std::ptr::from_ref(beat), lines);
            }
        }
    }
    out
}

/// A part of a bar, as a fraction of a whole note.
type Time = (u64, u64);

fn gcd(a: u64, b: u64) -> u64 {
    if b == 0 {
        a.max(1)
    } else {
        gcd(b, a % b)
    }
}

/// `time` after `beat`, played for `rhythm`; a grace beat takes none.
fn after_beat((num, den): Time, beat: &Beat, rhythm: Rhythm) -> Time {
    let grace = beat
        .notes
        .iter()
        .flat_map(|note| &note.techniques)
        .any(|t| matches!(t, Technique::Grace { .. }));
    if grace {
        return (num, den);
    }
    let (a, b) = rhythm.as_fraction();
    let (num, den) = (num * b + a * den, den * b);
    let common = gcd(num, den);
    (num / common, den / common)
}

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

fn said_bar(bar: &Bar) -> (Option<&str>, Vec<Vec<Beat>>) {
    let voices = bar
        .voices
        .iter()
        .map(|voice| voice.beats.iter().map(said).collect())
        .collect();
    (bar.clef.as_deref(), voices)
}

/// The elements of the source, by origin.
struct Read<'a> {
    bars: HashMap<Origin, &'a Bar>,
    beats: HashMap<Origin, InScore>,
    rhythms: HashMap<Origin, Rhythm>,
}

impl<'a> Read<'a> {
    fn new(doc: &'a Document) -> Self {
        let mut read = Self {
            bars: HashMap::new(),
            beats: HashMap::new(),
            rhythms: HashMap::new(),
        };
        for (x, bar) in doc.bars.iter().enumerate() {
            if let Some(origin) = bar.origin {
                read.bars.entry(origin).or_insert(bar);
            }
            for (y, voice) in bar.voices.iter().enumerate() {
                for (z, beat) in voice.beats.iter().enumerate() {
                    if let Some(origin) = beat.origin {
                        read.beats.entry(origin).or_insert((x, y, z));
                        read.rhythms.entry(origin).or_insert(beat.rhythm);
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
    /// Where the caller has a beat that is new or changed its length.
    onset: Option<Time>,
    lyrics: (Option<Vec<String>>, Option<Vec<String>>),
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
            onset: None,
            lyrics: (None, None),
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

struct Planner<'a> {
    read: Read<'a>,
    renderings: Renderings<'a>,
    source_verses: Verses,
    current_verses: Verses,
    baseline_verses: Verses,
    baseline_bars: HashMap<Origin, &'a Bar>,
    /// The baseline bar of each master bar and track the file holds. One bar
    /// of the file may be played in several places, and rendered differently.
    placed: HashMap<(Origin, Origin), &'a Bar>,
}

impl<'a> Planner<'a> {
    fn new(imported: &'a Document, baseline: &'a Document, current: &'a Document) -> Self {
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
            renderings: Renderings::new(baseline),
            source_verses: verses(imported),
            current_verses: verses(current),
            baseline_verses: verses(baseline),
            baseline_bars,
        }
    }

    fn verses(
        &self,
        beat: &Beat,
        found: Option<&Beat>,
    ) -> (Option<Vec<String>>, Option<Vec<String>>) {
        let now = self.current_verses.get(&std::ptr::from_ref(beat));
        let was = found.and_then(|beat| self.baseline_verses.get(&std::ptr::from_ref(beat)));
        (now.cloned(), was.cloned())
    }

    /// A bar with no element of the source to reconcile: its voices stay as given.
    fn as_given(
        &self,
        bar: &Bar,
        base_bar: Option<&'a Bar>,
        place: (usize, usize),
        lyrics: &mut (Placed, Placed),
    ) -> Result<(Bar, Bar)> {
        let mut counterparts = self.renderings.pair(bar, base_bar, place)?.into_iter();
        let mut base = bar.clone();
        for (y, (voice, out)) in bar.voices.iter().zip(&mut base.voices).enumerate() {
            out.beats.clear();
            for (z, (beat, (found, notes))) in voice.beats.iter().zip(&mut counterparts).enumerate()
            {
                let mut pair = Pair::new(beat, found);
                for (note, was) in beat.notes.iter().zip(notes) {
                    pair.push(note.clone(), was);
                }
                pair.lyrics = self.verses(beat, found);
                place_lyrics(lyrics, (bar.id, y, z), &pair.lyrics);
                out.beats.push(pair.split().1);
            }
        }
        match base_bar.map(|base| base.clef.clone()) {
            Some(clef) => base.clef = clef,
            None => base.origin = None,
        }
        Ok((bar.clone(), base))
    }

    /// How long the saved beat is: an unchanged length stays the file's.
    fn written_rhythm(&self, pair: &Pair) -> Rhythm {
        let unchanged = pair.base.origin.is_some() && pair.base.rhythm == pair.current.rhythm;
        let own = pair.current.origin.and_then(|o| self.read.rhythms.get(&o));
        own.filter(|_| unchanged)
            .copied()
            .unwrap_or(pair.current.rhythm)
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
        &self,
        bar: &Bar,
        base_bar: Option<&'a Bar>,
        place: (usize, usize),
        lyrics: &mut (Placed, Placed),
    ) -> Result<(Bar, Bar)> {
        let source = bar.origin.and_then(|origin| self.read.bars.get(&origin));
        let (Some(&source), Some(base_bar)) = (source, base_bar) else {
            return self.as_given(bar, base_bar, place, lyrics);
        };
        // An unedited bar is the source bar, whatever the caller's model lost.
        let sung = |bar: &Bar, verses: &Verses| -> Vec<Option<Vec<String>>> {
            let beats = bar.voices.iter().flat_map(|voice| &voice.beats);
            beats
                .map(|beat| verses.get(&std::ptr::from_ref(beat)).cloned())
                .collect()
        };
        if said_bar(base_bar) == said_bar(bar)
            && sung(bar, &self.current_verses) == sung(base_bar, &self.baseline_verses)
        {
            let mut kept = bar.clone();
            kept.voices = source.voices.clone();
            for (y, voice) in source.voices.iter().enumerate() {
                for (z, beat) in voice.beats.iter().enumerate() {
                    let own = self.source_verses.get(&std::ptr::from_ref(beat)).cloned();
                    place_lyrics(lyrics, (bar.id, y, z), &(own.clone(), own));
                }
            }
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

        let counterparts = self.renderings.pair(bar, Some(base_bar), place)?;
        // Each beat with its voice in the caller's document and its start there.
        let mut current: Vec<(usize, Time, &Beat)> = Vec::new();
        for (y, voice) in bar.voices.iter().enumerate() {
            let mut time = (0, 1);
            for beat in &voice.beats {
                current.push((y, time, beat));
                time = after_beat(time, beat, beat.rhythm);
            }
        }
        let filler: Vec<bool> = current
            .iter()
            .map(|(.., beat)| {
                let same = said(beat);
                let at = filled.iter().position(|other| *other == same);
                beat.origin.is_none() && at.map(|at| filled.remove(at)).is_some()
            })
            .collect();
        let claims: Vec<_> = current
            .iter()
            .map(|(.., beat)| holders.claim(beat.origin))
            .collect();
        let changed: Vec<bool> = (0..current.len())
            .map(|i| {
                let rhythm = counterparts[i].0.map(|found| found.rhythm);
                let edited = rhythm.is_some_and(|rhythm| rhythm != current[i].2.rhythm);
                !filler[i] && (claims[i].0.is_none() || edited)
            })
            .collect();

        let mut pairs: Vec<(usize, Option<At>, Pair)> = Vec::new();
        // Notes the baseline has on a beat that the source beat of it does not.
        let mut merged = Vec::new();
        for (i, ((found, notes), claimed)) in counterparts.into_iter().zip(&claims).enumerate() {
            let (own_voice, start, beat) = current[i];
            // A rest that only fills the bar is left out, unless something new
            // or longer follows, which would otherwise start too early.
            let needed = (i + 1..current.len()).any(|j| current[j].0 == own_voice && changed[j]);
            if filler[i] && !needed {
                continue;
            }
            let &(claim, voice) = claimed;
            let voice = voice.unwrap_or_else(|| {
                let elsewhere = beat.origin.and_then(|o| self.read.beats.get(&o));
                elsewhere
                    .map(|&(_, y, _)| y)
                    .filter(|y| *y < source.voices.len())
                    .unwrap_or(0)
            });
            let mut pair = Pair::new(beat, found);
            pair.onset = (changed[i] || filler[i]).then_some(start);
            pair.lyrics = self.verses(beat, found);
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
                        let mut kept = Pair::new(beat, Some(beat));
                        let own = self.source_verses.get(&std::ptr::from_ref(beat)).cloned();
                        kept.lyrics = (own.clone(), own);
                        voices[y].insert(after, (None, kept));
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

        for (y, pairs) in voices.iter().enumerate() {
            let mut time = (0, 1);
            for (z, (_, pair)) in pairs.iter().enumerate() {
                if pair.onset.is_some_and(|onset| onset != time) {
                    let error = EditsError::Misplaced {
                        bar: place.0 + 1,
                        track: place.1 + 1,
                    };
                    return Err(Error::format("gp", error));
                }
                time = after_beat(time, &pair.current, self.written_rhythm(pair));
                place_lyrics(lyrics, (bar.id, y, z), &pair.lyrics);
            }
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

fn place_lyrics(
    lyrics: &mut (Placed, Placed),
    at: (u32, usize, usize),
    verses: &(Option<Vec<String>>, Option<Vec<String>>),
) {
    if let Some(now) = &verses.0 {
        lyrics.0.insert(at, now.clone());
    }
    if let Some(was) = &verses.1 {
        lyrics.1.insert(at, was.clone());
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
    let planner = Planner::new(&source.imported, baseline, current);
    let mut lyrics = (Placed::new(), Placed::new());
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
        let (written, base) = planner.bar(bar, base_bar, (master, track), &mut lyrics)?;
        now.bars[i] = written;
        cells.bars[i] = base;
    }
    Ok(Plan {
        current: now,
        cells,
        current_lyrics: lyrics.0,
        cells_lyrics: lyrics.1,
        automations: edits_automations::moved(&source.imported, baseline, current),
    })
}

#[cfg(test)]
#[path = "edits_test.rs"]
mod tests;
