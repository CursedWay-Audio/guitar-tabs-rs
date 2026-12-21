//! The tempo events of the conductor track, with `linear` changes written as ramps.
//!
//! A [`TempoChange`](crate::model::TempoChange) with `linear` set is reached gradually: the
//! tempo moves in a straight line from the change before it (or 120 BPM from bar 0 when there
//! is none) to its own tempo at its own bar. The ramp is written as one tempo event per
//! sixteenth note, so a DAW that imports the file follows the accelerando or ritardando instead
//! of jumping at the target bar.

use crate::model::Document;

/// MIDI's tempo when a document sets none.
const DEFAULT_BPM: f64 = 120.0;

/// Ticks between two tempo events of a ramp: a sixteenth note at 480 ticks per quarter.
const RAMP_STEP: u32 = 120;

/// Length of a master bar in ticks at 480 per quarter.
pub(super) fn bar_ticks(time: (u32, u32)) -> u32 {
    // `try_write` rejects a zero denominator; max(1) only keeps a direct `write` from dividing by zero.
    time.0 * 1920 / time.1.max(1)
}

/// Start tick of each master bar in score order (not playback order), followed by the end of
/// the last bar.
pub(super) fn bar_starts(doc: &Document) -> Vec<u32> {
    let mut starts = vec![0];
    let mut tick = 0;
    for master in &doc.master_bars {
        tick += bar_ticks(master.time);
        starts.push(tick);
    }
    starts
}

/// The tempo events of master bar `bar` as (ticks from the start of the bar, BPM).
///
/// A bar outside a ramp has one event at its start with the tempo that governs it. A bar inside
/// a ramp has one event per sixteenth note. `starts` is [`bar_starts`] of the same document, so
/// a ramp keeps its shape on every pass through a repeat.
pub(super) fn bar_tempos(doc: &Document, starts: &[u32], bar: usize) -> Vec<(u32, f64)> {
    let (from_bar, from_bpm) = doc
        .tempo_map
        .iter()
        .filter(|change| change.at_bar <= bar)
        .max_by_key(|change| change.at_bar)
        .map_or((0, DEFAULT_BPM), |change| (change.at_bar, change.bpm));
    let next = doc
        .tempo_map
        .iter()
        .filter(|change| change.at_bar > bar)
        .min_by_key(|change| change.at_bar);
    let tick_of = |index: usize| starts[index.min(starts.len() - 1)];
    let Some(target) = next.filter(|change| change.linear) else {
        return vec![(0, from_bpm)];
    };
    let (ramp_start, ramp_end) = (tick_of(from_bar), tick_of(target.at_bar));
    let (bar_start, bar_end) = (tick_of(bar), tick_of(bar + 1));
    if ramp_end <= ramp_start || bar_end <= bar_start {
        return vec![(0, from_bpm)];
    }
    let span = ramp_end - ramp_start;
    (0..bar_end - bar_start)
        .step_by(RAMP_STEP as usize)
        .map(|offset| {
            let along = bar_start + offset - ramp_start;
            let bpm = from_bpm + (target.bpm - from_bpm) * f64::from(along) / f64::from(span);
            (offset, bpm)
        })
        .collect()
}

/// Tempo and time-signature meta events for the whole playback.
pub(super) fn conductor_track(doc: &Document) -> Vec<u8> {
    let starts = bar_starts(doc);
    let mut events = Vec::new();
    let (mut cursor, mut last_tempo, mut last_time, mut last_event) = (0u32, 0.0, (0, 0), 0u32);
    for index in crate::inspect::playback_order(doc) {
        let master = &doc.master_bars[index];
        // A MIDI time signature has a power-of-two denominator; other signatures (3/3, 4/6) get no
        // event, only their length in the cursor below.
        if master.time != last_time && master.time.0 > 0 && master.time.1.is_power_of_two() {
            events.extend(super::varint(cursor - last_event));
            events.extend([
                0xff,
                0x58,
                4,
                master.time.0 as u8,
                master.time.1.trailing_zeros() as u8,
                24,
                8,
            ]);
            (last_time, last_event) = (master.time, cursor);
        }
        for (offset, bpm) in bar_tempos(doc, &starts, index) {
            if bpm != last_tempo {
                let (at, micros) = (
                    cursor + offset,
                    (60_000_000.0 / bpm.max(1.0)).round() as u32,
                );
                events.extend(super::varint(at - last_event));
                events.extend([0xff, 0x51, 3]);
                events.extend(&micros.to_be_bytes()[1..]);
                (last_tempo, last_event) = (bpm, at);
            }
        }
        cursor += bar_ticks(master.time);
    }
    events.extend([0, 0xff, 0x2f, 0]);
    events
}

#[cfg(test)]
#[path = "tempo_test.rs"]
mod tests;
