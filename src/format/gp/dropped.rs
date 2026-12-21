//! What a GPIF score holds that the model has no place for.
//!
//! Shallow on purpose: it names and counts the recognised content, it does not
//! describe it. The decision is a pure function of the XML tree and the names
//! of the container entries.

use super::dom::Element;
use crate::error::Result;
use crate::format::Dropped;

/// Counts what the reader recognises but drops, in a stable order.
pub(super) fn dropped(root: &Element, entries: &[(String, Vec<u8>)]) -> Result<Vec<Dropped>> {
    let (_, automations) = super::automations::read(root)?;
    let stylesheets = entries
        .iter()
        .filter(|(name, data)| {
            name.contains("Stylesheet")
                && !(name == super::stylesheet::ENTRY && super::stylesheet::decode(data).is_some())
        })
        .count();
    let properties = super::xproperties::dropped(root);
    Ok([
        ("automations", automations),
        ("extended properties", properties),
        ("stylesheets", stylesheets),
    ]
    .into_iter()
    .filter(|(_, count)| *count > 0)
    .map(|(what, count)| Dropped { what, count })
    .collect())
}

#[cfg(test)]
#[path = "dropped_test.rs"]
mod tests;
