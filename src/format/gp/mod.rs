//! The `.gp` adapter: a zip container carrying an XML payload.
//!
//! Reads and writes, so it is the one adapter the round-trip invariants apply
//! to in full. Everything format-specific lives under this module — the
//! container layout, the XML tree, the note-value spellings — so the core model
//! never learns what a file looks like.

mod automations;
mod chords;
mod container;
mod dom;
mod dropped;
mod edits;
mod edits_automations;
mod edits_holders;
mod edits_pairs;
mod edits_rests;
mod edits_time;
mod instrument;
mod key;
mod merge;
mod note_value;
mod parse;
mod patch;
mod patch_source;
mod restyle;
mod stylesheet;
mod tables;
mod tree;
mod write;
mod xml;
mod xproperties;

pub use container::{ContainerLimits, DEFAULT_CONTAINER_LIMITS};
pub use dom::{parse_xml, parse_xml_with_limits, Element, XmlLimits, DEFAULT_XML_LIMITS};
pub use edits_pairs::EditsError;
pub use restyle::{opening_tempo, restyle, Restyle, VolumeDb};

use std::sync::Arc;

use crate::error::{Error, Result};
use crate::format::{Dropped, ReadFormat, WriteFormat};
use crate::model::{Document, SourceState};

#[cfg(feature = "gpx")]
pub(crate) use stylesheet::decode as decode_stylesheet;

/// The `.gp` container format, versions 7 and 8.
#[derive(Debug, Clone, Copy, Default)]
pub struct Gp;

impl Gp {
    /// Reads a GP7/8 container using caller-supplied safety limits.
    ///
    /// # Errors
    ///
    /// Returns any error from reading the container under `container_limits`, such as
    /// [`crate::Error::LimitExceeded`] or [`crate::Error::Malformed`] when it has no score
    /// payload, or from parsing the payload under `xml_limits`.
    pub fn read_with_limits(
        bytes: &[u8],
        container_limits: ContainerLimits,
        xml_limits: XmlLimits,
    ) -> Result<Document> {
        let (payload, entries) = container::read_source_with_limits(bytes, container_limits)?;
        let mut doc = parse::parse_with_limits(&payload, xml_limits)?;
        doc.stylesheet = stylesheet::read(&entries);
        doc.source = Some(Arc::new(SourceState {
            id: parse::fingerprint(&payload),
            container: bytes.to_vec(),
            baseline: write::write(&doc),
            imported: Arc::new(doc.clone()),
            payload,
            entries,
            lyrics: doc.lyrics.clone(),
            stylesheet: doc.stylesheet.clone(),
        }));
        Ok(doc)
    }

    /// Writes into the file `source` was read from only what differs between
    /// `baseline` and `current`. Everything else in it stays as it was, content
    /// the model does not hold included.
    ///
    /// `baseline` is the caller's own rendering of `source` before any edit and
    /// `current` its rendering after; nothing is assumed about how close either
    /// is to `source`. Their nodes carry the [`crate::model::Origin`] of what
    /// they stand for.
    ///
    /// - A field equal in both is not written.
    /// - A beat or note with an origin stays in the voice the file has it in; a
    ///   new one goes into the first voice. A bar the file does not have keeps
    ///   the voices `current` gives it.
    /// - A source element neither document holds is kept; one `baseline` holds
    ///   and `current` does not is removed.
    /// - An origin used more often than in `baseline` is a full copy under new
    ///   ids. For nodes of another file, call [`Document::add_source`] on
    ///   `current`.
    ///
    /// Beats and notes are compared with the ones of the same origin in the
    /// same bar of `baseline`; a copied or moved one with the closest rendering
    /// of its origin. A beat keeps the length the file gives it only where it
    /// stands in its own bar as before. A beat of `baseline` without an origin
    /// that still stands unchanged, such as a rest filling a bar, is not
    /// written unless something new or of another length follows it in its
    /// voice. A rest of the file that the caller does not show and that is
    /// nothing but silence gives way to what is new or re-timed in its voice.
    /// An unedited copy of a whole bar, which keeps the bar's origin, is a copy
    /// of the file's bar with all its voices.
    ///
    /// `as_shown` names bars and tracks, counted from one, to write with the
    /// voices, onsets and lengths of `current` instead of into the file's own.
    /// Such a bar keeps its clef and the content no reader knows, and its beats
    /// and notes keep theirs; what `current` does not show in it is left out.
    ///
    /// # Errors
    ///
    /// Returns [`crate::Error::Malformed`] when `source` was not read from a
    /// `.gp` file. Returns [`crate::Error::Format`] with an [`EditsError`] as
    /// its source, naming every bar at once, when something would be saved at
    /// another time than the edit puts it.
    pub fn write_edits(
        source: &Document,
        baseline: &Document,
        current: &Document,
        as_shown: &[(usize, usize)],
    ) -> Result<Vec<u8>> {
        let Some(state) = &source.source else {
            return Err(Error::Malformed(
                "the source document was not read from a .gp file".into(),
            ));
        };
        if baseline.reads_as(current) {
            return Ok(state.container.clone());
        }
        let mut entries = state.entries.clone();
        stylesheet::apply(
            &mut entries,
            baseline.stylesheet.as_ref(),
            current.stylesheet.as_ref(),
        )?;
        let donors: Vec<&SourceState> = source
            .donors
            .iter()
            .chain(&current.donors)
            .chain(&current.source)
            .map(Arc::as_ref)
            .filter(|donor| donor.id != state.id)
            .collect();
        let plan = edits::plan(state, baseline, current, as_shown)?;
        let patched = patch::patch_edits(plan, baseline, state, &donors)?;
        if patched == state.payload && entries == state.entries {
            return Ok(state.container.clone());
        }
        if state.imported.tracks.len() != current.tracks.len() {
            entries = entries_for_tracks(&entries, current.tracks.len())?;
        }
        container::write_payload_with_entries(&patched, &entries)
    }

