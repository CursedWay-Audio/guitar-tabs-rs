use serde::{Deserialize, Serialize};

/// Where a node was read from: the element of an opened file it stands for.
///
/// Opaque. A reader sets it, and copying or moving a node carries it along, so a
/// writer that keeps the source file can write back everything the model does
/// not hold. A node without one is written from the model alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize, Serialize)]
pub struct Origin {
    /// Fingerprint of the score it was read from.
    pub(crate) source: u64,
    /// Identity of the element in that score.
    pub(crate) id: u32,
}

#[cfg(test)]
#[path = "origin_test.rs"]
mod tests;
