use super::*;
use crate::inspect::{self, BarFeel};
use crate::model::{NoteValue, Rhythm, Technique};

#[test]
fn reader_preserves_the_onsets_written_in_midi_ticks() {
    let mut source = crate::fixtures::drum_patterns();
    source.master_bars.truncate(1);
    source.bars.retain(|bar| bar.id == 0);
    let beats = &mut source.bars[0].voices[0].beats;
    for (index, beat) in beats.iter_mut().enumerate() {
        beat.rhythm = if index % 2 == 0 {
            Rhythm {
                value: NoteValue::Eighth,
                dots: 1,
                tuplet: None,
            }
        } else {
            Rhythm::new(NoteValue::Sixteenth)
        };
    }
    let bytes = write(&source);

    let imported = read(&bytes).expect("MIDI reads");
    let positions = inspect::beat_positions(&imported, 0, 0, 0);
    let sounding = positions
        .iter()
        .filter(|position| {
            !imported.bars[0].voices[0].beats[position.beat_index]
                .notes
                .is_empty()
        })
        .map(|position| position.onset)
        .collect::<Vec<_>>();
    let expected = [
        (0, 1),
        (3, 16),
        (1, 4),
        (7, 16),
        (1, 2),
        (11, 16),
        (3, 4),
        (15, 16),
    ]
    .map(|(numerator, denominator)| inspect::Fraction::new(numerator, denominator));

    assert_eq!(imported.note_count(), source.note_count());
    assert_eq!(sounding, expected);
}

#[test]
fn reader_preserves_triplet_subdivision_timing_for_feel_detection() {
    let mut source = crate::fixtures::drum_patterns();
    source.master_bars.truncate(1);
    source.bars.retain(|bar| bar.id == 0);
    for beat in &mut source.bars[0].voices[0].beats {
        beat.rhythm = Rhythm {
            value: NoteValue::Eighth,
            dots: 0,
            tuplet: Some((3, 2)),
        };
    }

    let imported = read(&write(&source)).expect("triplet MIDI reads");
    assert_eq!(
        inspect::detect_bar_feel(&imported, 0, 0, 0),
        BarFeel::Triplet
    );
}

/// A header (division 1) and one track holding a single note-on after `delta` ticks.
fn single_note_after(delta: &[u8]) -> Vec<u8> {
    let mut track = delta.to_vec();
    track.extend([0x90, 60, 100]);
    let mut bytes = b"MThd\0\0\0\x06\0\x01\0\x01\0\x01MTrk".to_vec();
    bytes.extend((track.len() as u32).to_be_bytes());
    bytes.extend(track);
    bytes
}

#[test]
fn reader_rejects_a_note_so_late_that_it_implies_an_absurd_bar_count() {
    // 0xFF 0xFF 0x7F = 2_097_151 ticks = more than 500_000 bars, over the limit at division 1.
    let err = read(&single_note_after(&[0xff, 0xff, 0x7f])).expect_err("too many bars");

    assert!(
        matches!(
            err,
            Error::LimitExceeded {
                resource: "MIDI bars",
                ..
            }
        ),
        "{err:?}"
    );
}

#[test]
fn reader_still_reads_a_note_within_the_bar_limit() {
    // 0x8F 0x7F = 2_047 ticks = 512 bars at division 1.
    let doc = read(&single_note_after(&[0x8f, 0x7f])).expect("reads");

    assert_eq!(doc.bars.len(), 512);
    assert_eq!(doc.note_count(), 1);
}

#[test]
fn reader_reports_skipped_lyric_and_tempo_events() {
    let mut track = vec![
        0, 0xff, 0x51, 3, 0x07, 0xa1, 0x20, // SetTempo
        0, 0xff, 0x05, 4, b't', b'e', b'x', b't', // Lyric
        0, 0x90, 60, 100, 0x81, 0x70, 0x80, 60, 0, 0, 0xff, 0x2f, 0,
    ];
    let mut bytes = b"MThd\0\0\0\x06\0\x01\0\x01\x01\xe0MTrk".to_vec();
    bytes.extend((track.len() as u32).to_be_bytes());
    bytes.append(&mut track);

    let (document, dropped) = read_with_report(&bytes).expect("MIDI reads");

    assert_eq!(document.note_count(), 1);
    assert_eq!(
        dropped,
        [
            crate::format::Dropped {
                what: "lyrics",
                count: 1,
            },
            crate::format::Dropped {
                what: "tempo events",
                count: 1,
            },
        ]
    );
}

