//! What a MusicXML score holds that the model has no place for.
//!
//! Shallow on purpose: it names and counts the recognised elements the reader
//! skips, it does not describe them. Unknown elements are not enumerated.

use crate::format::Dropped;

/// Elements the reader recognises but does not model, and the name each is reported under.
const DROPPED: [(&str, &str); 7] = [
    ("direction", "directions"),
    ("harmony", "chord symbols"),
    ("barline", "barlines"),
    ("tie", "ties"),
    ("dot", "dots"),
    ("time-modification", "tuplets"),
    ("credit", "credits"),
];

/// Occurrences of dropped elements, counted as the reader meets them.
#[derive(Default)]
pub(super) struct Losses([usize; DROPPED.len()]);

impl Losses {
    pub(super) fn record(&mut self, element: &str) {
        if let Some(index) = DROPPED.iter().position(|(name, _)| *name == element) {
            self.0[index] += 1;
        }
    }

    /// The non-zero counts, in the order of [`DROPPED`].
    pub(super) fn into_report(self) -> Vec<Dropped> {
        DROPPED
            .iter()
            .zip(self.0)
            .filter(|(_, count)| *count > 0)
            .map(|((_, what), count)| Dropped { what, count })
            .collect()
    }
}

#[cfg(test)]
#[path = "dropped_test.rs"]
mod tests;
