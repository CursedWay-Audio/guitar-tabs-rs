use super::*;
use crate::format::midi_import::smf::Smf;
use std::collections::BTreeMap;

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
        &BTreeMap::new(),
    );
    assert_eq!(
        part.chords,
        [
            Chord {
                start: 0,
                end: 480,
                pitches: vec![40, 47],
                velocities: vec![100; 2],
                technique: None,
            },
            Chord {
                start: 480,
                end: 600,
                pitches: vec![45],
                velocities: vec![100],
                technique: None,
            }
        ]
    );
}

#[test]
fn a_gap_is_written_with_the_fewest_rhythms() {
    let layout = layout(1.0);
    let part = Part::quantize(&layout, &[120], &[], &BTreeMap::new());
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

#[test]
fn a_keyswitch_holds_until_the_next_one_and_does_not_pick_the_grid() {
    let layout = layout(1.0);
    let keyswitches = BTreeMap::from([(25, Some(Technique::PalmMute))]);
    let part = Part::quantize(
        &layout,
        &[120],
        &[
            raw(0.0, 100.0, 40),
            raw(485.0, 500.0, 25),
            raw(480.0, 600.0, 45),
            raw(960.0, 1080.0, 45),
        ],
        &keyswitches,
    );
    let marks: Vec<(u64, Option<Technique>)> = part
        .chords
        .iter()
        .map(|chord| (chord.start, chord.technique))
        .collect();
    assert_eq!(
        marks,
        [
            (0, None),
            (480, Some(Technique::PalmMute)),
            (960, Some(Technique::PalmMute))
        ]
    );
}

#[test]
fn dropping_walks_up_from_the_lowest_note() {
    let layout = layout(1.0);
    let notes = [40, 41, 45].map(|pitch| raw(0.0, 480.0, pitch));
    let mut part = Part::quantize(&layout, &[120], &notes, &BTreeMap::new());
    let spec = TrackSpec {
        source: crate::format::midi_import::Source::Index(0),
        name: "Guitar".into(),
        instrument: Instrument::Guitar,
        tuning: vec![40, 45, 50, 55, 59, 64],
    };
    // F2 does not fit beside E2; A2 above it still does.
    assert_eq!(part.drop_unplayable(&layout, &spec)[0].notes, [41]);
    assert_eq!(part.chords[0].pitches, [40, 45]);
}
