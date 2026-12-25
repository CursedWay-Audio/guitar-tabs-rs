use super::fixture::{quarter, write, Beat, Format, Note, Song, Track};
use super::*;

const ALL: [Format; 4] = [Format::Gp3, Format::Gp4, Format::Gp5v00, Format::Gp5v10];
const NOT_GP3: [Format; 3] = [Format::Gp4, Format::Gp5v00, Format::Gp5v10];

fn read(song: &Song, format: Format) -> Document {
    read_with_report(&write(song, format))
        .expect("fixture reads")
        .0
}

fn note(string: u8, fret: i8) -> Note {
    Note {
        string,
        fret,
        ..Note::default()
    }
}

fn beat(value: i8, notes: Vec<Note>) -> Beat {
    Beat {
        value,
        notes,
        ..Beat::default()
    }
}

/// Every note of the first track, in playing order.
fn notes(doc: &Document) -> Vec<&crate::model::Note> {
    doc.bars
        .iter()
        .step_by(doc.tracks.len())
        .flat_map(|b| &b.voices[0].beats)
        .flat_map(|b| &b.notes)
        .collect()
}

#[test]
fn structure_tuning_tempo_and_pitches_survive_in_every_layout() {
    let mut song = Song::guitar(vec![
        vec![
            beat(0, vec![note(6, 3), note(5, 5)]),
            beat(1, vec![note(1, 0)]),
        ],
        vec![Beat {
            rest: true,
            value: -2,
            ..Beat::default()
        }],
    ]);
    song.tempo = 97;
    song.bars[0].time = Some((3, 4));
    for format in ALL {
        let doc = read(&song, format);
        assert_eq!(doc.title, "Etude", "{format:?}");
        assert_eq!(doc.artist, "Nobody");
        assert_eq!(
            doc.tracks[0].tuning,
            [40, 45, 50, 55, 59, 64],
            "lowest string first"
        );
        assert_eq!(doc.tracks[0].midi_program, Some(29));
        assert_eq!(doc.tempo_map.len(), 1);
        assert_eq!(doc.tempo_map[0].bpm, 97.0);
        assert_eq!(doc.master_bars[0].time, (3, 4));
        assert_eq!(
            doc.master_bars[1].time,
            (3, 4),
            "time carries to the next bar"
        );
        let n = notes(&doc);
        // a beat lists its notes from the highest string; string 6 is the
        // lowest: model string 0, E2 + 3 frets = G2
        assert_eq!(
            (n[0].string, n[0].fret, n[0].midi),
            (Some(1), Some(5), Some(50))
        );
        assert_eq!(
            (n[1].string, n[1].fret, n[1].midi),
            (Some(0), Some(3), Some(43))
        );
        assert_eq!((n[2].string, n[2].midi), (Some(5), Some(64)));
        let beats = &doc.bars[1].voices[0].beats;
        assert_eq!(beats[0].rhythm.value, NoteValue::Whole);
        assert!(beats[0].notes.is_empty(), "a rest has no notes");
        assert_eq!(doc.bars[0].id, 0);
        assert_eq!(doc.master_bars[1].bar_ids, [1]);
    }
}

#[test]
fn rhythm_keeps_value_dots_and_tuplets() {
    let song = Song::guitar(vec![vec![
        Beat {
            dotted: true,
            ..beat(1, vec![note(1, 0)])
        },
        Beat {
            tuplet: Some(3),
            ..beat(2, vec![note(1, 0)])
        },
        Beat {
            tuplet: Some(5),
            ..beat(3, vec![note(1, 0)])
        },
        beat(4, vec![note(1, 0)]),
    ]]);
    for format in ALL {
        let r: Vec<Rhythm> = read(&song, format).bars[0].voices[0]
            .beats
            .iter()
            .map(|b| b.rhythm)
            .collect();
        assert_eq!(
            (r[0].value, r[0].dots),
            (NoteValue::Eighth, 1),
            "{format:?}"
        );
        assert_eq!(
            (r[1].value, r[1].tuplet),
            (NoteValue::Sixteenth, Some((3, 2)))
        );
        assert_eq!(
            (r[2].value, r[2].tuplet),
            (NoteValue::ThirtySecond, Some((5, 4)))
        );
        assert_eq!((r[3].value, r[3].tuplet), (NoteValue::SixtyFourth, None));
        assert_eq!(
            r[0].as_fraction(),
            (3, 16),
            "a dotted eighth is 3/16 of a whole note"
        );
    }
}

