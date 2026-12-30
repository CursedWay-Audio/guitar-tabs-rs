use super::*;
use crate::model::{NoteValue, Rhythm, Technique};

/// A format 1 MIDI file: each track is a list of (absolute tick, event bytes).
pub(super) fn smf_bytes(division: u16, tracks: &[Vec<(u32, Vec<u8>)>]) -> Vec<u8> {
    let mut out = b"MThd".to_vec();
    out.extend(6u32.to_be_bytes());
    out.extend(1u16.to_be_bytes());
    out.extend((tracks.len() as u16).to_be_bytes());
    out.extend(division.to_be_bytes());
    for events in tracks {
        let mut events = events.clone();
        events.sort_by_key(|(tick, _)| *tick);
        let mut data = Vec::new();
        let mut previous = 0;
        for (tick, event) in events {
            data.extend(varlen(tick - previous));
            data.extend(event);
            previous = tick;
        }
        data.extend([0, 0xff, 0x2f, 0]);
        out.extend(b"MTrk");
        out.extend((data.len() as u32).to_be_bytes());
        out.extend(data);
    }
    out
}

fn varlen(mut value: u32) -> Vec<u8> {
    let mut bytes = vec![(value & 0x7f) as u8];
    value >>= 7;
    while value > 0 {
        bytes.insert(0, (value & 0x7f) as u8 | 0x80);
        value >>= 7;
    }
    bytes
}

pub(super) fn name(text: &str) -> Vec<u8> {
    let mut event = vec![0xff, 0x03, text.len() as u8];
    event.extend(text.as_bytes());
    event
}

pub(super) fn tempo(bpm: u32) -> Vec<u8> {
    let micros = 60_000_000 / bpm;
    vec![
        0xff,
        0x51,
        3,
        (micros >> 16) as u8,
        (micros >> 8) as u8,
        micros as u8,
    ]
}

pub(super) fn meter(numerator: u8, denominator: u8) -> Vec<u8> {
    vec![
        0xff,
        0x58,
        4,
        numerator,
        denominator.trailing_zeros() as u8,
        24,
        8,
    ]
}

/// A note as two events: on at `start`, off at `end`.
pub(super) fn note(start: u32, end: u32, pitch: u8) -> [(u32, Vec<u8>); 2] {
    [(start, vec![0x90, pitch, 100]), (end, vec![0x80, pitch, 0])]
}

pub(super) fn track_events(label: &str, notes: &[(u32, u32, u8)]) -> Vec<(u32, Vec<u8>)> {
    let mut events = vec![(0, name(label))];
    for &(start, end, pitch) in notes {
        events.extend(note(start, end, pitch));
    }
    events
}

fn spec(source: &str, instrument: Instrument, tuning: &[i32]) -> TrackSpec {
    TrackSpec {
        source: Source::Name(source.into()),
        name: source.into(),
        instrument,
        tuning: tuning.to_vec(),
    }
}

const E_STANDARD: [i32; 6] = [40, 45, 50, 55, 59, 64];
const DROP_G_SHARP_7: [i32; 7] = [32, 39, 44, 49, 54, 58, 63];
const BASS_5: [i32; 5] = [20, 27, 32, 37, 42];

/// (start, end, pitch) of every note per track after writing `document` as
/// Guitar Pro, reading it back and exporting MIDI, as `tabs midi` does.
#[cfg(feature = "gp")]
fn round_trip(document: &Document) -> Vec<Vec<(u64, u64, u8)>> {
    use crate::format::gp::Gp;
    use crate::format::{ReadFormat, WriteFormat};
    let gp = <Gp as WriteFormat>::write(document).expect("GP writes");
    let read = <Gp as ReadFormat>::read(&gp).expect("GP reads");
    let exported = smf::parse(&crate::format::midi::write(&read)).expect("MIDI parses");
    exported.tracks[1..]
        .iter()
        .map(|track| {
            track
                .notes
                .iter()
                .map(|note| (note.start as u64, note.end as u64, note.pitch))
                .collect()
        })
        .collect()
}

