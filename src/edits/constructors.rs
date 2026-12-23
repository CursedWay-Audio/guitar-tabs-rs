use super::next_id;
use crate::model::{Bar, Beat, Document, Note, Rhythm, Voice};

/// Creates a bar with one empty voice and a fresh identity.
pub fn new_bar(doc: &Document) -> Bar {
    let voice_id = doc
        .bars
        .iter()
        .flat_map(|bar| bar.voices.iter())
        .map(|voice| voice.id)
        .max()
        .unwrap_or(0)
        .saturating_add(1);
    Bar {
        origin: None,
        extended_properties: Vec::new(),
        id: next_id(doc),
        clef: None,
        voices: vec![Voice {
            id: voice_id,
            beats: Vec::new(),
        }],
    }
}
/// Creates a beat with a note or rest payload.
pub fn new_beat(id: u32, rhythm: Rhythm, notes: Vec<Note>) -> Beat {
    Beat {
        origin: None,
        extended_properties: Vec::new(),
        id,
        rhythm,
        notes,
        dynamic: None,
        pick_stroke: None,
        chord_diagram: None,
    }
}
/// Creates a note with the supplied pitch and string position.
pub fn new_note(id: u32, midi: Option<i32>, string: Option<u32>, fret: Option<i32>) -> Note {
    Note {
        origin: None,
        id,
        midi,
        string,
        fret,
        articulation: None,
        techniques: Vec::new(),
    }
}

#[cfg(test)]
#[path = "constructors_test.rs"]
mod tests;
