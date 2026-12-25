//! Turns a caller's `baseline` and `current` documents into what the patch
//! writes: `current` with every element in its source voice, and, position by
//! position, the baseline element each of its elements is compared with.

use std::cell::OnceCell;
use std::collections::{HashMap, HashSet};

use super::edits_automations;
use super::edits_holders::{At, Holders};
use super::edits_pairs::{said, EditsError, Renderings};
use super::edits_rests::{plain_rests, remaining};
use super::edits_time::{add, after_beat, earlier, starts, Anchors, Due, Time, START};
use crate::error::{Error, Result};
use crate::model::{
    Automation, Bar, Beat, Document, Note, NoteValue, Origin, Rhythm, SourceState, Track, Voice,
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

/// A note on its way back to its voice, with what it is compared with.
type Moved<'a> = (Note, Option<&'a Note>, Due);

/// A beat of the source: bar, voice, beat.
type InScore = (usize, usize, usize);

/// The bars of a document in score order, then those no master bar names, each
/// with its master bar and track number.
pub(super) fn score_order(doc: &Document) -> Vec<(usize, usize, usize)> {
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
    notes: Vec<(Note, Note, Option<Due>)>,
    /// Whether the file's own length stands where the caller did not change it.
    own_length: bool,
    /// Where the caller has a beat that is new or changed its length.
    onset: Option<Time>,
    /// The time a beat the file does not have this way takes in the bar.
    takes: Option<(Time, Time)>,
    /// Where in the file's voice a rest stands that the caller was not shown
    /// and that says nothing but silence.
    silence: Option<(Time, Time)>,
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
            own_length: true,
            onset: None,
            takes: None,
            silence: None,
            lyrics: (None, None),
        }
    }

    fn push(&mut self, note: Note, base: Option<&Note>, due: Option<Due>) {
        let base = base.cloned().unwrap_or_else(|| Note {
            origin: None,
            ..note.clone()
        });
        self.notes.push((note, base, due));
    }

    fn split(mut self) -> (Beat, Beat) {
        // The patch keeps the file's length where both say the same, so the
        // other side says something else where the caller's length counts.
        if !self.own_length && self.base.rhythm == self.current.rhythm {
            let value = match self.current.rhythm.value {
                NoteValue::Whole => NoteValue::Half,
                _ => NoteValue::Whole,
            };
            self.base.rhythm = Rhythm::new(value);
        }
        let notes = self.notes.into_iter().map(|(now, was, _)| (now, was));
        (self.current.notes, self.base.notes) = notes.unzip();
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
    /// The score of the file, and its plain rests once they are asked for.
    payload: &'a str,
    plain: OnceCell<HashSet<u32>>,
}

