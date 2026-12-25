use super::*;
use crate::model::{Beat, NoteValue, Rhythm};

fn voice(id: u32, origins: &[u32]) -> Voice {
    let beat = |&id| Beat {
        id,
        rhythm: Rhythm::new(NoteValue::Quarter),
        notes: Vec::new(),
        dynamic: None,
        pick_stroke: None,
        chord_diagram: None,
        extended_properties: Vec::new(),
        origin: Some(Origin { source: 1, id }),
    };
    Voice {
        id,
        beats: origins.iter().map(beat).collect(),
    }
}

#[test]
fn a_use_the_caller_was_not_shown_is_kept_and_a_shown_one_it_dropped_is_not() {
    let bar = Bar {
        id: 0,
        clef: None,
        voices: vec![voice(0, &[5, 5]), voice(1, &[5])],
        extended_properties: Vec::new(),
        origin: None,
    };
    let origin = Origin { source: 1, id: 5 };
    let mut holders = Holders::new(&bar, [origin, origin].into_iter(), std::iter::empty());
    assert_eq!(holders.claim(Some(origin)), (Some((0, 0)), Some(0)));
    holders.keep_unshown_beats();
    assert_eq!(holders.kept, HashSet::from([(1, 0)]));
}