    /// Reads a GP7/8 container and reports the content the document cannot keep:
    /// automations other than tempo (and the bar-zero sound choice) and stylesheets.
    ///
    /// # Errors
    ///
    /// Returns the errors of [`ReadFormat::read`].
    pub fn read_with_report(bytes: &[u8]) -> Result<(Document, Vec<Dropped>)> {
        let doc = <Self as ReadFormat>::read(bytes)?;
        // The report parses the score again, so only a caller who asks for it pays.
        let dropped = match &doc.source {
            Some(source) => dropped::dropped(
                &parse_xml_with_limits(&source.payload, DEFAULT_XML_LIMITS)?,
                &source.entries,
            )?,
            None => Vec::new(),
        };
        Ok((doc, dropped))
    }
}

impl ReadFormat for Gp {
    const NAME: &'static str = "gp";

    /// A zip archive whose payload names a score. Cheap enough to try on any
    /// input, and wrong only for an archive that coincidentally holds a file
    /// with that name.
    fn detect(bytes: &[u8]) -> bool {
        bytes.starts_with(b"PK\x03\x04") && container::read_payload(bytes).is_ok()
    }

    fn read(bytes: &[u8]) -> Result<Document> {
        Self::read_with_limits(bytes, DEFAULT_CONTAINER_LIMITS, DEFAULT_XML_LIMITS)
    }
}

impl WriteFormat for Gp {
    const NAME: &'static str = "gp";

    fn write(doc: &Document) -> Result<Vec<u8>> {
        if let Some(source) = &doc.source {
            if doc.reads_as(&source.imported) {
                return Ok(source.container.clone());
            }
            let mut entries = source.entries.clone();
            stylesheet::apply(
                &mut entries,
                source.stylesheet.as_ref(),
                doc.stylesheet.as_ref(),
            )?;
            let donors: Vec<&SourceState> = doc.donors.iter().map(Arc::as_ref).collect();
            let patched = patch::patch(doc, source, &donors)?;
            if patched == source.payload && entries == source.entries {
                return Ok(source.container.clone());
            }
            // Views of an unchanged set of tracks stay as the file had them.
            let entries = if source.baseline.matches("<Track id=").count() == doc.tracks.len() {
                entries
            } else {
                entries_for_tracks(&entries, doc.tracks.len())?
            };
            return container::write_payload_with_entries(&patched, &entries);
        }
        let generated = write::write(doc);
        let mut entries = scratch_entries(&generated, doc.tracks.len())?;
        stylesheet::apply(&mut entries, None, doc.stylesheet.as_ref())?;
        container::write_entries(&entries)
    }
}

