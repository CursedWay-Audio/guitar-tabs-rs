//! What a [`Track`] answers about itself: whether it is a drum staff and which drum a note sounds.

use super::{Note, Track};

impl Track {
    /// Whether this track is a percussion staff: no tuning, or a tuning whose
    /// every string is pitch 0.
    ///
    /// Guitar Pro reads drum staves with an empty tuning; a document built in
    /// code may give a drum track six zero strings instead. Every reader,
    /// writer and analysis asks this one question, so the two agree.
    ///
    /// ```
    /// use guitar_tabs::fixtures;
    ///
    /// let mut drums = fixtures::drum_patterns().tracks[0].clone();
    /// assert!(drums.is_percussion());
    /// drums.tuning = vec![0; 6];
    /// assert!(drums.is_percussion());
    /// assert!(!fixtures::power_chords().tracks[0].is_percussion());
    /// ```
    pub fn is_percussion(&self) -> bool {
        self.tuning.iter().all(|pitch| *pitch == 0)
    }

    /// General MIDI percussion key a drum note of this track sounds, or `None`
    /// when the document does not say which drum it is.
    ///
    /// In order: the note's [`Note::articulation`] looked up in
    /// [`Track::percussion_articulations`] (a kit read from a file); the
    /// note's own [`Note::midi`]; and, only on a track with no kit table, the
    /// articulation itself when it is a General MIDI percussion key (35 to 81),
    /// which is how generated and imported drums name their hits. An index that
    /// a track's kit does not map is a slot of that kit, not a General MIDI
    /// key, so it resolves to nothing rather than to whatever drum shares its
    /// number.
    ///
    /// ```
    /// use guitar_tabs::fixtures;
    ///
    /// let drums = fixtures::drum_patterns();
    /// let track = &drums.tracks[0];
    /// let note = &drums.bars[0].voices[0].beats[0].notes[0];
    /// assert_eq!(track.drum_key(note), Some(42)); // closed hi-hat
    /// ```
    pub fn drum_key(&self, note: &Note) -> Option<u8> {
        let mapped = note.articulation.and_then(|index| {
            self.percussion_articulations
                .iter()
                .find(|mapping| mapping.raw_id == index)
                .map(|mapping| mapping.midi)
        });
        let pitch = || {
            note.midi
                .and_then(|midi| u8::try_from(midi).ok())
                .filter(|key| *key <= 127)
        };
        let general_midi = || {
            note.articulation
                .filter(|_| self.percussion_articulations.is_empty())
                .and_then(crate::percussion::midi_note)
        };
        mapped.or_else(pitch).or_else(general_midi)
    }
}

#[cfg(test)]
#[path = "track_test.rs"]
mod tests;
