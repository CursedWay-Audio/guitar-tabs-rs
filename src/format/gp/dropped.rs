//! What a GPIF score holds that the model has no place for.
//!
//! Shallow on purpose: it names and counts the recognised content, it does not
//! describe it. The decision is a pure function of the XML tree and the names
//! of the container entries.

use super::dom::Element;
use crate::format::Dropped;

fn kind(automation: &Element) -> Option<&str> {
    // GP8 spells the kind as a child element, GP7 as an attribute.
    automation.child_text("Type").or(automation.attr("type"))
}

fn bar_zero_sound(automation: &Element) -> bool {
    kind(automation) == Some("Sound") && automation.child_text("Bar") == Some("0")
}

/// Automations the reader ignores: every master-track one but the tempo changes, and every
/// track one but the bar-zero sound choice, which selects the track's program.
fn automations(root: &Element) -> usize {
    let master = root
        .child("MasterTrack")
        .and_then(|master| master.child("Automations"))
        .into_iter()
        .flat_map(|list| list.children_named("Automation"))
        .filter(|automation| kind(automation) != Some("Tempo"))
        .count();
    let tracks = root
        .child("Tracks")
        .into_iter()
        .flat_map(|tracks| tracks.children_named("Track"))
        .flat_map(|track| {
            track
                .child("Automations")
                .into_iter()
                .flat_map(|list| list.children_named("Automation"))
                .chain(track.children_named("Automation"))
        })
        .filter(|automation| !bar_zero_sound(automation))
        .count();
    master + tracks
}

/// Counts what the reader recognises but drops, in a stable order.
pub(super) fn dropped(root: &Element, entries: &[String]) -> Vec<Dropped> {
    let stylesheets = entries
        .iter()
        .filter(|name| name.contains("Stylesheet"))
        .count();
    [
        ("automations", automations(root)),
        ("stylesheets", stylesheets),
    ]
    .into_iter()
    .filter(|(_, count)| *count > 0)
    .map(|(what, count)| Dropped { what, count })
    .collect()
}

#[cfg(test)]
#[path = "dropped_test.rs"]
mod tests;