#[test]
fn ties_copy_the_fret_and_mark_both_ends() {
    let tied = Note {
        tie: true,
        ..note(2, 0)
    };
    let song = Song::guitar(vec![
        vec![beat(0, vec![note(2, 7)])],
        vec![beat(0, vec![tied])],
    ]);
    for format in ALL {
        let n = read(&song, format);
        let n = notes(&n);
        assert_eq!(
            n[1].fret,
            Some(7),
            "{format:?}: a tie repeats the origin's fret"
        );
        assert!(n[0].techniques.contains(&Technique::TieOrigin));
        assert!(n[1].techniques.contains(&Technique::TieDestination));
        assert!(!n[0].techniques.contains(&Technique::TieDestination));
    }
}

#[test]
fn a_hammer_on_marks_its_origin_and_the_next_note_on_the_string() {
    let hammer = Note {
        hammer: true,
        ..note(3, 5)
    };
    let song = Song::guitar(vec![vec![
        beat(1, vec![hammer]),
        beat(1, vec![note(3, 7)]),
        beat(1, vec![note(3, 9)]),
    ]]);
    for format in ALL {
        let doc = read(&song, format);
        let n = notes(&doc);
        assert!(
            n[0].techniques.contains(&Technique::HammerOrigin),
            "{format:?}"
        );
        assert!(n[1].techniques.contains(&Technique::HammerDestination));
        assert!(n[2].techniques.is_empty(), "only the next note is linked");
    }
}

#[test]
fn note_effects_map_to_techniques() {
    let rich = Note {
        palm_mute: true,
        let_ring: true,
        slide: 2,
        bend: vec![(0, 0), (6, 100), (12, 100)],
        harmonic: 4,
        dead: true,
        ghost: true,
        accent: true,
        ..note(4, 12)
    };
    let song = Song::guitar(vec![vec![Beat {
        vibrato: true,
        ..beat(0, vec![rich])
    }]]);
    for format in NOT_GP3 {
        let doc = read(&song, format);
        let t = &notes(&doc)[0].techniques;
        for expected in [
            Technique::PalmMute,
            Technique::LetRing,
            Technique::Dead,
            Technique::Ghost,
            Technique::Accent,
            Technique::Vibrato,
            Technique::Slide { flags: 2 },
            Technique::Bend {
                origin: 0,
                middle: 100,
                dest: 100,
            },
            Technique::Harmonic {
                kind: HarmonicKind::Pinch,
                fret: None,
            },
        ] {
            assert!(t.contains(&expected), "{format:?} lost {expected:?}: {t:?}");
        }
    }
}

#[test]
fn gp3_keeps_the_effects_its_layout_has() {
    let plain = Note {
        let_ring: true,
        slide: 1,
        bend: vec![(0, 0), (12, 50)],
        ..note(1, 2)
    };
    let song = Song::guitar(vec![vec![Beat {
        vibrato: true,
        ..beat(0, vec![plain])
    }]]);
    let doc = read(&song, Format::Gp3);
    let t = &notes(&doc)[0].techniques;
    assert!(t.contains(&Technique::LetRing));
    assert!(t.contains(&Technique::Slide { flags: 1 }));
    assert!(t.contains(&Technique::Vibrato));
    assert!(t.contains(&Technique::Bend {
        origin: 0,
        middle: 50,
        dest: 50
    }));
}

#[test]
fn repeats_endings_markers_and_tempo_changes() {
    let mut song = Song::guitar(vec![
        vec![quarter(1, 0)],
        vec![Beat {
            tempo: Some(150),
            ..quarter(1, 0)
        }],
        vec![quarter(1, 0)],
        vec![quarter(1, 0)],
    ]);
    song.bars[0].repeat_start = true;
    song.bars[0].marker = Some("Verse".into());
    song.bars[2].repeat_end = Some(3);
    song.bars[3].alternate = Some(1);
    for format in ALL {
        let doc = read(&song, format);
        let m = &doc.master_bars;
        assert!(m[0].repeat_start, "{format:?}");
        assert_eq!(m[0].section.as_deref(), Some("Verse"));
        assert_eq!(m[2].repeat_end, Some(3));
        assert_eq!(m[3].alternate_ending, 1, "the first ending is bit zero");
        assert_eq!(
            doc.tempo_map
                .iter()
                .map(|t| (t.at_bar, t.bpm))
                .collect::<Vec<_>>(),
            [(0, 120.0), (1, 150.0)]
        );
    }
}