#[test]
fn writer_emits_tempo_map_time_signatures_and_track_metadata() {
    let mut source = crate::fixtures::drum_patterns();
    source.tempo_map = vec![
        crate::model::TempoChange {
            at_bar: 0,
            bpm: 120.0,
            linear: false,
        },
        crate::model::TempoChange {
            at_bar: 1,
            bpm: 190.0,
            linear: false,
        },
    ];
    source.tracks[0].name = "Lead".into();
    source.tracks[0].midi_program = Some(30);
    source.tracks[0].midi_channel = Some(2);
    let bytes = write(&source);
    // 190 BPM = 315789 us = 0x04D18D
    assert!(bytes
        .windows(6)
        .any(|w| w == [0xff, 0x51, 3, 0x04, 0xd1, 0x8d]));
    assert!(bytes.windows(4).any(|w| w == [0xff, 0x03, 4, b'L']));
    assert!(bytes.windows(2).any(|w| w == [0xc2, 30]));
}

#[test]
fn grace_note_uses_the_last_32nd_before_the_next_beat_without_advancing_it() {
    let mut source = crate::fixtures::power_chords();
    let beats = &mut source.bars[0].voices[0].beats;
    beats[1].notes[0]
        .techniques
        .push(Technique::Grace { on_beat: false });
    let grace_pitch = beats[1].notes[0].midi.unwrap() as u8;
    let events = written_note_events(&write(&source));
    assert!(events.contains(&(420, true, grace_pitch)));
    assert!(events.contains(&(480, false, grace_pitch)));
}

#[test]
fn grace_note_duration_is_one_32nd_and_on_beat_grace_uses_following_time() {
    let mut source = crate::fixtures::power_chords();
    let beats = &mut source.bars[0].voices[0].beats;
    let grace_pitch = beats[1].notes[0].midi.unwrap() as u8;
    beats[1].notes[0]
        .techniques
        .push(Technique::Grace { on_beat: true });
    let bytes = write(&source);
    let events = written_note_events(&bytes);
    assert!(events.contains(&(480, true, grace_pitch)));
    assert!(events.contains(&(540, false, grace_pitch)));
}

#[test]
fn consecutive_before_beat_graces_shorten_previous_note_in_sequence() {
    let mut source = crate::fixtures::power_chords();
    let beats = &mut source.bars[0].voices[0].beats;
    for beat in beats.iter_mut() {
        beat.rhythm = Rhythm::new(NoteValue::Quarter);
    }
    let previous_pitch = beats[0].notes[0].midi.unwrap() as u8;
    let first_pitch = beats[1].notes[0].midi.unwrap() as u8;
    let second_pitch = beats[2].notes[0].midi.unwrap() as u8;
    beats[1].notes[0]
        .techniques
        .push(Technique::Grace { on_beat: false });
    beats[2].notes[0]
        .techniques
        .push(Technique::Grace { on_beat: false });

    let events = written_note_events(&write(&source));
    assert!(events.contains(&(360, false, previous_pitch)), "{events:?}");
    assert!(events.contains(&(360, true, first_pitch)));
    assert!(events.contains(&(420, true, second_pitch)));
    assert!(events.contains(&(420, false, first_pitch)));
    assert!(events.contains(&(480, false, second_pitch)));
}

