use super::*;
use crate::fixtures::power_chords;

const C: KeySignature = KeySignature::new(0, false);
const G: KeySignature = KeySignature::new(7, false);
const D_MINOR: KeySignature = KeySignature::new(2, true);

#[test]
fn the_key_in_force_is_the_last_one_set() {
    let mut doc = power_chords();
    doc.key = Some(G);
    doc.master_bars[1].key = Some(D_MINOR);
    assert_eq!(doc.key_at(0), Some(G));
    assert_eq!(doc.key_at(1), Some(D_MINOR));
    assert_eq!(doc.key_at(doc.master_bars.len() + 5), Some(D_MINOR));
    doc.master_bars[0].key = Some(C);
    assert_eq!(doc.key_at(0), Some(C), "bar 1 wins over the document");
}

#[test]
fn setting_the_keys_in_force_marks_only_the_changes() {
    let mut doc = power_chords();
    let bars = doc.master_bars.len();
    let mut keys = vec![None; bars];
    keys[1] = Some(G);
    doc.set_bar_keys(&keys);
    assert_eq!(doc.key, None);
    assert_eq!(doc.master_bars[0].key, None);
    assert_eq!(doc.master_bars[1].key, Some(G));
    assert_eq!(
        doc.bar_keys(),
        keys.iter()
            .enumerate()
            .map(|(i, k)| match i {
                0 => None,
                1 => *k,
                _ => Some(C),
            })
            .collect::<Vec<_>>()
    );
}

#[test]
fn a_spelling_is_kept_only_when_it_is_not_the_usual_one() {
    for (count, minor) in (-7..=7).flat_map(|count| [(count, false), (count, true)]) {
        let key = KeySignature::from_accidentals(count, minor).unwrap();
        assert_eq!(key.accidental_count(), count, "{minor}");
        assert_eq!(
            key.accidentals.is_some(),
            count < -5 && count != 6 || count > 6
        );
    }
    assert_eq!(KeySignature::from_accidentals(1, false), Some(G));
    assert_eq!(KeySignature::from_accidentals(8, false), None);
}

#[test]
fn a_count_that_names_another_tonic_is_ignored() {
    let flats = KeySignature::from_accidentals(-6, false).unwrap();
    let moved = KeySignature { tonic: 7, ..flats };
    assert_eq!(moved.accidental_count(), 1);
}

#[cfg(feature = "json")]
#[test]
fn a_document_saved_without_a_spelling_still_loads() {
    let json = serde_json::to_string(&G).unwrap();
    assert!(!json.contains("accidentals"), "{json}");
    assert_eq!(serde_json::from_str::<KeySignature>(&json).unwrap(), G);
}
