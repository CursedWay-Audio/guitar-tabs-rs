//! Format adapters.
//!
//! The core — [`crate::model`], [`crate::inspect`], [`crate::edits`] — knows
//! nothing about files. Everything that reads or writes one implements a trait
//! here, so a new format is an addition rather than an edit.
//!
//! # Two traits, not one
//!
//! Reading and writing are separate capabilities because not every format can
//! do both. A `.gp` file round-trips; a rendering does not, and never will.
//!
//! | adapter | [`ReadFormat`] | [`WriteFormat`] |
//! | --- | :-: | :-: |
//! | `gp` | yes | yes |
//! | `gp3`, `gp4`, `gp5`, `gpx` | yes | no |
//! | ascii, html, pdf, wav | no | yes |
//! | midi | yes | yes |
//!
//! A single trait would force a rendering to supply a `read` that fails at run
//! time, and would invite a round-trip test that cannot pass. Split, the
//! round-trip invariant has an exact meaning: it applies to every adapter
//! implementing both traits, and to nothing else.

use crate::error::Result;
use crate::model::Document;

#[cfg(feature = "gp")]
pub mod gp;

#[cfg(feature = "gpx")]
pub mod gpx;
#[cfg(any(feature = "gp3", feature = "gp4", feature = "gp5"))]
pub mod legacy;

#[cfg(feature = "ascii")]
pub mod ascii;
#[cfg(feature = "html")]
pub mod html;
#[cfg(feature = "midi")]
pub mod midi;
#[cfg(feature = "midi")]
pub mod midi_import;
#[cfg(feature = "musicxml")]
pub mod musicxml;
#[cfg(feature = "pdf")]
pub mod pdf;
#[cfg(any(feature = "html", feature = "pdf"))]
mod tab;
#[cfg(feature = "wav")]
pub mod wav;

/// A kind of content a reader recognised in a file and could not keep.
///
/// Readers that report what they drop return these alongside the document,
/// counted by kind, so a conversion never loses content silently.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dropped {
    /// What was dropped, such as `chord diagrams`.
    pub what: &'static str,
    /// How many times it occurred in the file.
    pub count: usize,
}

/// A format that can be parsed into a [`Document`].
pub trait ReadFormat {
    /// Short identifier, used in errors and diagnostics.
    const NAME: &'static str;

    /// Whether these bytes look like this format.
    ///
    /// Cheap and best-effort: a `true` means [`read`](ReadFormat::read) is
    /// worth attempting, not that it will succeed.
    fn detect(bytes: &[u8]) -> bool;

    /// Parses bytes into a document.
    ///
    /// # Errors
    ///
    /// Returns an error if the bytes are not valid for this format; the variant is the
    /// adapter's choice.
    fn read(bytes: &[u8]) -> Result<Document>;
}

/// A format a [`Document`] can be serialised to.
///
/// Implemented alone by renderings, which are deliberately lossy: an ASCII tab
/// or a PDF is a view of a score, not a container for one.
pub trait WriteFormat {
    /// Short identifier, used in errors and diagnostics.
    const NAME: &'static str;

    /// Serialises a document.
    ///
    /// # Errors
    ///
    /// Returns an error if the document cannot be represented in this format; the variant is the
    /// adapter's choice.
    fn write(doc: &Document) -> Result<Vec<u8>>;
}

/// Reads bytes using whichever compiled-in format claims them.
///
/// Returns [`crate::Error::UnknownFormat`] when none does.
///
/// # Errors
///
/// Returns the error of the format that claimed the bytes if it fails to read them.
pub fn read_any(bytes: &[u8]) -> Result<Document> {
    #[cfg(feature = "gp")]
    if <gp::Gp as ReadFormat>::detect(bytes) {
        return <gp::Gp as ReadFormat>::read(bytes);
    }
    #[cfg(feature = "gpx")]
    if <gpx::Gpx as ReadFormat>::detect(bytes) {
        return <gpx::Gpx as ReadFormat>::read(bytes);
    }
    #[cfg(feature = "gp3")]
    if <legacy::Gp3 as ReadFormat>::detect(bytes) {
        return <legacy::Gp3 as ReadFormat>::read(bytes);
    }
    #[cfg(feature = "gp4")]
    if <legacy::Gp4 as ReadFormat>::detect(bytes) {
        return <legacy::Gp4 as ReadFormat>::read(bytes);
    }
    #[cfg(feature = "gp5")]
    if <legacy::Gp5 as ReadFormat>::detect(bytes) {
        return <legacy::Gp5 as ReadFormat>::read(bytes);
    }
    #[cfg(feature = "midi")]
    if <midi::Midi as ReadFormat>::detect(bytes) {
        return <midi::Midi as ReadFormat>::read(bytes);
    }
    let _ = bytes;
    Err(crate::Error::UnknownFormat)
}