#[test]
fn before_beat_grace_at_bar_start_shortens_previous_bars_note() {
    let mut source = crate::fixtures::power_chords();
    let first_master = source.master_bars[0].clone();
    let first_bar_id = first_master.bar_ids[0] as u32;
    let first_bar = source
        .bars
        .iter_mut()
        .find(|bar| bar.id == first_bar_id)
        .unwrap();
    for beat in &mut first_bar.voices[0].beats {
        beat.rhythm = Rhythm::new(NoteValue::Quarter);
    }
    let previous_pitch = first_bar.voices[0].beats[3].notes[0].midi.unwrap() as u8;
    let mut second_bar = first_bar.clone();
    second_bar.id = 1000;
    second_bar.voices[0].id = 1000;
    let grace_pitch = second_bar.voices[0].beats[0].notes[0].midi.unwrap() as u8;
    second_bar.voices[0].beats[0].notes[0]
        .techniques
        .push(Technique::Grace { on_beat: false });
    source.bars.push(second_bar);
    source.master_bars.truncate(1);
    source.master_bars.push(crate::model::MasterBar {
        index: 1,
        bar_ids: vec![1000],
        ..first_master
    });

    let events = written_note_events(&write(&source));
    assert!(events.contains(&(1920 - 60, false, previous_pitch)));
    assert!(events.contains(&(1920 - 60, true, grace_pitch)));
    assert!(events.contains(&(1920, false, grace_pitch)));
}

#[test]
fn on_beat_grace_at_bar_end_shifts_next_bars_first_note() {
    let mut source = crate::fixtures::power_chords();
    let first_master = source.master_bars[0].clone();
    let first_bar_id = first_master.bar_ids[0] as u32;
    let first_bar = source
        .bars
        .iter_mut()
        .find(|bar| bar.id == first_bar_id)
        .unwrap();
    for beat in &mut first_bar.voices[0].beats {
        beat.rhythm = Rhythm::new(NoteValue::Quarter);
    }
    first_bar.voices[0].beats[3].notes[0]
        .techniques
        .push(Technique::Grace { on_beat: true });
    let mut second_bar = first_bar.clone();
    second_bar.id = 1000;
    second_bar.voices[0].id = 1000;
    second_bar.voices[0].beats[0].notes[0].midi = Some(62);
    source.bars.push(second_bar);
    source.master_bars.truncate(1);
    source.master_bars.push(crate::model::MasterBar {
        index: 1,
        bar_ids: vec![1000],
        ..first_master
    });

    assert!(written_note_events(&write(&source)).contains(&(1980, true, 62)));
}

#[test]
fn a_tie_into_the_note_after_an_on_beat_grace_continues_the_open_note() {
    let mut source = crate::fixtures::power_chords();
    source.master_bars.truncate(1);
    let beats = &mut source.bars[0].voices[0].beats;
    for beat in beats.iter_mut() {
        beat.rhythm = Rhythm::new(NoteValue::Quarter);
        beat.notes.truncate(1);
    }
    beats[0].notes[0].midi = Some(40);
    beats[1].notes[0].midi = Some(52);
    beats[1].notes[0]
        .techniques
        .push(Technique::Grace { on_beat: true });
    beats[2].notes[0].midi = Some(40);
    beats[2].notes[0].techniques.push(Technique::TieDestination);

    let events = written_note_events(&write(&source));
    let strikes = events
        .iter()
        .filter(|(tick, is_on, pitch)| *is_on && *pitch == 40 && *tick < 960)
        .count();
    assert_eq!(strikes, 1, "{events:?}");
    assert!(events.contains(&(960, false, 40)), "{events:?}");
}

#[test]
fn on_beat_grace_does_not_borrow_from_pitchless_following_beats() {
    let mut source = crate::fixtures::power_chords();
    source.master_bars.truncate(1);
    let beats = &mut source.bars[0].voices[0].beats;
    beats[1].notes[0]
        .techniques
        .push(Technique::Grace { on_beat: true });
    let grace_pitch = beats[1].notes[0].midi.unwrap() as u8;
    for beat in &mut beats[2..] {
        for note in &mut beat.notes {
            note.midi = None;
        }
    }

    assert!(!written_note_events(&write(&source))
        .iter()
        .any(|(tick, is_on, pitch)| *tick >= 480 && *is_on && *pitch == grace_pitch));
}

