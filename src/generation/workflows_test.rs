use super::*;

use crate::fixtures;
use crate::generation::drums::voices;
use crate::generation::rhythm::{BassGenerationConfig, BassProfile};

#[test]
fn generated_tracks_use_the_clef_of_their_instrument() {
    let mut doc = fixtures::power_chords();
    let drums = DrumProfile {
        kick_voice: voices::ACOUSTIC_BASS_DRUM,
        snare_voice: voices::ACOUSTIC_SNARE,
        cymbal_voice: voices::CLOSED_HI_HAT,
        kick_probability: 100,
        snare_probability: 100,
        cymbal_probability: 100,
    };
    let bass = BassProfile {
        min_midi: 28,
        max_midi: 52,
        max_leap: 7,
        accent_velocity: 110,
        normal_velocity: 90,
    };
    let drums = generate_drums(&mut doc, &[0], &drums, 42, 120).unwrap();
    let bass = generate_bass(&mut doc, &[0], BassGenerationConfig::new(bass)).unwrap();
    let clefs = |track: usize| -> std::collections::BTreeSet<Option<String>> {
        doc.master_bars
            .iter()
            .map(|master| {
                let id = master.bar_ids[track] as u32;
                doc.bars
                    .iter()
                    .find(|bar| bar.id == id)
                    .unwrap()
                    .clef
                    .clone()
            })
            .collect()
    };
    assert_eq!(clefs(bass.track_index), [Some("F4".to_string())].into());
    assert_eq!(
        clefs(drums.track_index),
        [Some("Neutral".to_string())].into()
    );
}
