//! The staves of a track the model does not hold.

use std::collections::HashMap;

use super::{Node, Patch};

impl Patch<'_> {
    /// A bar of a staff the model does not hold, copied with all it refers to.
    fn staff_bar(&mut self, source: usize, id: i64) -> i64 {
        let from = &self.sources[source];
        let Some(mut bar) = from.row("Bars", id).cloned() else {
            return -1;
        };
        let keep = from.keep(id);
        let voices: Vec<i64> = bar
            .refs("Voices")
            .into_iter()
            .map(|voice| self.staff_voice(source, voice))
            .collect();
        bar.set_refs("Voices", &voices);
        self.bars.emit(keep, bar)
    }

    fn staff_voice(&mut self, source: usize, id: i64) -> i64 {
        let from = &self.sources[source];
        let Some(mut voice) = from.row("Voices", id).cloned() else {
            return -1;
        };
        let keep = from.keep(id);
        let beats: Vec<i64> = voice
            .refs("Beats")
            .into_iter()
            .filter_map(|beat| self.staff_beat(source, beat))
            .collect();
        voice.set_refs("Beats", &beats);
        self.voices.emit(keep, voice)
    }

    fn staff_beat(&mut self, source: usize, id: i64) -> Option<i64> {
        let from = &self.sources[source];
        let mut beat = from.row("Beats", id)?.clone();
        let keep = from.keep(id);
        let rhythm: i64 = beat.child("Rhythm")?.attr("ref")?.parse().ok()?;
        let rhythm = match (from.keep(rhythm), from.row("Rhythms", rhythm)?.clone()) {
            (Some(id), node) => self.rhythms.keep(id, node),
            (None, node) => self.rhythms.shared(node),
        };
        let notes: Vec<i64> = beat
            .refs("Notes")
            .into_iter()
            .filter_map(|note| {
                let from = &self.sources[source];
                let node = from.row("Notes", note)?.clone();
                let keep = from.keep(note);
                Some(self.notes.emit(keep, node))
            })
            .collect();
        beat.child_mut("Rhythm")?
            .set_attr("ref", &rhythm.to_string());
        beat.set_refs("Notes", &notes);
        Some(self.beats.emit(keep, beat))
    }

    /// The bars of one master bar, one per staff.
    pub(super) fn bar_list(&mut self, x: usize) -> Vec<i64> {
        let master = &self.doc.master_bars[x];
        let index: HashMap<u32, usize> = self
            .doc
            .bars
            .iter()
            .enumerate()
            .map(|(i, bar)| (bar.id, i))
            .collect();
        let mut list = Vec::new();
        for (t, id) in master.bar_ids.clone().into_iter().enumerate() {
            let found = u32::try_from(id)
                .ok()
                .and_then(|id| index.get(&id).copied());
            let track = self.doc.tracks.get(t);
            list.push(found.map_or(i64::from(id), |i| self.bar(i, track.map(|_| t))));
            let Some(origin) = track.and_then(|track| track.origin) else {
                continue;
            };
            let Some(from) = self.sources.iter().position(|s| s.id == origin.source) else {
                continue;
            };
            let source = &self.sources[from];
            let Some(&old) = source.tracks.get(&origin.id) else {
                continue;
            };
            let staves = source.staves();
            let count = staves.get(old).copied().unwrap_or(1);
            let first: usize = staves.iter().take(old).sum();
            let own = self.doc.master_bars[x]
                .origin
                .filter(|master| master.source == origin.source)
                .and_then(|master| source.master_bar(master.id))
                .map(|master| master.refs("Bars"));
            for staff in 1..count {
                let bar = match own.as_ref().and_then(|refs| refs.get(first + staff)) {
                    Some(&bar) if bar >= 0 => self.staff_bar(from, bar),
                    Some(&bar) => bar,
                    None => self.rest_bar(x),
                };
                list.push(bar);
            }
        }
        list
    }

    /// An empty bar for a staff the model does not hold.
    fn rest_bar(&mut self, x: usize) -> i64 {
        let beats = self.rest_beats(self.doc.master_bars[x].time);
        let mut voice = Node::leaf("Voice", "");
        voice.set_refs("Beats", &beats);
        let voice = self.voices.emit(None, voice);
        let mut bar = Node::leaf("Bar", "");
        bar.set_refs("Voices", &[voice, -1, -1, -1]);
        self.bars.emit(None, bar)
    }
}
