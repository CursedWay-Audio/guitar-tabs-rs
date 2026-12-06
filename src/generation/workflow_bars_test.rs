use super::*;

fn hit(step: u32, duration_steps: u32) -> BassHit {
    BassHit {
        step,
        midi: 37,
        velocity: 90,
        accent: false,
        fill: false,
        duration_steps,
    }
}

#[test]
fn bass_bars_use_the_bass_clef_and_drum_bars_the_neutral_one() {
    let position = BassFretPosition { string: 0, fret: 0 };
    let bass = build_bass_bar(16, &[hit(0, 4)], &[position]).unwrap();
    // Guitar Pro draws a pitched staff with a neutral clef as percussion.
    assert_eq!(bass.clef.as_deref(), Some("F4"));
    assert_eq!(build_drum_bar(16, &[]).clef.as_deref(), Some("Neutral"));
}

#[test]
fn a_bass_bar_is_filled_to_its_length_with_rests() {
    let position = BassFretPosition { string: 0, fret: 0 };
    let bar = build_bass_bar(12, &[hit(4, 2)], &[position]).unwrap();
    let steps: u32 = bar.voices[0]
        .beats
        .iter()
        .map(|beat| {
            let (num, den) = beat.rhythm.as_fraction();
            (num * 16 / den) as u32
        })
        .sum();
    assert_eq!(steps, 12);
}

#[test]
fn bass_positions_must_match_the_hits() {
    assert!(build_bass_bar(16, &[hit(0, 4)], &[]).is_err());
}
