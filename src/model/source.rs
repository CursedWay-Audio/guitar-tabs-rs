use std::collections::BTreeMap;
use std::sync::Arc;

use super::{Document, Stylesheet, TrackLyrics};

/// Opaque source data retained by a format adapter for loss-preserving writes.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct SourceState {
    /// The fingerprint the origins of its nodes carry.
    pub id: u64,
    pub container: Vec<u8>,
    pub payload: String,
    pub baseline: String,
    /// The document as it was read, without its source.
    pub imported: Arc<Document>,
    pub entries: Vec<(String, Vec<u8>)>,
    pub lyrics: BTreeMap<u32, TrackLyrics>,
    pub stylesheet: Option<Stylesheet>,
}

impl Document {
    /// The file this document was opened from, byte for byte, when the reader kept it.
    /// Store it with a saved state of the document: reading it again restores the source,
    /// and the document's nodes, set back on that result, are written into it.
    pub fn source_bytes(&self) -> Option<&[u8]> {
        self.source
            .as_deref()
            .map(|source| source.container.as_slice())
    }

    /// Whether this holds exactly what `other` does, wherever either was read from.
    #[cfg(feature = "gp")]
    pub(crate) fn reads_as(&self, other: &Document) -> bool {
        // Every field is named, so that a new one cannot be left out.
        let Document {
            title,
            artist,
            tracks,
            master_bars,
            bars,
            tempo_map,
            automations,
            stylesheet,
            key,
            extra_staves,
            lyrics,
            source: _,
            donors: _,
        } = self;
        *title == other.title
            && *artist == other.artist
            && *tracks == other.tracks
            && *master_bars == other.master_bars
            && *bars == other.bars
            && *tempo_map == other.tempo_map
            && *automations == other.automations
            && *stylesheet == other.stylesheet
            && *key == other.key
            && *extra_staves == other.extra_staves
            && *lyrics == other.lyrics
    }

    /// Keeps the sources of `other`, so that nodes pasted from it are saved with
    /// everything their file held for them. Without this they are written from the
    /// model alone.
    pub fn add_source(&mut self, other: &Document) {
        for source in other.source.iter().chain(&other.donors) {
            let known = self.source.iter().chain(&self.donors);
            if known.into_iter().all(|mine| mine.id != source.id) {
                self.donors.push(Arc::clone(source));
            }
        }
    }
}

#[cfg(test)]
#[path = "source_test.rs"]
mod tests;