#[test]
fn on_beat_grace_shifts_the_next_sounding_note_past_a_rest() {
    let mut source = crate::fixtures::power_chords();
    source.master_bars.truncate(1);
    let beats = &mut source.bars[0].voices[0].beats;
    beats[1].notes[0]
        .techniques
        .push(Technique::Grace { on_beat: true });
    beats[2].notes.clear();
    beats[3].notes[0].midi = Some(62);

    let events = written_note_events(&write(&source));
    assert!(events.contains(&(1020, true, 62)));
}

#[test]
fn pitchless_on_beat_grace_does_not_shift_the_next_note() {
    let mut source = crate::fixtures::power_chords();
    source.master_bars.truncate(1);
    let beats = &mut source.bars[0].voices[0].beats;
    beats[1].notes[0]
        .techniques
        .push(Technique::Grace { on_beat: true });
    for note in &mut beats[1].notes {
        note.midi = None;
    }
    beats[2].notes[0].midi = Some(62);

    assert!(written_note_events(&write(&source)).contains(&(480, true, 62)));
}

#[test]
fn pitchless_before_beat_grace_does_not_shorten_the_previous_note() {
    let mut source = crate::fixtures::power_chords();
    source.master_bars.truncate(1);
    let beats = &mut source.bars[0].voices[0].beats;
    beats[1].notes[0]
        .techniques
        .push(Technique::Grace { on_beat: false });
    for note in &mut beats[1].notes {
        note.midi = None;
    }
    let previous_pitch = beats[0].notes[0].midi.unwrap() as u8;

    assert!(written_note_events(&write(&source)).contains(&(480, false, previous_pitch)));
}

#[test]
fn tiny_previous_note_keeps_note_off_after_note_on_when_stolen_from() {
    let mut source = crate::fixtures::power_chords();
    let beats = &mut source.bars[0].voices[0].beats;
    beats[1].rhythm = Rhythm::new(NoteValue::SixtyFourth);
    beats[0].notes.clear();
    beats[2].notes[0]
        .techniques
        .push(Technique::Grace { on_beat: false });
    let previous_pitch = beats[1].notes[0].midi.unwrap() as u8;

    let events = written_note_events(&write(&source));
    let on = events
        .iter()
        .find(|(tick, is_on, pitch)| *is_on && *pitch == previous_pitch && *tick == 480)
        .unwrap()
        .0;
    let off = events
        .iter()
        .filter(|(_, is_on, pitch)| !*is_on && *pitch == previous_pitch)
        .map(|(tick, _, _)| *tick)
        .min()
        .unwrap();
    let grace_on = events
        .iter()
        .find(|(tick, is_on, pitch)| *is_on && *pitch == previous_pitch && *tick > on)
        .unwrap()
        .0;
    assert!(off >= on);
    assert!(
        grace_on >= on,
        "grace overlaps before the short note starts"
    );
}

#[test]
fn grace_without_a_neighbor_stays_inside_score_bounds() {
    let mut source = crate::fixtures::power_chords();
    source.master_bars.truncate(1);
    let bar_id = source.master_bars[0].bar_ids[0] as u32;
    let bar = source.bars.iter_mut().find(|bar| bar.id == bar_id).unwrap();
    for beat in &mut bar.voices[0].beats {
        beat.rhythm = Rhythm::new(NoteValue::Quarter);
    }
    bar.voices[0].beats[0].notes[0]
        .techniques
        .push(Technique::Grace { on_beat: false });
    bar.voices[0].beats[3].notes[0]
        .techniques
        .push(Technique::Grace { on_beat: true });

    assert!(written_note_events(&write(&source))
        .iter()
        .all(|(tick, _, _)| *tick <= 1920));
}

