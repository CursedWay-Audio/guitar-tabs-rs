//! Bars, quarter-note spans and the tempo of each bar.

use super::smf::{Smf, QUARTER};
use super::{invalid, MAX_BARS, WHOLE};
use crate::error::{Error, Result};
use crate::model::TempoChange;

/// MIDI's tempo when a file sets none: 120 quarter notes per minute.
const DEFAULT_MICROS: f64 = 500_000.0;

/// The bars of the import, in output ticks.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Layout {
    /// (start, time signature) of each bar.
    pub bars: Vec<(u64, (u32, u32))>,
    /// Where the last bar ends.
    pub end: u64,
}

impl Layout {
    /// Bars from the file's time signatures, reaching one whole note past `last`
    /// so that a note quantized onto the final barline still has a bar.
    pub fn new(smf: &Smf, last: f64) -> Result<Self> {
        let mut meters = smf.meters.iter().peekable();
        let mut time = (4, 4);
        let mut start = 0u64;
        let mut bars = Vec::new();
        while bars.is_empty() || start as f64 <= last + WHOLE as f64 {
            while let Some(&&(at, numerator, denominator)) = meters.peek() {
                if at > start as f64 + 0.5 {
                    break;
                }
                time = (numerator, denominator);
                meters.next();
            }
            let len = u64::from(time.0) * WHOLE / u64::from(time.1);
            // A repeated signature inside a bar changes nothing; skip it.
            while let Some(&&(at, numerator, denominator)) = meters.peek() {
                if at >= (start + len) as f64 - 0.5 {
                    break;
                }
                if (numerator, denominator) != time {
                    return Err(invalid(format!(
                        "time signature {numerator}/{denominator} starts inside bar {}, not at a barline",
                        bars.len() + 1
                    )));
                }
                meters.next();
            }
            // Only bars that hold music count; the overshoot past `last` is trimmed.
            if bars.len() as u64 >= MAX_BARS && (start as f64) < last {
                return Err(Error::LimitExceeded {
                    resource: "MIDI bars",
                    limit: MAX_BARS as usize,
                });
            }
            bars.push((start, time));
            start += len;
        }
        Ok(Self { bars, end: start })
    }

    /// Drops the bars that start at or after `end`, keeping at least one.
    pub fn trim(&mut self, end: u64) {
        let keep = self.bars.partition_point(|(start, _)| *start < end).max(1);
        if keep < self.bars.len() {
            self.end = self.bars[keep].0;
            self.bars.truncate(keep);
        }
    }

    /// The bar holding `position`.
    pub fn bar_of(&self, position: u64) -> usize {
        self.bars
            .partition_point(|(start, _)| *start <= position)
            .saturating_sub(1)
    }

    /// Where bar `index` ends.
    pub fn bar_end(&self, index: usize) -> u64 {
        self.bars
            .get(index + 1)
            .map_or(self.end, |(start, _)| *start)
    }

    /// (start, length) of every quarter-note span; a bar that is not a whole
    /// number of quarters ends with a shorter span.
    pub fn spans(&self) -> Vec<(u64, u64)> {
        let quarter = QUARTER as u64;
        let mut spans = Vec::new();
        for index in 0..self.bars.len() {
            let (mut start, end) = (self.bars[index].0, self.bar_end(index));
            while start < end {
                spans.push((start, quarter.min(end - start)));
                start += quarter;
            }
        }
        spans
    }

    /// One tempo per bar that keeps the bar's length in seconds, written
    /// where it changes.
    pub fn tempo_map(&self, smf: &Smf) -> Vec<TempoChange> {
        let mut map: Vec<TempoChange> = Vec::new();
        for index in 0..self.bars.len() {
            let (start, end) = (self.bars[index].0 as f64, self.bar_end(index) as f64);
            let mut current = smf
                .tempos
                .iter()
                .take_while(|(at, _)| *at <= start + 0.5)
                .last()
                .map_or(DEFAULT_MICROS, |(_, micros)| f64::from(*micros));
            let (mut cursor, mut micros) = (start, 0.0);
            for &(at, next) in smf.tempos.iter() {
                if at > start + 0.5 && at < end {
                    micros += (at - cursor) / QUARTER * current;
                    (cursor, current) = (at, f64::from(next));
                }
            }
            micros += (end - cursor) / QUARTER * current;
            let bpm = ((end - start) / QUARTER * 60_000_000.0 / micros * 100.0).round() / 100.0;
            if map.last().is_none_or(|last| last.bpm != bpm) {
                map.push(TempoChange {
                    at_bar: index,
                    bpm,
                    linear: false,
                });
            }
        }
        map
    }
}

#[cfg(test)]
#[path = "layout_test.rs"]
mod tests;
