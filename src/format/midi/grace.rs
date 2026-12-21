use crate::model::{Beat, Document, Note, Track, Voice};

fn exportable(track: &Track, note: &Note) -> bool {
    if track.is_percussion() {
        track.drum_key(note).is_some()
    } else {
        note.midi.is_some_and(|pitch| (0..=127).contains(&pitch))
    }
}

fn has_main_note(track: &Track, beat: &Beat) -> bool {
    !crate::inspect::is_grace_beat(beat) && beat.notes.iter().any(|note| exportable(track, note))
}

pub(super) fn main_grace_shift(track: &Track, beat: &Beat, pending: u32) -> u32 {
    if has_main_note(track, beat) {
        pending
    } else {
        0
    }
}

pub(super) fn can_emit(
    track: &Track,
    beat: &Beat,
    on_beat: bool,
    following: bool,
    stolen: u32,
) -> bool {
    !crate::inspect::is_grace_beat(beat)
        || has_exportable_note(track, beat) && if on_beat { following } else { stolen > 0 }
}

pub(super) fn steal_ticks(
    track: &Track,
    beat: &Beat,
    on_beat: bool,
    notes: &[(usize, usize)],
    position: impl Fn(usize) -> u32,
    expected_end: u32,
    max: u32,
) -> u32 {
    if !crate::inspect::is_grace_beat(beat) || on_beat {
        max
    } else if has_exportable_note(track, beat) {
        available_steal(notes, position, expected_end, max)
    } else {
        0
    }
}

pub(super) fn has_exportable_note(track: &Track, beat: &Beat) -> bool {
    beat.notes.iter().any(|note| exportable(track, note))
}

pub(super) fn trailing_grace(voice: &Voice, beat_index: usize) -> bool {
    voice.beats[beat_index + 1..]
        .iter()
        .all(crate::inspect::is_grace_beat)
}

pub(super) fn following_note(
    doc: &Document,
    playback: &[usize],
    playback_index: usize,
    beat_index: usize,
    track_index: usize,
    voice_index: usize,
) -> bool {
    let Some(track) = doc.tracks.get(track_index) else {
        return false;
    };
    let current = playback
        .get(playback_index)
        .and_then(|&index| doc.master_bars.get(index))
        .and_then(|master| master.bar_ids.get(track_index))
        .and_then(|&id| doc.bars.iter().find(|bar| bar.id == id as u32))
        .and_then(|bar| bar.voices.get(voice_index))
        .is_some_and(|voice| {
            voice.beats[beat_index + 1..]
                .iter()
                .any(|beat| has_main_note(track, beat))
        });
    current
        || playback.iter().skip(playback_index + 1).any(|&index| {
            doc.master_bars
                .get(index)
                .and_then(|master| master.bar_ids.get(track_index))
                .and_then(|&id| doc.bars.iter().find(|bar| bar.id == id as u32))
                .and_then(|bar| bar.voices.get(voice_index))
                .is_some_and(|voice| voice.beats.iter().any(|beat| has_main_note(track, beat)))
        })
}

pub(super) fn prior_grace_span(graces: &[(usize, usize)], position: impl Fn(usize) -> u32) -> u32 {
    let first_on = graces.iter().map(|&(on, _)| position(on)).min();
    let last_off = graces.iter().map(|&(_, off)| position(off)).max();
    first_on
        .zip(last_off)
        .map_or(0, |(first, last)| last.saturating_sub(first))
}

pub(super) fn available_steal(
    notes: &[(usize, usize)],
    position: impl Fn(usize) -> u32,
    expected_end: u32,
    max: u32,
) -> u32 {
    notes
        .iter()
        .filter(|&&(_, off)| position(off) == expected_end)
        .map(|&(on, off)| position(off).saturating_sub(position(on)))
        .min()
        .unwrap_or(0)
        .min(max)
}

#[cfg(test)]
#[path = "grace_test.rs"]
mod tests;
