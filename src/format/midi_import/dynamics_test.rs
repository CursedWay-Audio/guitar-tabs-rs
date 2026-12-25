use super::*;

fn dynamics(velocities: &[u8]) -> Vec<Option<&'static str>> {
    let chords: Vec<[u8; 1]> = velocities.iter().map(|&v| [v]).collect();
    let chords: Vec<&[u8]> = chords.iter().map(|c| c.as_slice()).collect();
    plan(&chords).into_iter().map(|s| s.dynamic).collect()
}

#[test]
fn a_passage_takes_one_dynamic() {
    assert_eq!(dynamics(&[33, 34, 32]), [Some("PP"); 3]);
    assert_eq!(dynamics(&[100, 101, 99]), [None; 3]);
    assert_eq!(
        dynamics(&[100, 100, 33, 33]),
        [None, None, Some("PP"), Some("PP")]
    );
}

#[test]
fn each_note_of_a_chord_is_marked_on_its_own() {
    let strikes = plan(&[&[100, 48]]);
    assert_eq!(strikes[0].dynamic, None);
    assert_eq!(strikes[0].marks, [None, Some(Technique::Ghost)]);
}
