use super::*;
use crate::format::midi_import::tests::{meter, smf_bytes, tempo, track_events};

#[test]
fn positions_scale_to_480_ticks_per_quarter() {
    let bytes = smf_bytes(
        96,
        &[
            vec![(0, tempo(100)), (384, meter(3, 4))],
            track_events("Lead", &[(96, 144, 40)]),
        ],
    );
    let smf = parse(&bytes).expect("parses");
    assert_eq!(smf.tempos, [(0.0, 600_000)]);
    assert_eq!(smf.meters, [(1920.0, 3, 4)]);
    assert_eq!(smf.tracks[1].name.as_deref(), Some("Lead"));
    assert_eq!(
        smf.tracks[1].notes,
        [RawNote {
            start: 480.0,
            end: 720.0,
            pitch: 40,
            velocity: 100
        }]
    );
}

#[test]
fn running_status_and_zero_velocity_note_on_end_notes() {
    // Note on 40, then running-status data bytes: 40 off (velocity 0), 41 on, 41 off.
    let events = vec![
        (0, vec![0x90, 40, 90]),
        (10, vec![40, 0]),
        (10, vec![41, 90]),
        (20, vec![41, 0]),
    ];
    let smf = parse(&smf_bytes(480, &[events])).expect("parses");
    let notes: Vec<(f64, f64, u8)> = smf.tracks[0]
        .notes
        .iter()
        .map(|note| (note.start, note.end, note.pitch))
        .collect();
    assert_eq!(notes, [(0.0, 10.0, 40), (10.0, 20.0, 41)]);
}

#[test]
fn a_note_never_released_ends_with_its_track() {
    let smf = parse(&smf_bytes(
        480,
        &[vec![(0, vec![0x90, 40, 90]), (960, vec![0xb0, 7, 100])]],
    ))
    .expect("parses");
    assert_eq!(smf.tracks[0].notes[0].end, 960.0);
}

#[test]
fn smpte_and_format_2_files_are_refused() {
    let mut bytes = smf_bytes(480, &[vec![]]);
    bytes[9] = 2;
    assert!(parse(&bytes).is_err());
    let mut bytes = smf_bytes(480, &[vec![]]);
    bytes[12] = 0xe7;
    assert!(parse(&bytes).is_err());
    assert!(parse(b"MThd").is_err());
}

#[test]
fn a_header_counting_too_many_tracks_reads_the_ones_present() {
    let mut bytes = smf_bytes(480, &[track_events("Lead", &[(0, 480, 40)])]);
    bytes[11] = 3;
    assert_eq!(parse(&bytes).expect("parses").tracks.len(), 1);
}

#[test]
fn running_status_ends_at_a_meta_event() {
    // Note on, a meta event, then a data byte with no status of its own.
    let events = vec![
        (0, vec![0x90, 40, 90]),
        (10, vec![0xff, 0x01, 0]),
        (10, vec![40, 0]),
    ];
    assert!(parse(&smf_bytes(480, &[events])).is_err());
}

#[test]
fn system_messages_and_bad_data_bytes_are_malformed() {
    assert!(parse(&smf_bytes(480, &[vec![(0, vec![0xf8])]])).is_err());
    assert!(parse(&smf_bytes(480, &[vec![(0, vec![0x90, 0xff, 0x40])]])).is_err());
}

#[test]
fn many_open_notes_of_one_pitch_close_oldest_first() {
    let mut events = Vec::new();
    for tick in 0..2000u32 {
        events.push((tick, vec![0x90, 40, 90]));
    }
    for tick in 2000..4000u32 {
        events.push((tick, vec![0x80, 40, 0]));
    }
    let smf = parse(&smf_bytes(480, &[events])).expect("parses");
    assert_eq!(smf.tracks[0].notes.len(), 2000);
    assert_eq!(
        (smf.tracks[0].notes[0].start, smf.tracks[0].notes[0].end),
        (0.0, 2000.0)
    );
}

#[test]
fn an_unknown_chunk_after_the_last_track_ends_the_file() {
    let mut bytes = smf_bytes(480, &[track_events("Lead", &[(0, 480, 40)])]);
    bytes[11] = 2;
    bytes.extend(b"XYZW\0\0\0\x02ab");
    assert_eq!(parse(&bytes).expect("parses").tracks.len(), 1);
}

#[test]
fn padding_after_the_last_track_is_ignored() {
    let mut bytes = smf_bytes(480, &[track_events("Lead", &[(0, 480, 40)])]);
    bytes[11] = 2;
    bytes.extend([0, 0, 0]);
    assert_eq!(parse(&bytes).expect("parses").tracks.len(), 1);
}