#[test]
fn drum_tracks_carry_the_drum_number() {
    let mut song = Song::guitar(vec![vec![beat(0, vec![note(1, 36), note(2, 42)])]]);
    song.tracks[0] = Track {
        name: "Drums".into(),
        tuning: vec![50, 47, 45, 43, 41, 36],
        percussion: true,
        program: 0,
        capo: 0,
    };
    for format in ALL {
        let doc = read(&song, format);
        assert!(doc.tracks[0].tuning.is_empty(), "percussion has no tuning");
        assert_eq!(doc.tracks[0].midi_channel, Some(9));
        let n = notes(&doc);
        let mut hits: Vec<_> = n.iter().map(|n| (n.articulation, n.midi, n.fret)).collect();
        hits.sort();
        assert_eq!(
            hits,
            [(Some(36), Some(36), None), (Some(42), Some(42), None)]
        );
        assert_eq!(doc.tracks[0].percussion_articulations.len(), 2);
        assert_eq!(doc.bars[0].clef.as_deref(), Some("Neutral"));
    }
}

#[test]
fn gp5_second_voice_is_kept_only_when_it_has_beats() {
    let mut song = Song::guitar(vec![vec![quarter(1, 0)], vec![quarter(1, 0)]]);
    song.bars[1].voice2 = vec![vec![quarter(2, 3)]];
    for format in [Format::Gp5v00, Format::Gp5v10] {
        let doc = read(&song, format);
        assert_eq!(doc.bars[0].voices.len(), 1, "{format:?}");
        assert_eq!(doc.bars[1].voices.len(), 2);
        assert_eq!(doc.bars[1].voices[1].beats[0].notes[0].fret, Some(3));
        let mut ids: Vec<u32> = doc
            .bars
            .iter()
            .flat_map(|b| b.voices.iter().map(|v| v.id))
            .collect();
        ids.dedup();
        assert_eq!(ids.len(), 3, "voice ids are unique");
    }
}

#[test]
fn what_the_model_cannot_hold_is_reported() {
    let song = Song::guitar(vec![vec![Beat {
        text: Some("riff".into()),
        ..quarter(1, 0)
    }]]);
    let (_, dropped) = read_with_report(&write(&song, Format::Gp5v10)).unwrap();
    assert!(dropped.contains(&Dropped {
        what: "beat text",
        count: 1
    }));
}

#[test]
fn truncating_a_file_anywhere_never_panics() {
    let mut song = Song::guitar(vec![vec![
        Beat {
            tempo: Some(90),
            text: Some("x".into()),
            ..beat(
                0,
                vec![Note {
                    bend: vec![(0, 0), (6, 50)],
                    ..note(2, 5)
                }],
            )
        },
        quarter(3, 4),
    ]]);
    song.bars[0].marker = Some("A".into());
    for format in ALL {
        let bytes = write(&song, format);
        let whole = read_with_report(&bytes).is_ok();
        assert!(whole, "{format:?}");
        for end in 0..bytes.len() {
            let _ = read_with_report(&bytes[..end]);
        }
    }
}

#[test]
fn garbage_after_a_valid_header_is_an_error() {
    let mut bytes = write(&Song::guitar(vec![vec![quarter(1, 0)]]), Format::Gp5v10);
    bytes.truncate(60);
    bytes.extend([0xFF; 4000]);
    assert!(read_with_report(&bytes).is_err());
    assert!(read_with_report(b"not a score").is_err());
}

#[cfg(feature = "gp5")]
#[test]
fn adapters_claim_only_their_own_version() {
    let song = Song::guitar(vec![vec![quarter(1, 0)]]);
    let gp5 = write(&song, Format::Gp5v10);
    let gp4 = write(&song, Format::Gp4);
    assert!(Gp5::detect(&gp5));
    assert!(!Gp5::detect(&gp4));
    assert!(Gp5::read(&gp4).is_err());
    assert_eq!(Gp5::read(&gp5).unwrap().note_count(), 1);
}

#[cfg(all(feature = "gp3", feature = "gp4", feature = "gp5"))]
#[test]
fn load_detects_each_version_by_content() {
    let song = Song::guitar(vec![vec![quarter(1, 0)]]);
    for format in ALL {
        let doc = crate::load(&write(&song, format)).expect("claimed by an adapter");
        assert_eq!(doc.note_count(), 1, "{format:?}");
    }
}

