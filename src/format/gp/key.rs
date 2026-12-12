//! The score key as GPIF spells it: `<Key>` of a master bar, a signed accidental count and a mode.

use crate::model::KeySignature;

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

/// The key of the first master bar; none for C major, which is what a score without a key writes.
pub(super) fn read(first_master_bar: &Element) -> Option<KeySignature> {
    let key = first_master_bar.child("Key")?;
    let count: i32 = key.child_text("AccidentalCount")?.trim().parse().ok()?;
    let minor = key
        .child_text("Mode")
        .is_some_and(|mode| mode.trim().eq_ignore_ascii_case("minor"));
    if count == 0 && !minor {
        return None;
    }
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
mod tests {
    use super::*;

    #[test]
    fn counts_follow_the_circle_of_fifths() {
        let key = |tonic, minor| KeySignature { tonic, minor };
        assert_eq!(accidentals(key(0, false)), 0);
        assert_eq!(accidentals(key(7, false)), 1); // G major
        assert_eq!(accidentals(key(5, false)), -1); // F major
        assert_eq!(accidentals(key(1, true)), 4); // C# minor
        assert_eq!(accidentals(key(9, true)), 0); // A minor
        assert_eq!(accidentals(key(10, false)), -2); // Bb major
    }
}
