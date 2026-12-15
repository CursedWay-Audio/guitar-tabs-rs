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
    let start = std::time::Instant::now();
    assert!(finger(&[chord], &tuning).is_ok());
    assert!(start.elapsed().as_secs() < 5);
}
