//! Note velocity for the MIDI writer: written dynamics and the techniques that shape them.

use super::ticks;
use crate::model::{Bar, Technique};

/// Dynamic marks of a bar as (tick, velocity), sorted by tick, over all voices: a mark in one voice
/// sets the level for every voice from its position on, not before.
pub(super) fn bar_dynamics(bar: &Bar, bar_start: u32) -> Vec<(u32, u8)> {
    let mut marks = Vec::new();
    for voice in &bar.voices {
        let mut at = bar_start;
        for beat in &voice.beats {
            if let Some(velocity) = beat.dynamic.as_deref().and_then(dynamic_velocity) {
                marks.push((at, velocity));
            }
            if !crate::inspect::is_grace_beat(beat) {
                at += ticks(beat.rhythm);
            }
        }
    }
    marks.sort_by_key(|&(at, _)| at);
    marks
}

/// MIDI velocity for a written dynamic mark.
pub(crate) fn dynamic_velocity(mark: &str) -> Option<u8> {
    Some(match mark.to_ascii_uppercase().as_str() {
        "PPP" => 20,
        "PP" => 33,
        "P" => 49,
        "MP" => 64,
        "MF" => 80,
        "F" => 96,
        "FF" => 112,
        "FFF" => 127,
        _ => return None,
    })
}

/// Velocity of one note: the running dynamic, shaped by ghost, dead, accent and palm mute. The order
/// is fixed (scaling marks first, then accent, then palm mute), whatever the order of `techniques`.
pub(crate) fn note_velocity(base: u8, techniques: &[Technique]) -> u8 {
    let has = |technique: Technique| techniques.contains(&technique);
    let mut velocity = i32::from(base);
    if has(Technique::Ghost) {
        velocity /= 2;
    }
    if has(Technique::Dead) {
        velocity = velocity * 2 / 5;
    }
    if has(Technique::Accent) {
        velocity += 20;
    }
    if has(Technique::HeavyAccent) {
        velocity += 32;
    }
    if has(Technique::PalmMute) {
        velocity -= 8;
    }
    velocity.clamp(1, 127) as u8
}

#[cfg(test)]
#[path = "velocity_test.rs"]
mod tests;