#[cfg(feature = "gp")]
#[test]
fn from_midi_then_midi_gives_the_quantized_notes() {
    // 96 ticks per quarter, notes a little off the sixteenth grid.
    let bytes = smf_bytes(
        96,
        &[
            vec![(0, tempo(140)), (0, meter(4, 4))],
            track_events(
                "Guitar",
                &[
                    (2, 90, 40),
                    (97, 190, 45),
                    (97, 188, 52),
                    (335, 433, 43),
                    (575, 600, 50),
                ],
            ),
            track_events("Bass", &[(0, 192, 20)]),
            track_events("Drums", &[(0, 12, 36), (191, 200, 38)]),
        ],
    );
    let options = Options {
        tracks: vec![
            spec("Guitar", Instrument::Guitar, &E_STANDARD),
            spec("Bass", Instrument::Bass, &BASS_5),
            spec("Drums", Instrument::Drums, &[]),
        ],
        grids: vec![16],
        keyswitches: Default::default(),
    };
    let document = import(&bytes, &options).expect("imports");
    assert_eq!(document.master_bars.len(), 2);
    assert_eq!(document.tempo_map.len(), 1);
    assert_eq!(document.tempo_map[0].bpm, 140.0);
    assert_eq!(
        round_trip(&document),
        vec![
            vec![
                (0, 480, 40),
                (480, 960, 45),
                (480, 960, 52),
                (1680, 2160, 43),
                (2880, 3000, 50)
            ],
            vec![(0, 960, 20)],
            // Too short for the grid: one step each.
            vec![(0, 120, 36), (960, 1080, 38)],
        ]
    );
    // The note across the barline is written as two tied beats.
    let ties: Vec<&Technique> = document
        .bars
        .iter()
        .flat_map(|bar| &bar.voices[0].beats)
        .flat_map(|beat| &beat.notes)
        .filter(|note| note.midi == Some(43))
        .flat_map(|note| &note.techniques)
        .collect();
    assert_eq!(ties, [&Technique::TieOrigin, &Technique::TieDestination]);
}

#[cfg(feature = "gp")]
#[test]
fn every_time_signature_change_is_a_bar() {
    let bytes = smf_bytes(
        480,
        &[
            vec![(0, meter(4, 4)), (1920, meter(7, 8)), (3600, meter(3, 4))],
            track_events(
                "Guitar",
                &[(3360, 3600, 40), (3600, 4080, 41), (4560, 5040, 42)],
            ),
        ],
    );
    let options = Options {
        tracks: vec![spec("Guitar", Instrument::Guitar, &E_STANDARD)],
        ..Options::default()
    };
    let document = import(&bytes, &options).expect("imports");
    let meters: Vec<(u32, u32)> = document.master_bars.iter().map(|bar| bar.time).collect();
    assert_eq!(meters, [(4, 4), (7, 8), (3, 4)]);
    assert_eq!(
        round_trip(&document),
        [vec![(3360, 3600, 40), (3600, 4080, 41), (4560, 5040, 42)]]
    );
}

#[test]
fn a_time_signature_inside_a_bar_is_an_error() {
    let bytes = smf_bytes(
        480,
        &[
            vec![(0, meter(4, 4)), (960, meter(3, 4))],
            track_events("Guitar", &[(0, 480, 40)]),
        ],
    );
    let options = Options {
        tracks: vec![spec("Guitar", Instrument::Guitar, &E_STANDARD)],
        ..Options::default()
    };
    let error = import(&bytes, &options).unwrap_err().to_string();
    assert!(error.contains("inside bar 1"), "{error}");
}

#[cfg(feature = "gp")]
#[test]
fn a_seven_string_drop_g_sharp_part_is_fingered_and_kept() {
    let bytes = smf_bytes(
        480,
        &[track_events(
            "Guitar",
            &[
                (0, 480, 32),
                (480, 960, 35),
                (960, 1440, 39),
                (1440, 1920, 46),
            ],
        )],
    );
    let options = Options {
        tracks: vec![spec("Guitar", Instrument::Guitar, &DROP_G_SHARP_7)],
        ..Options::default()
    };
    let document = import(&bytes, &options).expect("imports");
    assert_eq!(document.tracks[0].tuning, DROP_G_SHARP_7);
    let frets: Vec<(Option<u32>, Option<i32>)> = document.bars[0].voices[0]
        .beats
        .iter()
        .flat_map(|beat| &beat.notes)
        .map(|note| (note.string, note.fret))
        .collect();
    assert_eq!(
        frets,
        [
            (Some(0), Some(0)),
            (Some(0), Some(3)),
            (Some(1), Some(0)),
            (Some(2), Some(2))
        ]
    );
    assert_eq!(
        round_trip(&document),
        [vec![
            (0, 480, 32),
            (480, 960, 35),
            (960, 1440, 39),
            (1440, 1920, 46)
        ]]
    );
}

#[test]
fn a_note_below_the_tuning_names_its_bar() {
    let bytes = smf_bytes(
        480,
        &[track_events("Guitar", &[(0, 480, 32), (1920, 2400, 31)])],
    );
    let options = Options {
        tracks: vec![spec("Guitar", Instrument::Guitar, &DROP_G_SHARP_7)],
        ..Options::default()
    };
    let error = import(&bytes, &options).unwrap_err().to_string();
    assert!(
        error.contains("bar 2: G1 is below the lowest string (G#1)"),
        "{error}"
    );
}

