use super::*;
use crate::fixtures::power_chords;

const C: KeySignature = KeySignature {
    tonic: 0,
    minor: false,
};
const G: KeySignature = KeySignature {
    tonic: 7,
    minor: false,
};
const D_MINOR: KeySignature = KeySignature {
    tonic: 2,
    minor: true,
};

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
