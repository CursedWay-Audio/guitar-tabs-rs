//! The score key as GPIF spells it: `<Key>` of a master bar, a signed accidental count and a mode.

use crate::model::{Document, KeySignature, C_MAJOR};

use super::dom::Element;

/// The `<Key>` element for a score with this key; C major when there is none.
pub(super) fn xml(key: Option<KeySignature>) -> String {
    let (count, mode) = match key {
        Some(key) => (accidentals(key), if key.minor { "Minor" } else { "Major" }),
        None => (0, "Major"),
    };
    let spell = if count < 0 { "Flats" } else { "Sharps" };
    format!("<Key><AccidentalCount>{count}</AccidentalCount><Mode>{mode}</Mode><TransposeAs>{spell}</TransposeAs></Key>")
}

/// Reads the key of every master bar into `doc`: the first into [`Document::key`], none for C
/// major, and each later change onto its bar. A master bar without `<Key>` changes nothing.
pub(super) fn read(root: &Element, doc: &mut Document) {
    let masters = root
        .child("MasterBars")
        .into_iter()
        .flat_map(|list| list.children_named("MasterBar"));
    let mut running = C_MAJOR;
    for (bar, master) in masters.enumerate() {
        let Some(key) = signature(master) else {
            continue;
        };
        if bar == 0 {
            doc.key = (key != C_MAJOR).then_some(key);
        } else if key != running {
            if let Some(master) = doc.master_bars.get_mut(bar) {
                master.key = Some(key);
            }
        }
        running = key;
    }
}

fn signature(master_bar: &Element) -> Option<KeySignature> {
    let key = master_bar.child("Key")?;
    let count: i32 = key.child_text("AccidentalCount")?.trim().parse().ok()?;
    let minor = key
        .child_text("Mode")
        .is_some_and(|mode| mode.trim().eq_ignore_ascii_case("minor"));
    let major_tonic = (count * 7).rem_euclid(12);
    let tonic = if minor {
        (major_tonic + 9) % 12
    } else {
        major_tonic
    };
    Some(KeySignature {
        tonic: tonic as i8,
        minor,
    })
}

/// Sharps (positive) or flats (negative) in the signature, in -6..=6.
fn accidentals(key: KeySignature) -> i32 {
    let major_tonic = if key.minor {
        i32::from(key.tonic) + 3
    } else {
        i32::from(key.tonic)
    };
    let count = (major_tonic * 7).rem_euclid(12);
    if count > 6 {
        count - 12
    } else {
        count
    }
}

#[cfg(test)]
#[path = "key_test.rs"]
mod tests;
