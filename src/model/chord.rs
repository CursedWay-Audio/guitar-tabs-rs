//! Chord diagrams: a chord's name and the grid of frets and fingers a player reads it from.
//!
//! A diagram belongs to the beat it is shown above ([`Beat::chord_diagram`](super::Beat)), so
//! it travels with the beat through every edit. A file format that keeps diagrams in a
//! per-track table (Guitar Pro does) builds that table from the beats when it writes.

use serde::{Deserialize, Serialize};

/// How many frets a diagram grid shows when nothing says otherwise, as Guitar Pro draws it.
pub const DEFAULT_DIAGRAM_FRETS: u32 = 5;

/// A chord diagram: the chord's name and, per string, the fret pressed and the finger on it.
///
/// Strings are numbered as [`Note::string`](super::Note) numbers them: 0-based from the
/// lowest-pitched string, so `frets[s]` is the fret a note on string `s` would show.
///
/// ```
/// use guitar_tabs::model::{ChordDiagram, Finger};
///
/// // E major in standard tuning, low E string first.
/// let mut e = ChordDiagram::new("E", vec![Some(0), Some(2), Some(2), Some(1), Some(0), Some(0)]);
/// e.fingers[1] = Some(Finger::Middle);
/// e.fingers[2] = Some(Finger::Ring);
/// e.fingers[3] = Some(Finger::Index);
/// assert_eq!(e.frets.len(), 6);
/// assert_eq!(e.fingers[0], None);
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Hash, Deserialize, Serialize)]
pub struct ChordDiagram {
    /// The chord's name, such as `Am7`; may be empty.
    pub name: String,
    /// The fret the grid starts below: 0 draws the nut, 4 draws the grid from the fifth fret.
    /// It only places the grid; [`ChordDiagram::frets`] stay absolute fret numbers.
    pub base_fret: i32,
    /// How many frets the grid shows, [`DEFAULT_DIAGRAM_FRETS`] unless the source says otherwise.
    pub fret_count: u32,
    /// One entry per string, lowest string first: the fret pressed (0 is the open string), or
    /// `None` for a string that is not played. Empty for a chord shown by name only.
    pub frets: Vec<Option<i32>>,
    /// The finger on each string, lowest string first, or `None` where the diagram marks none.
    /// As long as [`ChordDiagram::frets`]; a finger on a string that is not played is not kept.
    pub fingers: Vec<Option<Finger>>,
    /// Whether the chord's name is shown above the beat.
    pub show_name: bool,
    /// Whether the fret grid is shown.
    pub show_diagram: bool,
    /// Whether the fingers are shown on the grid.
    pub show_fingering: bool,
}

/// A finger of the fretting hand.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize, Serialize)]
pub enum Finger {
    /// The thumb, over the top of the neck.
    Thumb,
    /// The index finger; the one that holds a barre.
    Index,
    /// The middle finger.
    Middle,
    /// The ring finger.
    Ring,
    /// The little finger.
    Pinky,
}

impl ChordDiagram {
    /// A diagram named `name` with these frets: the grid at the nut, [`DEFAULT_DIAGRAM_FRETS`]
    /// frets tall, no fingers marked, and name, grid and fingering all shown.
    pub fn new(name: impl Into<String>, frets: Vec<Option<i32>>) -> Self {
        let fingers = vec![None; frets.len()];
        Self {
            name: name.into(),
            base_fret: 0,
            fret_count: DEFAULT_DIAGRAM_FRETS,
            frets,
            fingers,
            show_name: true,
            show_diagram: true,
            show_fingering: true,
        }
    }
}

#[cfg(test)]
#[path = "chord_test.rs"]
mod tests;