fn written_note_events(bytes: &[u8]) -> Vec<(u32, bool, u8)> {
    let mut chunk = 14;
    let conductor_length =
        u32::from_be_bytes(bytes[chunk + 4..chunk + 8].try_into().unwrap()) as usize;
    chunk += 8 + conductor_length;
    let length = u32::from_be_bytes(bytes[chunk + 4..chunk + 8].try_into().unwrap()) as usize;
    let track = &bytes[chunk + 8..chunk + 8 + length];
    let mut events = Vec::new();
    let mut cursor = 0;
    let mut tick = 0;
    while cursor < track.len() {
        let (delta, consumed) = read_varint(&track[cursor..]);
        cursor += consumed;
        tick += delta;
        let status = track[cursor];
        cursor += 1;
        if status == 0xff {
            cursor += 1;
            let (length, consumed) = read_varint(&track[cursor..]);
            cursor += consumed + length as usize;
        } else {
            let pitch = track[cursor];
            let velocity = track[cursor + 1];
            if matches!(status & 0xf0, 0x80 | 0x90) {
                events.push((tick, status & 0xf0 == 0x90 && velocity != 0, pitch));
            }
            cursor += if matches!(status & 0xf0, 0xc0 | 0xd0) {
                1
            } else {
                2
            };
        }
    }
    events
}

fn read_varint(bytes: &[u8]) -> (u32, usize) {
    let mut value = 0;
    for (index, byte) in bytes.iter().copied().enumerate() {
        value = (value << 7) | u32::from(byte & 0x7f);
        if byte & 0x80 == 0 {
            return (value, index + 1);
        }
    }
    panic!("unterminated MIDI variable-length quantity");
}

#[test]
fn writer_maps_techniques_to_velocity_and_merges_ties() {
    assert_eq!(velocity::dynamic_velocity("mf"), Some(80));
    assert_eq!(super::note_velocity(100, &[Technique::Accent]), 120);
    assert_eq!(super::note_velocity(100, &[Technique::Ghost]), 50);
    assert_eq!(super::note_velocity(90, &[Technique::HeavyAccent]), 122);
    assert_eq!(
        super::note_velocity(100, &[Technique::PalmMute, Technique::Accent]),
        112
    );

    let mut source = crate::fixtures::power_chords();
    let plain = write(&source)
        .windows(1)
        .filter(|w| w[0] & 0xf0 == 0x90)
        .count();
    for bar in &mut source.bars {
        for beat in bar.voices.iter_mut().flat_map(|v| v.beats.iter_mut()) {
            for note in &mut beat.notes {
                note.techniques.push(Technique::TieDestination);
            }
        }
    }
    let tied = write(&source)
        .windows(1)
        .filter(|w| w[0] & 0xf0 == 0x90)
        .count();
    assert!(
        tied < plain,
        "ties must not re-strike notes ({tied} vs {plain})"
    );
}

#[test]
fn writer_sounds_every_voice_of_a_bar() {
    let mut source = crate::fixtures::power_chords();
    let single = write(&source).iter().filter(|b| **b == 0x90).count();
    let extra = source.bars[0].voices[0].clone();
    source.bars[0].voices.push(extra);
    let both = write(&source).iter().filter(|b| **b == 0x90).count();
    assert!(both > single);
}

#[test]
fn try_write_rejects_a_meter_with_a_zero_denominator() {
    let mut source = crate::fixtures::power_chords();
    assert!(try_write(&source).is_ok());
    source.master_bars[0].time.1 = 0;
    assert!(try_write(&source).is_err());
}

