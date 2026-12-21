//! Standard General MIDI percussion articulation mapping, and caller-supplied
//! percussion maps for export.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Coarse role of a percussion instrument in a standard kit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Deserialize, Serialize)]
pub enum DrumRole {
    /// Bass drum or kick.
    Kick,
    /// Snare drum.
    Snare,
    /// Closed, pedal, or open hi-hat.
    HiHat,
    /// Toms.
    Tom,
    /// Ride cymbal.
    Ride,
    /// Crash, china, splash, or other cymbal.
    Cymbal,
    /// Any mapped auxiliary percussion sound.
    Other,
}

/// A track-local articulation identifier resolved to a standard MIDI sound.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub struct PercussionArticulation {
    /// Identifier stored on the score note.
    pub raw_id: i32,
    /// Standard General MIDI percussion pitch.
    pub midi: u8,
    /// Broad kit role for inspection and export decisions.
    pub role: DrumRole,
}

/// Resolves one track-local articulation using its observed MIDI pitch.
pub const fn articulation(raw_id: i32, midi: i32) -> Option<PercussionArticulation> {
    match midi_note(midi) {
        Some(midi) => match role(midi) {
            Some(role) => Some(PercussionArticulation { raw_id, midi, role }),
            None => None,
        },
        None => None,
    }
}

/// Returns the standard MIDI pitch for a raw articulation identifier.
pub const fn midi_note(articulation: i32) -> Option<u8> {
    if articulation >= 35 && articulation <= 81 {
        Some(articulation as u8)
    } else {
        None
    }
}

/// Maps a standard MIDI percussion pitch to its broad kit role.
pub const fn role(midi: u8) -> Option<DrumRole> {
    match midi {
        35 | 36 => Some(DrumRole::Kick),
        37..=40 => Some(DrumRole::Snare),
        42 | 44 | 46 => Some(DrumRole::HiHat),
        41 | 43 | 45 | 47 | 48 | 50 => Some(DrumRole::Tom),
        51 | 53 | 59 => Some(DrumRole::Ride),
        49 | 52 | 55 | 57 | 58 => Some(DrumRole::Cymbal),
        35..=81 => Some(DrumRole::Other),
        _ => None,
    }
}

/// Looks up both the normalized MIDI note and broad instrument role.
///
/// ```
/// use guitar_tabs::percussion::{lookup, DrumRole};
///
/// assert_eq!(lookup(36), Some((36, DrumRole::Kick)));
/// assert_eq!(lookup(42), Some((42, DrumRole::HiHat)));
/// ```
pub const fn lookup(articulation: i32) -> Option<(u8, DrumRole)> {
    match midi_note(articulation) {
        Some(midi) => match role(midi) {
            Some(role) => Some((midi, role)),
            None => None,
        },
        None => None,
    }
}

/// Which MIDI note each drum sound is written as, for a drum instrument whose
/// map is not General MIDI.
///
/// The library ships no vendor maps: the caller supplies one, typically read
/// from JSON with `serde_json`. A drum note is looked up in this order:
///
/// 1. [`articulations`](Self::articulations), keyed by the note's
///    [`Note::articulation`](crate::model::Note::articulation) as the score
///    stores it: the kit slot index on a track read from a file with a drum
///    kit (see [`Track::percussion_articulations`](crate::model::Track::percussion_articulations)),
///    the General MIDI key on generated drums and drums imported from MIDI;
/// 2. [`roles`](Self::roles), keyed by the [`DrumRole`] of the General MIDI key
///    the note resolves to through
///    [`Track::drum_key`](crate::model::Track::drum_key);
/// 3. that General MIDI key itself, so a sound the map does not name keeps
///    playing as before.
///
/// An entry above 127 is not a MIDI note: lookups skip it, and
/// [`validate`](Self::validate) reports it.
///
/// ```
/// use guitar_tabs::percussion::{DrumRole, PercussionMap};
///
/// let map: PercussionMap = serde_json::from_str(
///     r#"{ "articulations": { "42": 8, "46": 17 }, "roles": { "Kick": 24 } }"#,
/// )
/// .unwrap();
/// assert_eq!(map.articulations[&42], 8);
/// assert_eq!(map.roles[&DrumRole::Kick], 24);
/// assert!(map.validate().is_ok());
/// ```
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PercussionMap {
    /// MIDI note for a note articulation, as stored on the score note.
    #[serde(default)]
    pub articulations: BTreeMap<i32, u8>,
    /// MIDI note for every sound of a role that has no articulation entry.
    #[serde(default)]
    pub roles: BTreeMap<DrumRole, u8>,
}

impl PercussionMap {
    /// MIDI note a drum note of `track` is written as, or `None` when the
    /// document does not say which drum it is.
    pub fn key(&self, track: &crate::model::Track, note: &crate::model::Note) -> Option<u8> {
        let valid = |key: &u8| *key <= 127;
        let by_articulation = note
            .articulation
            .and_then(|index| self.articulations.get(&index).copied())
            .filter(valid);
        by_articulation.or_else(|| {
            let general_midi = track.drum_key(note)?;
            role(general_midi)
                .and_then(|role| self.roles.get(&role).copied())
                .filter(valid)
                .or(Some(general_midi))
        })
    }

    /// Checks that every entry is a MIDI note (0 to 127).
    ///
    /// # Errors
    ///
    /// [`crate::Error::Malformed`] naming the first entry above 127.
    pub fn validate(&self) -> crate::Result<()> {
        let articulation = self
            .articulations
            .iter()
            .find(|(_, key)| **key > 127)
            .map(|(index, key)| format!("articulation {index} maps to {key}"));
        let role = || {
            self.roles
                .iter()
                .find(|(_, key)| **key > 127)
                .map(|(role, key)| format!("role {role:?} maps to {key}"))
        };
        match articulation.or_else(role) {
            Some(entry) => Err(crate::Error::Malformed(format!(
                "percussion map entry is not a MIDI note: {entry}"
            ))),
            None => Ok(()),
        }
    }
}

#[cfg(test)]
#[path = "percussion_test.rs"]
mod tests;
