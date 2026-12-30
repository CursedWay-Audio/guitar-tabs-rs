use super::*;

const E_STANDARD: [i32; 6] = [40, 45, 50, 55, 59, 64];

#[test]
fn open_strings_and_low_positions_come_first() {
    let placements = finger(&[vec![45], vec![47], vec![52]], &E_STANDARD).expect("playable");
    assert_eq!(placements, [vec![(1, 0)], vec![(1, 2)], vec![(2, 2)]]);
}

#[test]
fn a_chord_gets_one_note_per_string() {
    // An E5 power chord with the octave: three strings, never two notes on one.
    let placements = finger(&[vec![40, 47, 52]], &E_STANDARD).expect("playable");
    let mut strings: Vec<u32> = placements[0].iter().map(|(string, _)| *string).collect();
    strings.dedup();
    assert_eq!(strings.len(), 3);
    assert_eq!(placements[0], [(0, 0), (1, 2), (2, 2)]);
}

#[test]
fn a_high_run_stays_in_one_position() {
    // A run around the 12th fret: moving the hand back to the nut for each
    // note would cost more than staying put.
    let run = [vec![64 + 12], vec![64 + 14], vec![64 + 12], vec![59 + 13]];
    let placements = finger(&run, &E_STANDARD).expect("playable");
    let frets: Vec<i32> = placements.iter().map(|p| p[0].1).collect();
    assert!(
        frets.iter().all(|fret| (10..=15).contains(fret)),
        "{frets:?}"
    );
}

#[test]
fn an_unplayable_chord_reports_its_index() {
    // Two notes only the low string can reach.
    assert_eq!(finger(&[vec![40], vec![41, 42]], &E_STANDARD), Err(1));
}

#[test]
fn a_stretch_beyond_seven_frets_is_not_played() {
    // Two strings, E2 and C#3: F2 is fret 1 of the low string, so E4 needs
    // fret 15 of the other (a 14-fret stretch) and G3 fret 6 (5 frets).
    assert_eq!(finger(&[vec![41, 64]], &[40, 49]), Err(0));
    assert!(finger(&[vec![41, 55]], &[40, 49]).is_ok());
}

#[test]
fn a_wide_chord_on_a_long_tuning_finishes() {
    // Twelve strings a semitone apart and a twelve-note cluster: 12! orderings
    // without the search budget.
    let tuning: Vec<i32> = (40..52).collect();
    let chord: Vec<i32> = (52..64).collect();
    assert!(finger(&[chord], &tuning).is_ok());
}

const DROP_D: [i32; 6] = [38, 45, 50, 55, 59, 64];

#[test]
fn a_drop_tuning_power_chord_is_one_finger_across_the_low_strings() {
    // D3 A3, also after a chord low on the neck, and with the octave.
    let placements =
        finger(&[vec![40, 47], vec![50, 57], vec![50, 57, 62]], &DROP_D).expect("playable");
    assert_eq!(placements[1], [(0, 12), (1, 12)]);
    assert_eq!(placements[2], [(0, 12), (1, 12), (2, 12)]);
}

#[test]
fn a_skipped_string_costs_except_in_the_octave_shape() {
    // A2 E3 in E standard: (0,5)+(2,2) is lower but skips a string.
    let fifth = finger(&[vec![45, 52]], &E_STANDARD).expect("playable");
    assert_eq!(fifth[0], [(1, 0), (2, 2)]);
    let high = finger(&[vec![50, 57]], &E_STANDARD).expect("playable");
    assert_eq!(high[0][1].0 - high[0][0].0, 1, "{high:?}");
    // F2 F3: the usual octave shape, a string apart.
    let octave = finger(&[vec![41, 53]], &E_STANDARD).expect("playable");
    assert_eq!(octave[0], [(0, 1), (2, 3)]);
}

#[test]
fn a_chord_struck_again_keeps_its_shape() {
    let chord = vec![57, 64];
    let run = [vec![45], chord.clone(), chord.clone(), vec![76]];
    let placements = finger(&run, &E_STANDARD).expect("playable");
    assert_eq!(placements[1], placements[2]);
}

#[test]
fn a_chord_repeated_later_keeps_its_shape() {
    let chord = vec![57, 64];
    let run = [vec![41], chord.clone(), vec![84], chord.clone(), vec![84]];
    let placements = finger(&run, &E_STANDARD).expect("playable");
    assert_eq!(placements[1], placements[3]);
}