#[test]
fn lyric_meta_events_have_the_track_and_beat_timestamp() {
    let doc = crate::fixtures::power_chords()
        .with_lyric_lines(
            0,
            vec![crate::model::LyricLine {
                start_bar: 1,
                text: "riv-er".into(),
            }],
        )
        .unwrap();
    let bytes = write(&doc);
    let mut chunk = 14;
    let conductor_len = u32::from_be_bytes(bytes[chunk + 4..chunk + 8].try_into().unwrap());
    chunk += 8 + conductor_len as usize;
    let length = u32::from_be_bytes(bytes[chunk + 4..chunk + 8].try_into().unwrap());
    let events = &bytes[chunk + 8..chunk + 8 + length as usize];
    let mut cursor = 0;
    let mut tick = 0;
    let mut lyrics = Vec::new();
    while cursor < events.len() {
        tick += read_var(events, &mut cursor).unwrap();
        let status = events[cursor];
        cursor += 1;
        match status {
            0xff => {
                let kind = events[cursor];
                cursor += 1;
                let size = read_var(events, &mut cursor).unwrap() as usize;
                if kind == 5 {
                    lyrics.push((tick, &events[cursor..cursor + size]));
                }
                cursor += size;
            }
            0xc0..=0xcf => cursor += 1,
            _ => cursor += 2,
        }
    }
    let bar = doc.master_bars[0].bar_ids[0] as u32;
    let opening = doc.bars.iter().find(|b| b.id == bar).unwrap();
    let start: u32 = opening.voices[0]
        .beats
        .iter()
        .map(|beat| ticks(beat.rhythm))
        .sum();
    let bar = doc.master_bars[1].bar_ids[0] as u32;
    let first = &doc.bars.iter().find(|b| b.id == bar).unwrap().voices[0].beats[0];
    assert_eq!(
        lyrics,
        [
            (start, &b"riv"[..]),
            (start + ticks(first.rhythm), &b"er"[..])
        ]
    );
}

/// The drum fixture as a file kit would leave it if only the bass drum were in
/// the kit table: kicks name slot 70, every other hit names an index the kit
/// does not map, and no note carries a pitch.
fn kit_with_unmapped_indexes() -> Document {
    let mut doc = crate::fixtures::drum_patterns();
    doc.tracks[0].percussion_articulations = crate::percussion::articulation(70, 36)
        .into_iter()
        .collect();
    for note in doc
        .bars
        .iter_mut()
        .flat_map(|bar| &mut bar.voices)
        .flat_map(|voice| &mut voice.beats)
        .flat_map(|beat| &mut beat.notes)
    {
        if note.midi == Some(36) {
            note.articulation = Some(70);
        }
        note.midi = None;
    }
    doc
}

fn kick_count() -> usize {
    crate::fixtures::drum_patterns()
        .bars
        .iter()
        .flat_map(|bar| &bar.voices)
        .flat_map(|voice| &voice.beats)
        .flat_map(|beat| &beat.notes)
        .filter(|note| note.midi == Some(36))
        .count()
}

#[test]
fn an_index_the_track_kit_does_not_map_plays_no_drum() {
    let doc = kit_with_unmapped_indexes();
    let restored = read(&write(&doc)).expect("reads back");
    let keys: Vec<i32> = restored
        .bars
        .iter()
        .flat_map(|bar| &bar.voices)
        .flat_map(|voice| &voice.beats)
        .flat_map(|beat| &beat.notes)
        .filter_map(|note| note.midi)
        .collect();
    assert_eq!(keys.len(), kick_count(), "{keys:?}");
    assert!(keys.iter().all(|key| *key == 36), "{keys:?}");
}

/// Keys the exported file plays, per General MIDI key of the source note, in order.
fn exported_keys(bytes: &[u8]) -> Vec<i32> {
    let restored = read(bytes).expect("reads back");
    restored
        .bars
        .iter()
        .flat_map(|bar| &bar.voices)
        .flat_map(|voice| &voice.beats)
        .flat_map(|beat| &beat.notes)
        .filter_map(|note| note.midi)
        .collect()
}

#[test]
fn a_percussion_map_remaps_the_hi_hat_and_leaves_unmapped_drums_on_general_midi() {
    let doc = crate::fixtures::drum_patterns();
    let map = crate::percussion::PercussionMap {
        articulations: [(42, 8)].into(),
        roles: Default::default(),
    };
    let general = exported_keys(&write(&doc));
    let mapped = exported_keys(&try_write_with(&doc, Some(&map)).expect("writes"));

    assert!(
        general.contains(&42) && !general.contains(&8),
        "{general:?}"
    );
    assert!(!mapped.contains(&42) && mapped.contains(&8), "{mapped:?}");
    let expected: Vec<i32> = general
        .iter()
        .map(|key| if *key == 42 { 8 } else { *key })
        .collect();
    let (mut expected, mut mapped) = (expected, mapped);
    expected.sort_unstable();
    mapped.sort_unstable();
    assert_eq!(mapped, expected);
}