impl<'a> Planner<'a> {
    fn new(source: &'a SourceState, baseline: &'a Document, current: &'a Document) -> Self {
        let imported = &source.imported;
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
            payload: &source.payload,
            plain: OnceCell::new(),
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

    /// A bar written with the voices `current` gives it: one with no element of
    /// the source to reconcile, or one the caller wants as shown.
    fn as_given(
        &self,
        bar: &Bar,
        base_bar: Option<&'a Bar>,
        lyrics: &mut (Placed, Placed),
    ) -> (Bar, Bar) {
        let mut counterparts = self.renderings.pair(bar, base_bar).into_iter();
        let mut base = bar.clone();
        for (y, (voice, out)) in bar.voices.iter().zip(&mut base.voices).enumerate() {
            out.beats.clear();
            for (z, (beat, (found, notes))) in voice.beats.iter().zip(&mut counterparts).enumerate()
            {
                let mut pair = Pair::new(beat, found);
                pair.own_length = false;
                for (note, was) in beat.notes.iter().zip(notes) {
                    pair.push(note.clone(), was, None);
                }
                pair.lyrics = self.verses(beat, found);
                place_lyrics(lyrics, (bar.id, y, z), &pair.lyrics);
                out.beats.push(pair.split().1);
            }
        }
        match base_bar {
            Some(was) => {
                base.clef.clone_from(&was.clef);
                base.extended_properties
                    .clone_from(&was.extended_properties);
            }
            None => base.origin = None,
        }
        (bar.clone(), base)
    }

    /// The time of the source beat at `at` of its bar, if it is a rest with
    /// nothing to it but silence.
    fn silence(
        &self,
        beat: &Beat,
        file: &[(usize, Time, &Beat)],
        (y, z): At,
    ) -> Option<(Time, Time)> {
        let lyrics = self.source_verses.contains_key(&std::ptr::from_ref(beat));
        let plain = beat.origin.is_some_and(|origin| {
            let rests = self.plain.get_or_init(|| plain_rests(self.payload));
            rests.contains(&origin.id)
        });
        if lyrics || !beat.notes.is_empty() || !plain {
            return None;
        }
        let (_, start, _) = *file.iter().filter(|b| b.0 == y).nth(z)?;
        Some((start, add(start, beat.rhythm.as_fraction())))
    }

    /// Cuts each unshown plain rest of a voice down to the time that nothing
    /// new or re-timed in the voice takes.
    fn give_way(&self, pairs: &mut Vec<(Option<At>, Pair)>) {
        let takes: Vec<(Time, Time)> = pairs.iter().filter_map(|p| p.1.takes).collect();
        let mut pieces: Vec<(Time, Pair)> = Vec::new();
        pairs.retain(|(_, pair)| {
            let left = pair.silence.and_then(|span| remaining(span, &takes));
            let Some(left) = left else {
                return true;
            };
            pieces.extend(left.into_iter().map(|(start, rhythm)| {
                let rest = Beat {
                    rhythm,
                    ..pair.current.clone()
                };
                (start, Pair::new(&rest, Some(&pair.base)))
            }));
            false
        });
        pieces.sort_by(|a, b| earlier(&a.0, &b.0));
        for (start, piece) in pieces {
            let mut time = START;
            let at = pairs.iter().position(|(_, pair)| {
                let found = !earlier(&time, &start).is_lt();
                let notes = pair.notes.iter().map(|(note, ..)| note);
                time = after_beat(time, notes, self.written_rhythm(pair));
                found
            });
            pairs.insert(at.unwrap_or(pairs.len()), (None, piece));
        }
    }

    /// How long the saved beat is: an unchanged length stays the file's.
    fn written_rhythm(&self, pair: &Pair) -> Rhythm {
        let unchanged = pair.own_length
            && pair.base.origin.is_some()
            && pair.base.rhythm == pair.current.rhythm;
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

    /// The bar as the patch writes it and the one it is compared with. `own`
    /// is false for a bar that stands where the file does not have it, and
    /// `fits` turns false when something would not be saved where it was put.
    fn bar(
        &self,
        bar: &Bar,
        base_bar: Option<&'a Bar>,
        own: bool,
        fits: &mut bool,
        lyrics: &mut (Placed, Placed),
    ) -> (Bar, Bar) {
        let source = bar.origin.and_then(|origin| self.read.bars.get(&origin));
        let (Some(&source), Some(base_bar)) = (source, base_bar) else {
            return self.as_given(bar, base_bar, lyrics);
        };
        // An unedited bar is the source bar, whatever the caller's model lost.
        let sung = |bar: &Bar, verses: &Verses| -> Vec<Option<Vec<String>>> {
            let beats = bar.voices.iter().flat_map(|voice| &voice.beats);
            beats
                .map(|beat| verses.get(&std::ptr::from_ref(beat)).cloned())
                .collect()
        };
        // A copy of the bar is the file's bar again, so `own` does not matter.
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
            return (kept, base);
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

        let counterparts = self.renderings.pair(bar, Some(base_bar));
        // Each beat with its voice in the caller's document and its start there.
        let current = starts(bar);
        let anchors = Anchors::new(source, base_bar);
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
            // A beat that stands in the file as the caller has it.
            let stands = own && claim.is_some();
            pair.own_length = stands && found.and_then(|b| anchors.beat(b)) == Some(start);
            pair.onset = (changed[i] || filler[i] || !own).then_some(start);
            pair.takes = (changed[i] || filler[i])
                .then(|| (start, after_beat(start, &beat.notes, beat.rhythm)));
            pair.lyrics = self.verses(beat, found);
            for (note, was) in beat.notes.iter().zip(notes) {
                let taken = claim.is_some_and(|at| holders.take(at, note.origin));
                let elsewhere = !taken
                    && note.origin.is_some()
                    && found.is_some_and(|b| b.notes.iter().any(|n| n.origin == note.origin));
                let due = match was.and_then(|was| anchors.note(was)) {
                    Some((before, file)) if stands => Due::shifted(file, before, start),
                    _ => Due::at(start),
                };
                if elsewhere {
                    merged.push((pairs.len(), note.clone(), was, due));
                } else {
                    pair.push(note.clone(), was, Some(due));
                }
            }
            pairs.push((voice, claim, pair));
        }

        holders.keep_unshown_beats();
        // A merged note goes back to the beat that holds it in another voice.
        let mut moved: HashMap<At, Vec<Moved>> = HashMap::new();
        for (pair, note, was, due) in merged {
            match holders.holder(note.origin, pairs[pair].0) {
                Some(at) => moved.entry(at).or_default().push((note, was, due)),
                None => pairs[pair].2.push(note, was, Some(due)),
            }
        }
        holders.keep_unshown_notes();

        let count = source.voices.len();
        let count = pairs.iter().fold(count, |count, p| count.max(p.0 + 1));
        let mut voices: Vec<Vec<(Option<At>, Pair)>> = (0..count).map(|_| Vec::new()).collect();
        for (voice, claim, pair) in pairs {
            voices[voice].push((claim, pair));
        }
        let file = starts(source);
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
                        kept.silence = self.silence(beat, &file, (y, z));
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
                        pair.push(note.clone(), Some(note), None);
                    }
                }
                for (note, was, due) in moved.remove(&(y, z)).unwrap_or_default() {
                    pair.push(note, was, Some(due));
                }
                pair.notes.sort_by_key(|(note, ..)| order_in(beat, note));
            }
        }

        for pairs in &mut voices {
            self.give_way(pairs);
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
            let mut time = START;
            for (z, (_, pair)) in pairs.iter().enumerate() {
                let beat = pair.onset.map(Due::at);
                let notes = pair.notes.iter().filter_map(|(.., due)| *due);
                *fits &= beat.into_iter().chain(notes).all(|due| due.met(time));
                // A pair holds its notes apart from its beats.
                let notes = pair.notes.iter().map(|(note, ..)| note);
                time = after_beat(time, notes, self.written_rhythm(pair));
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
        (now, was)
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

pub(super) fn plan(
    source: &SourceState,
    baseline: &Document,
    current: &Document,
    as_shown: &[(usize, usize)],
) -> Result<Plan> {
    let planner = Planner::new(source, baseline, current);
    let mut lyrics = (Placed::new(), Placed::new());
    let mut now = current.clone();
    let mut cells = current.clone();
    cells.tracks = base_tracks(baseline, current);
    cells.lyrics.clone_from(&baseline.lyrics);
    cells.key = baseline.key;
    let mut misplaced = Vec::new();
    // The places of the file that a bar already stands in: a second one is a copy.
    let mut taken = HashSet::new();
    for (i, master, track) in score_order(current) {
        let bar = &current.bars[i];
        let at = current.master_bars.get(master).and_then(|m| m.origin);
        let at = at.zip(current.tracks.get(track).and_then(|t| t.origin));
        let base_bar = planner.base_bar(bar, at);
        let own = at.is_some_and(|at| {
            let held = planner.placed.get(&at);
            held.is_some_and(|held| held.origin == bar.origin) && taken.insert(at)
        });
        let place = (master + 1, track + 1);
        let (written, base) = if as_shown.contains(&place) {
            planner.as_given(bar, base_bar, &mut lyrics)
        } else {
            let mut fits = true;
            let found = planner.bar(bar, base_bar, own, &mut fits, &mut lyrics);
            if !fits {
                misplaced.push(place);
            }
            found
        };
        now.bars[i] = written;
        cells.bars[i] = base;
    }
    if !misplaced.is_empty() {
        misplaced.sort_unstable();
        let error = EditsError::Misplaced { bars: misplaced };
        return Err(Error::format("gp", error));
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

#[cfg(test)]
#[path = "edits_shown_test.rs"]
mod shown_tests;
