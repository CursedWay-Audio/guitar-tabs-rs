use super::*;

#[test]
fn velocity_does_not_depend_on_the_order_of_techniques() {
    assert_eq!(
        note_velocity(100, &[Technique::Ghost, Technique::Accent]),
        note_velocity(100, &[Technique::Accent, Technique::Ghost]),
    );
    assert_eq!(
        note_velocity(100, &[Technique::Ghost, Technique::Accent]),
        70
    );
}

#[test]
fn a_dynamic_in_one_voice_applies_to_all_voices_only_from_its_position() {
    let mut source = crate::fixtures::power_chords();
    let mut bar = source.bars[0].clone();
    for voice in &mut bar.voices {
        for beat in &mut voice.beats {
            beat.dynamic = None;
        }
    }
    bar.voices[0].beats[1].dynamic = Some("pp".into());
    let second = bar.voices[0].clone();
    bar.voices.push(second);
    bar.voices[1].beats[1].dynamic = None;

    let marks = bar_dynamics(&bar, 1000);
    let at = super::super::ticks(bar.voices[0].beats[0].rhythm);
    assert_eq!(
        marks,
        vec![(1000 + at, 33)],
        "one mark, at beat 1, not at the bar start"
    );
    source.bars[0] = bar;
    assert!(!super::super::write(&source).is_empty());
}
