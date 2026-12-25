//! Key signatures and the key in force at a bar.

use serde::{Deserialize, Serialize};

use super::Document;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
/// A score key signature, represented by tonic pitch class and mode.
pub struct KeySignature {
    /// Tonic pitch class, where C is 0 and C sharp is 1.
    pub tonic: i8,
    /// Whether the key is minor rather than major.
    pub minor: bool,
    /// The written accidental count, sharps positive and flats negative, when a file spells
    /// the key in other than the usual way (six flats rather than six sharps, seven sharps or
    /// flats). `None` is the usual spelling: -5..=6. A count that does not name `tonic` is
    /// ignored, so changing `tonic` alone never writes a wrong signature.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accidentals: Option<i8>,
}

impl KeySignature {
    /// The key on `tonic` in its usual spelling.
    #[must_use]
    pub const fn new(tonic: i8, minor: bool) -> Self {
        Self {
            tonic,
            minor,
            accidentals: None,
        }
    }

    /// The key a signature of `count` sharps (positive) or flats (negative) writes; `None`
    /// outside -7..=7.
    #[must_use]
    pub fn from_accidentals(count: i8, minor: bool) -> Option<Self> {
        if !(-7..=7).contains(&count) {
            return None;
        }
        // Each sharp raises the major tonic by a fifth; the relative minor sits a minor
        // third (9 semitones) above.
        let tonic = (i32::from(count) * 7 + if minor { 9 } else { 0 }).rem_euclid(12) as i8;
        let key = Self::new(tonic, minor);
        Some(Self {
            accidentals: (count != key.usual_count()).then_some(count),
            ..key
        })
    }

    /// The sharps (positive) or flats (negative) of the signature, in -7..=7:
    /// [`Self::accidentals`] when it names [`Self::tonic`], else the usual spelling.
    #[must_use]
    pub fn accidental_count(self) -> i8 {
        let usual = self.usual_count();
        self.accidentals
            .filter(|count| {
                (-7..=7).contains(count)
                    && (i32::from(*count) - i32::from(usual)).rem_euclid(12) == 0
            })
            .unwrap_or(usual)
    }

    fn usual_count(self) -> i8 {
        let major_tonic = i32::from(self.tonic) + if self.minor { 3 } else { 0 };
        let count = (major_tonic * 7).rem_euclid(12) as i8;
        if count > 6 {
            count - 12
        } else {
            count
        }
    }
}

/// What a score that states no key is in.
pub(crate) const C_MAJOR: KeySignature = KeySignature::new(0, false);

impl Document {
    /// The key in force at a master bar; `None` is an unstated C major. A bar beyond the last
    /// one is in the key of the last.
    ///
    /// It is the [`MasterBar::key`](super::MasterBar::key) set last at or before the bar, and
    /// [`Document::key`] when there is none.
    pub fn key_at(&self, bar: usize) -> Option<KeySignature> {
        let upto = self.master_bars.len().min(bar.saturating_add(1));
        self.master_bars[..upto]
            .iter()
            .rev()
            .find_map(|master| master.key)
            .or(self.key)
    }

    /// The key in force at every master bar.
    pub(crate) fn bar_keys(&self) -> Vec<Option<KeySignature>> {
        self.master_bars
            .iter()
            .scan(self.key, |running, master| {
                *running = master.key.or(*running);
                Some(*running)
            })
            .collect()
    }

    /// Restates `key` and the bar markers so that `keys` is in force, bar by bar. Bars moved
    /// between scores, or within one, keep their key this way.
    pub(crate) fn set_bar_keys(&mut self, keys: &[Option<KeySignature>]) {
        let Some(&first) = keys.first() else {
            return;
        };
        self.key = first;
        let mut running = first.unwrap_or(C_MAJOR);
        for (bar, (master, key)) in self.master_bars.iter_mut().zip(keys).enumerate() {
            let key = key.unwrap_or(C_MAJOR);
            master.key = (bar > 0 && key != running).then_some(key);
            running = key;
        }
    }
}

#[cfg(test)]
#[path = "key_test.rs"]
mod tests;