#[test]
fn triplet_grid_writes_triplets_where_they_fit_best() {
    // Three eighth-note triplets on beat one, sixteenths on beat two.
    let notes = [
        (0, 160, 40),
        (160, 320, 41),
        (320, 480, 42),
        (480, 600, 43),
        (600, 720, 44),
    ];
    let bytes = smf_bytes(480, &[track_events("Guitar", &notes)]);
    let options = Options {
        tracks: vec![spec("Guitar", Instrument::Guitar, &E_STANDARD)],
        grids: vec![16, 12],
        keyswitches: Default::default(),
    };
    let document = import(&bytes, &options).expect("imports");
    let rhythms: Vec<Rhythm> = document.bars[0].voices[0]
        .beats
        .iter()
        .take(5)
        .map(|beat| beat.rhythm)
        .collect();
    let triplet = Rhythm {
        value: NoteValue::Eighth,
        dots: 0,
        tuplet: Some((3, 2)),
    };
    let sixteenth = Rhythm::new(NoteValue::Sixteenth);
    assert_eq!(rhythms, [triplet, triplet, triplet, sixteenth, sixteenth]);
}

#[test]
fn tracks_are_found_by_index_and_unknown_names_list_the_file() {
    let bytes = smf_bytes(480, &[vec![], track_events("Lead", &[(0, 480, 40)])]);
    let mut options = Options {
        tracks: vec![TrackSpec {
            source: Source::Index(1),
            ..spec("Guitar", Instrument::Guitar, &E_STANDARD)
        }],
        ..Options::default()
    };
    assert_eq!(
        import(&bytes, &options).expect("imports").tracks[0].name,
        "Guitar"
    );
    options.tracks[0].source = Source::Name("Rhythm".into());
    let error = import(&bytes, &options).unwrap_err().to_string();
    assert!(error.contains("2 \"Lead\""), "{error}");
}

#[test]
fn grids_must_divide_a_quarter_evenly() {
    let bytes = smf_bytes(480, &[track_events("Guitar", &[(0, 480, 40)])]);
    let options = Options {
        tracks: vec![spec("Guitar", Instrument::Guitar, &E_STANDARD)],
        grids: vec![6],
        keyswitches: Default::default(),
    };
    assert!(import(&bytes, &options).is_err());
}

#[test]
fn a_drum_pitch_outside_general_midi_names_its_bar() {
    let bytes = smf_bytes(
        480,
        &[track_events("Drums", &[(0, 120, 36), (1920, 2040, 27)])],
    );
    let options = Options {
        tracks: vec![spec("Drums", Instrument::Drums, &[])],
        ..Options::default()
    };
    let error = import(&bytes, &options).unwrap_err().to_string();
    assert!(error.contains("bar 2"), "{error}");
}

#[test]
fn tuning_pitches_outside_midi_and_unwritable_grids_are_refused() {
    let bytes = smf_bytes(480, &[track_events("Guitar", &[(0, 480, 40)])]);
    let options = Options {
        tracks: vec![spec("Guitar", Instrument::Guitar, &[40, 200])],
        ..Options::default()
    };
    assert!(import(&bytes, &options).is_err());
    let options = Options {
        tracks: vec![spec("Guitar", Instrument::Guitar, &E_STANDARD)],
        grids: vec![80],
        keyswitches: Default::default(),
    };
    assert!(import(&bytes, &options).is_err());
}

/// Quarter notes on the low E string (or the kick for drums), one per velocity.
fn struck(velocities: &[u8], instrument: Instrument) -> Document {
    let pitch = if instrument == Instrument::Drums {
        36
    } else {
        40
    };
    let mut events = vec![(0, name("Part"))];
    for (beat, &velocity) in velocities.iter().enumerate() {
        let start = beat as u32 * 480;
        events.push((start, vec![0x90, pitch, velocity]));
        events.push((start + 480, vec![0x80, pitch, 0]));
    }
    let options = Options {
        tracks: vec![spec("Part", instrument, &E_STANDARD)],
        ..Options::default()
    };
    import(&smf_bytes(480, &[events]), &options).unwrap()
}

fn sounding(document: &Document) -> Vec<&crate::model::Beat> {
    document
        .bars
        .iter()
        .flat_map(|bar| &bar.voices[0].beats)
        .filter(|beat| !beat.notes.is_empty())
        .collect()
}