#[cfg(feature = "gp")]
#[test]
fn a_legacy_file_converts_to_gp_and_back() {
    let song = Song::guitar(vec![
        vec![beat(1, vec![note(6, 3), note(5, 5)]), quarter(2, 1)],
        vec![Beat {
            rest: true,
            ..Beat::default()
        }],
    ]);
    for format in ALL {
        let doc = read(&song, format);
        let gp = crate::save(&doc).unwrap();
        let back = <crate::format::gp::Gp as ReadFormat>::read(&gp).unwrap();
        assert_eq!(back.note_count(), doc.note_count(), "{format:?}");
        assert_eq!(back.tracks[0].tuning, doc.tracks[0].tuning);
        assert_eq!(back.master_bars.len(), 2);
        let pitches = |d: &Document| notes(d).iter().map(|n| n.midi).collect::<Vec<_>>();
        assert_eq!(pitches(&back), pitches(&doc));
    }
}

#[test]
fn key_signatures_name_their_tonic() {
    let key = |fifths, minor| key_signature(fifths, minor).map(|k| (k.tonic, k.minor));
    assert_eq!(key(0, false), Some((0, false)), "C major");
    assert_eq!(key(2, false), Some((2, false)), "two sharps: D major");
    assert_eq!(key(-1, false), Some((5, false)), "one flat: F major");
    assert_eq!(key(0, true), Some((9, true)), "A minor");
    assert_eq!(key(3, true), Some((6, true)), "three sharps: F sharp minor");
    assert_eq!(key(8, false), None);
}

#[test]
fn gp4_and_gp5_read_track_lyrics_with_one_based_measure_offsets() {
    let mut song = Song::guitar(vec![
        vec![quarter(1, 0)],
        vec![quarter(1, 1), quarter(1, 2)],
    ]);
    song.lyrics = Some((1, vec![(2, "riv-er".into())]));
    for format in NOT_GP3 {
        let (doc, losses) = read_with_report(&write(&song, format)).unwrap();
        assert_eq!(doc.lyric_lines(0)[0].start_bar, 1);
        assert_eq!(doc.lyrics_by_beat(0)[&(1, 0, 0)], ["riv"]);
        assert_eq!(doc.lyrics_by_beat(0)[&(1, 0, 1)], ["er"]);
        assert!(!format!("{losses:?}").contains("lyrics"));
    }
    assert!(read(&song, Format::Gp3).lyric_lines(0).is_empty());
}

#[test]
fn key_changes_are_read_per_bar_in_every_format() {
    let mut song = Song::guitar(vec![vec![quarter(1, 0)]; 4]);
    song.key = 1;
    song.bars[1].key = Some((-1, true));
    song.bars[2].key = Some((-1, true));
    song.bars[3].key = Some((0, false));
    for format in ALL {
        let (doc, losses) = read_with_report(&write(&song, format)).unwrap();
        let keys: Vec<_> = doc
            .master_bars
            .iter()
            .map(|m| m.key.map(|k| (k.tonic, k.minor)))
            .collect();
        assert_eq!(doc.key.map(|k| k.tonic), Some(7), "{format:?}");
        assert_eq!(
            keys,
            [None, Some((2, true)), None, Some((0, false))],
            "{format:?}"
        );
        assert!(!format!("{losses:?}").contains("key"), "{losses:?}");
    }
}

#[test]
fn a_heavy_accent_stays_heavy() {
    let accented = |accent, heavy_accent| Note {
        accent,
        heavy_accent,
        ..note(1, 0)
    };
    let song = Song::guitar(vec![vec![
        beat(0, vec![accented(false, true)]),
        beat(0, vec![accented(true, false)]),
    ]]);
    for format in ALL {
        let doc = read(&song, format);
        let found: Vec<_> = notes(&doc).iter().map(|n| n.techniques.clone()).collect();
        assert_eq!(
            found,
            [vec![Technique::HeavyAccent], vec![Technique::Accent]],
            "{format:?}"
        );
    }
}

#[test]
fn the_written_accidental_count_survives_conversion_from_every_format() {
    for count in [-7, -6, 6, 7] {
        let mut song = Song::guitar(vec![vec![quarter(1, 0)]; 2]);
        song.key = count;
        song.bars[1].key = Some((if count < 0 { count + 12 } else { count - 12 }, false));
        for format in ALL {
            let doc = read(&song, format);
            assert!(doc.master_bars[1].key.is_some(), "{format:?} {count}");
            let saved = crate::save(&doc).unwrap();
            let mut zip = zip::ZipArchive::new(std::io::Cursor::new(saved)).unwrap();
            let mut payload = String::new();
            let mut entry = zip.by_name("Content/score.gpif").unwrap();
            std::io::Read::read_to_string(&mut entry, &mut payload).unwrap();
            let written = format!("<AccidentalCount>{count}</AccidentalCount>");
            assert!(payload.contains(&written), "{format:?} {count}");
        }
    }
}