#[test]
fn a_percussion_map_leaves_pitched_tracks_alone() {
    let doc = crate::fixtures::power_chords();
    let map = crate::percussion::PercussionMap {
        articulations: (0..128).map(|key| (key, 0)).collect(),
        roles: Default::default(),
    };
    assert_eq!(write_with(&doc, Some(&map)), write(&doc));
}

#[test]
fn the_adapter_writes_with_a_map_and_without_one_as_write_format_does() {
    let doc = crate::fixtures::drum_patterns();
    let map = crate::percussion::PercussionMap {
        articulations: [(42, 8)].into(),
        roles: Default::default(),
    };
    assert_eq!(
        Midi::write_with(&doc, None).expect("writes"),
        <Midi as WriteFormat>::write(&doc).expect("writes")
    );
    assert_eq!(
        Midi::write_with(&doc, Some(&map)).expect("writes"),
        write_with(&doc, Some(&map))
    );
}

#[test]
fn try_write_with_rejects_a_map_entry_above_127() {
    let doc = crate::fixtures::drum_patterns();
    let map = crate::percussion::PercussionMap {
        articulations: [(42, 128)].into(),
        roles: Default::default(),
    };
    assert!(matches!(
        try_write_with(&doc, Some(&map)),
        Err(Error::Malformed(_))
    ));
}

/// (absolute tick, microseconds per quarter) of every tempo event on the conductor track.
fn conductor_tempos(bytes: &[u8]) -> Vec<(u32, u32)> {
    let start = bytes
        .windows(4)
        .position(|w| w == b"MTrk")
        .expect("a track chunk")
        + 8;
    let (mut at, mut tick, mut tempos) = (start, 0u32, Vec::new());
    loop {
        tick += read_var(bytes, &mut at).expect("a delta");
        assert_eq!(
            bytes[at], 0xff,
            "the conductor track holds only meta events"
        );
        let (kind, len) = (bytes[at + 1], usize::from(bytes[at + 2]));
        let data = &bytes[at + 3..at + 3 + len];
        if kind == 0x2f {
            return tempos;
        }
        if kind == 0x51 {
            tempos.push((tick, u32::from_be_bytes([0, data[0], data[1], data[2]])));
        }
        at += 3 + len;
    }
}

fn micros(bpm: f64) -> u32 {
    (60_000_000.0 / bpm).round() as u32
}

#[test]
fn a_linear_change_over_two_bars_is_written_as_a_ramp_of_sixteenth_note_steps() {
    // 105 BPM at bar 0, ramping to 72 BPM reached at bar 2, then a step to 160 at bar 4.
    let bytes = write(&crate::fixtures::tempo_changes());
    let tempos = conductor_tempos(&bytes);

    let ramp: Vec<(u32, u32)> = (0..32)
        .map(|step| {
            let bpm = 105.0 + (72.0 - 105.0) * f64::from(step) / 32.0;
            (step * 120, micros(bpm))
        })
        .collect();
    let mut expected = ramp;
    expected.push((2 * 1920, micros(72.0)));
    expected.push((4 * 1920, micros(160.0)));
    assert_eq!(tempos, expected);
    // Halfway through the ramp, at the start of bar 1, the tempo is halfway between.
    assert!(tempos.contains(&(1920, micros(88.5))));
}

#[test]
fn a_step_change_still_writes_one_tempo_event_at_its_bar() {
    let mut source = crate::fixtures::tempo_changes();
    for change in &mut source.tempo_map {
        change.linear = false;
    }
    let tempos = conductor_tempos(&write(&source));

    assert_eq!(
        tempos,
        vec![
            (0, micros(105.0)),
            (2 * 1920, micros(72.0)),
            (4 * 1920, micros(160.0))
        ]
    );
}
