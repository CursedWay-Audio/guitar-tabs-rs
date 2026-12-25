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
}

/// What a score that states no key is in.
pub(crate) const C_MAJOR: KeySignature = KeySignature {
    tonic: 0,
    minor: false,
};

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
