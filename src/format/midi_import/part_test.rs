use super::*;
use crate::format::midi_import::smf::Smf;

fn layout(bars: f64) -> Layout {
    let mut layout = Layout::new(&Smf::default(), bars * 1920.0).expect("lays out");
    layout.trim((bars * 1920.0) as u64);
    layout
}

fn raw(start: f64, end: f64, pitch: u8) -> RawNote {
    RawNote {
        start,
        end,
        pitch,
        velocity: 100,
    }
}

#[test]
fn durations_run_from_a_whole_to_a_sixty_fourth_triplet() {
    let durations = durations();
    assert_eq!(durations.first().map(|d| d.0), Some(2880));
    assert_eq!(durations.last().map(|d| d.0), Some(20));
}

#[test]
fn a_held_chord_is_cut_at_the_next_onset() {
    let layout = layout(1.0);
    let part = Part::quantize(
        &layout,
        &[120],
        &[
            raw(0.0, 900.0, 40),
            raw(5.0, 400.0, 47),
            raw(480.0, 600.0, 45),
            raw(481.0, 590.0, 45),
        ],
    );
    assert_eq!(
        part.chords,
        [
            Chord {
                start: 0,
                end: 480,
                pitches: vec![40, 47],
                velocities: vec![100; 2]
            },
            Chord {
                start: 480,
                end: 600,
                pitches: vec![45],
                velocities: vec![100]
            }
        ]
    );
}

#[test]
fn a_gap_is_written_with_the_fewest_rhythms() {
    let layout = layout(1.0);
    let part = Part::quantize(&layout, &[120], &[]);
    // Seven sixteenths: a dotted quarter and a sixteenth are the fewest pieces.
    let rhythms = part.rhythms(&layout, 0, 120, 960).expect("fits");
    assert_eq!(
        rhythms,
        [
            Rhythm {
                value: NoteValue::Quarter,
                dots: 1,
                tuplet: None
            },
            Rhythm::new(NoteValue::Sixteenth)
        ]
    );
}