/// The velocities the MIDI writer strikes `document` with.
fn exported(document: &Document) -> Vec<u8> {
    let bytes = crate::format::midi::write(document);
    let mut velocities = Vec::new();
    for window in bytes.windows(3) {
        if window[0] & 0xf0 == 0x90 && window[1] < 128 && (1..128).contains(&window[2]) {
            velocities.push(window[2]);
        }
    }
    velocities
}

#[test]
fn velocities_become_dynamics_and_accents() {
    let source = [100, 1, 50, 100, 109, 123, 127];
    let document = struck(&source, Instrument::Guitar);
    let back = exported(&document);
    assert_eq!(back.len(), source.len());
    for (got, wanted) in back.iter().zip(source) {
        assert!(got.abs_diff(wanted) <= 20, "{back:?} for {source:?}");
    }
    let beats = sounding(&document);
    assert_eq!(beats[1].dynamic.as_deref(), Some("PPP"));
}

#[test]
fn a_file_at_the_default_velocity_gets_no_marks() {
    let document = struck(&[100; 4], Instrument::Guitar);
    for beat in sounding(&document) {
        assert_eq!(beat.dynamic, None);
        assert!(beat.notes[0].techniques.is_empty());
    }
}

#[test]
fn a_single_loud_or_soft_hit_is_marked_on_the_note() {
    let document = struck(&[49, 49, 81, 49, 24, 49], Instrument::Drums);
    let beats = sounding(&document);
    assert!(beats
        .iter()
        .all(|beat| beat.dynamic.as_deref() == Some("P")));
    assert_eq!(beats[2].notes[0].techniques, [Technique::HeavyAccent]);
    assert_eq!(beats[4].notes[0].techniques, [Technique::Ghost]);
}

#[test]
fn a_tied_continuation_is_not_accented_again() {
    let mut events = vec![(0, name("Part"))];
    events.extend([(0, vec![0x90, 40, 96]), (480, vec![0x80, 40, 0])]);
    events.extend([(480, vec![0x90, 40, 96]), (960, vec![0x80, 40, 0])]);
    events.extend([(960, vec![0x90, 40, 127]), (2400, vec![0x80, 40, 0])]);
    let options = Options {
        tracks: vec![spec("Part", Instrument::Guitar, &E_STANDARD)],
        ..Options::default()
    };
    let document = import(&smf_bytes(480, &[events]), &options).unwrap();
    let beats = sounding(&document);
    assert!(beats[2].notes[0].techniques.contains(&Technique::Accent));
    assert!(!beats[3].notes[0].techniques.contains(&Technique::Accent));
    assert_eq!(beats[3].dynamic, beats[2].dynamic);
}

fn notes(document: &Document) -> Vec<(i32, Vec<Technique>)> {
    document
        .bars
        .iter()
        .flat_map(|bar| &bar.voices[0].beats)
        .flat_map(|beat| &beat.notes)
        .map(|note| (note.midi.expect("pitched"), note.techniques.clone()))
        .collect()
}

#[test]
fn keyswitch_notes_set_the_technique_and_are_not_written() {
    let bytes = smf_bytes(
        480,
        &[track_events(
            "Guitar",
            &[
                (0, 480, 40),
                (480, 500, 25),
                (480, 960, 40),
                (960, 1440, 41),
                (1440, 1460, 24),
                (1440, 1920, 40),
            ],
        )],
    );
    let options = Options {
        tracks: vec![spec("Guitar", Instrument::Guitar, &E_STANDARD)],
        keyswitches: [(24, None), (25, Some(Technique::PalmMute))].into(),
        ..Options::default()
    };
    let document = import(&bytes, &options).expect("imports");
    assert_eq!(
        notes(&document),
        [
            (40, vec![]),
            (40, vec![Technique::PalmMute]),
            (41, vec![Technique::PalmMute]),
            (40, vec![]),
        ]
    );
}

#[test]
fn an_unplayable_chord_is_an_error_unless_dropping_is_asked_for() {
    // Bar 2: E2 and F2 both need the low string.
    let bytes = smf_bytes(
        480,
        &[track_events(
            "Guitar",
            &[(0, 480, 45), (1920, 2400, 40), (1920, 2400, 41)],
        )],
    );
    let options = Options {
        tracks: vec![spec("Guitar", Instrument::Guitar, &E_STANDARD)],
        ..Options::default()
    };
    let error = import(&bytes, &options).expect_err("strict by default");
    assert!(error.to_string().contains("cannot be played"), "{error}");
    let (document, dropped) = import_dropping(&bytes, &options).expect("imports");
    assert_eq!(
        dropped,
        [Dropped {
            track: "Guitar".into(),
            bar: 2,
            notes: vec![41],
        }]
    );
    let written: Vec<i32> = notes(&document).iter().map(|(midi, _)| *midi).collect();
    assert_eq!(written, [45, 40]);
}