/// Entries for a document with no source container. Guitar Pro 8 refuses an
/// archive that holds only the score, so this adds the entries it needs, in
/// the order of the archive it was tested with.
fn scratch_entries(payload: &str, tracks: usize) -> Result<Vec<(String, Vec<u8>)>> {
    // One full-score view with no tracks; reconciling it adds one view per track.
    let seed = [0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 1];
    let mut layout = vec![0, 0, 0, 4, 0, 0];
    layout.resize(16, 0xff);
    Ok(vec![
        ("VERSION".into(), b"7.0".to_vec()),
        (
            "Content/PartConfiguration".into(),
            reconcile_part_configuration(&seed, tracks)?,
        ),
        ("Content/LayoutConfiguration".into(), layout),
        ("Content/score.gpif".into(), payload.as_bytes().to_vec()),
    ])
}

fn entries_for_tracks(
    source: &[(String, Vec<u8>)],
    tracks: usize,
) -> Result<Vec<(String, Vec<u8>)>> {
    let mut entries = source.to_vec();
    if let Some((_, data)) = entries
        .iter_mut()
        .find(|(name, _)| name == "Content/PartConfiguration")
    {
        *data = reconcile_part_configuration(data, tracks)?;
    }
    Ok(entries)
}

fn reconcile_part_configuration(data: &[u8], tracks: usize) -> Result<Vec<u8>> {
    let mut cursor = 0;
    let view_count = read_config_count(data, &mut cursor)?;
    let mut views = Vec::new();
    for _ in 0..view_count {
        let multirest = *data.get(cursor).ok_or_else(unreadable_part_configuration)?;
        cursor += 1;
        let groups = read_config_count(data, &mut cursor)?;
        let end = cursor
            .checked_add(groups)
            .ok_or_else(unreadable_part_configuration)?;
        let notation = data
            .get(cursor..end)
            .ok_or_else(unreadable_part_configuration)?
            .to_vec();
        cursor = end;
        views.push((multirest, notation));
    }
    if views.is_empty() {
        return Err(unreadable_part_configuration());
    }

    let mut full_score = views.remove(0);
    full_score.1.resize(tracks, 2);
    full_score.1.truncate(tracks);
    views.truncate(tracks);
    views.resize_with(tracks, || (0, vec![2]));

    let view_count: i32 = tracks
        .checked_add(1)
        .and_then(|count| count.try_into().ok())
        .ok_or_else(unreadable_part_configuration)?;
    let mut output = view_count.to_be_bytes().to_vec();
    for (multirest, groups) in std::iter::once(full_score).chain(views) {
        let group_count: i32 = groups
            .len()
            .try_into()
            .map_err(|_| unreadable_part_configuration())?;
        output.push(multirest);
        output.extend_from_slice(&group_count.to_be_bytes());
        output.extend_from_slice(&groups);
    }
    output.extend_from_slice(
        data.get(cursor..)
            .ok_or_else(unreadable_part_configuration)?,
    );
    Ok(output)
}

fn read_config_count(data: &[u8], cursor: &mut usize) -> Result<usize> {
    let end = cursor
        .checked_add(4)
        .ok_or_else(unreadable_part_configuration)?;
    let bytes = data
        .get(*cursor..end)
        .ok_or_else(unreadable_part_configuration)?;
    let count = i32::from_be_bytes(
        bytes
            .try_into()
            .map_err(|_| unreadable_part_configuration())?,
    );
    *cursor = end;
    count
        .try_into()
        .map_err(|_| unreadable_part_configuration())
}

fn unreadable_part_configuration() -> Error {
    Error::Malformed("unreadable PartConfiguration".into())
}

/// Parses an XML payload directly, without the surrounding container.
///
/// # Errors
///
/// Returns [`crate::Error::Malformed`] if the XML is not a GPIF score with a valid time
/// signature, [`crate::Error::LimitExceeded`] if it exceeds the default XML limits, and
/// [`crate::Error::Format`] if the XML is not well formed.
pub fn parse_payload(xml: &str) -> Result<Document> {
    parse::parse(xml)
}

/// Parses a GPIF payload using caller-supplied XML limits.
///
/// # Errors
///
/// Returns [`crate::Error::Malformed`] if the XML is not a GPIF score with a valid time
/// signature, [`crate::Error::LimitExceeded`] if it exceeds `limits`, and
/// [`crate::Error::Format`] if the XML is not well formed.
pub fn parse_payload_with_limits(xml: &str, limits: XmlLimits) -> Result<Document> {
    parse::parse_with_limits(xml, limits)
}

/// Serialises to an XML payload, without wrapping it in a container.
pub fn write_payload(doc: &Document) -> String {
    write::write(doc)
}

#[cfg(test)]
#[path = "mod_test.rs"]
mod tests;
