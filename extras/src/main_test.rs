use super::*;

#[test]
fn output_refuses_an_existing_path() {
    let path = std::env::temp_dir().join(format!("tabs-test-{}", std::process::id()));
    fs::write(&path, b"existing").expect("create test file");
    assert!(refuse_overwrite(path.to_str().expect("utf-8 path")).is_err());
    fs::remove_file(path).expect("remove test file");
}

#[test]
fn one_based_number_parser_reports_missing_values() {
    let value = "3".to_string();
    assert_eq!(number(Some(&value), "bar").expect("number"), 3);
    assert!(number(None, "bar").is_err());
}

use guitar_tabs::fixtures;
use serde_json::Value;

pub(crate) struct Scratch(std::path::PathBuf);

impl Scratch {
    pub(crate) fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("tabs-json-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("scratch dir");
        Self(dir)
    }

    pub(crate) fn score(&self, name: &str, document: &guitar_tabs::Document) -> String {
        let path = self.0.join(name);
        fs::write(
            &path,
            <Gp as WriteFormat>::write(document).expect("write gp"),
        )
        .expect("save");
        path.to_string_lossy().into_owned()
    }

    pub(crate) fn path(&self, name: &str) -> String {
        self.0.join(name).to_string_lossy().into_owned()
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

pub(crate) fn json(args: &[&str]) -> Value {
    let mut args: Vec<String> = args.iter().map(|arg| arg.to_string()).collect();
    args.push("--json".into());
    let report = execute(args).expect("command succeeds");
    assert!(report.json, "--json selects JSON output");
    serde_json::from_str(&report.render()).expect("output is one JSON document")
}

#[test]
fn json_flag_is_accepted_anywhere_and_text_stays_the_default() {
    let scratch = Scratch::new("flag");
    let song = scratch.score("song.gp", &fixtures::power_chords());
    let text = execute(vec!["info".into(), song.clone()]).expect("info");
    assert!(!text.json);
    assert!(text.render().starts_with("title:"));
    let first = execute(vec!["--json".into(), "info".into(), song]).expect("info");
    assert!(first.json);
    assert!(
        !first.render().contains('\n'),
        "JSON is compact: one line, no indentation"
    );
}

#[test]
fn info_json_reports_tracks_bars_notes_and_sections() {
    let scratch = Scratch::new("info");
    let document = fixtures::meters_and_sections();
    let song = scratch.score("song.gp", &document);
    let report = json(&["info", &song]);
    assert_eq!(report["bars"], document.master_bars.len());
    assert_eq!(report["notes"], document.note_count());
    assert_eq!(report["tracks"][0]["number"], 1);
    assert_eq!(report["tracks"][0]["name"], document.tracks[0].name);
    assert_eq!(
        report["tracks"][0]["tuning"],
        serde_json::json!(document.tracks[0].tuning)
    );
    let sections = report["sections"].as_array().expect("sections array");
    assert!(!sections.is_empty(), "the fixture has section markers");
    assert!(
        sections[0]["bar"].as_u64().expect("bar") >= 1,
        "bars are one-based"
    );
}

#[test]
fn tab_json_carries_the_window_and_the_rendered_text() {
    let scratch = Scratch::new("tab");
    let song = scratch.score("song.gp", &fixtures::power_chords());
    let report = json(&["tab", &song, "--start", "2", "--end", "3"]);
    assert_eq!(report["track"], 1);
    assert_eq!(report["start"], 2);
    assert_eq!(report["end"], 3);
    assert!(report["tab"].as_str().expect("tab text").contains('|'));
}

#[test]
fn diff_json_lists_the_bars_that_differ() {
    let scratch = Scratch::new("diff");
    let original = fixtures::power_chords();
    let mut edited = original.clone();
    pitch::transpose_track(&mut edited, 0, 1, 1, 2).expect("transpose bar 2");
    let left = scratch.score("left.gp", &original);
    let right = scratch.score("right.gp", &edited);
    let report = json(&["diff", &left, &right]);
    assert_eq!(
        report["changed"],
        serde_json::json!([{"track": 1, "bar": 2}])
    );
    assert_eq!(report["left"]["bars"], original.master_bars.len());
    let same = json(&["diff", &left, &left]);
    assert_eq!(same["changed"], serde_json::json!([]));
}

#[test]
fn write_commands_report_what_they_wrote() {
    let scratch = Scratch::new("write");
    let song = scratch.score("song.gp", &fixtures::power_chords());
    let out = scratch.path("out.gp");
    let report = json(&["transpose", &song, &out, "2"]);
    assert_eq!(report["command"], "transpose");
    assert_eq!(report["output"], out);
    let written = score(&out).expect("output is a readable score");
    assert_eq!(report["notes"], written.note_count());
    assert_eq!(report["bars"], written.master_bars.len());
}

/// Power chords fretted on drop B, which start on the open low string.
fn drop_b() -> guitar_tabs::Document {
    let mut document = fixtures::power_chords();
    pitch::retune_preserve_fingering(&mut document, 0, "Drop B").expect("drop B");
    document
}

#[test]
fn transpose_refuses_a_note_off_the_fretboard_and_names_the_retune_flag() {
    let scratch = Scratch::new("transpose-strict");
    let song = scratch.score("song.gp", &drop_b());
    let out = scratch.path("out.gp");
    let args = ["transpose", &song, &out, "-2"];
    let error = execute(args.iter().map(|arg| arg.to_string()).collect())
        .err()
        .expect("fails")
        .to_string();
    assert!(error.contains("Unplayable"), "{error}");
    assert!(error.contains("--retune"), "{error}");
    assert!(!Path::new(&out).exists(), "nothing is written");
}

#[test]
fn transpose_with_retune_moves_the_tuning_and_keeps_the_frets() {
    let scratch = Scratch::new("transpose-retune");
    let original = drop_b();
    let song = scratch.score("song.gp", &original);
    let out = scratch.path("out.gp");
    let report = json(&["transpose", &song, &out, "-2", "--retune"]);
    assert_eq!(
        report["retuned"],
        serde_json::json!([1]),
        "one-based track numbers"
    );
    let written = score(&out).expect("output is a readable score");
    assert_eq!(
        pitch::preset_name_for_tuning(&written.tracks[0].tuning),
        Some("Drop A")
    );
    let frets = |document: &guitar_tabs::Document| {
        document
            .bars
            .iter()
            .flat_map(|bar| &bar.voices)
            .flat_map(|voice| &voice.beats)
            .flat_map(|beat| &beat.notes)
            .map(|note| (note.string, note.fret, note.midi))
            .collect::<Vec<_>>()
    };
    let expected: Vec<_> = frets(&original)
        .into_iter()
        .map(|(string, fret, midi)| (string, fret, midi.map(|midi| midi - 2)))
        .collect();
    assert_eq!(frets(&written), expected, "frets kept, pitch a tone lower");
    let text = execute(
        [
            "transpose",
            &song,
            &scratch.path("text.gp"),
            "-2",
            "--retune",
        ]
        .iter()
        .map(|arg| arg.to_string())
        .collect(),
    )
    .expect("transpose");
    assert_eq!(text.render(), "retuned track 1 by -2 semitones");
}

#[test]
fn restring_moves_a_track_to_seven_strings_in_either_mode() {
    let scratch = Scratch::new("restring");
    let song = scratch.score("song.gp", &fixtures::power_chords());
    let tuning = "35,40,45,50,55,59,64";

    let shapes = scratch.path("shapes.gp");
    let report = json(&["restring", &song, &shapes, tuning]);
    assert_eq!(report["command"], "restring");
    let written = score(&shapes).expect("readable");
    assert_eq!(written.tracks[0].tuning.len(), 7);

    let adapted = scratch.path("adapted.gp");
    json(&[
        "restring", &song, &adapted, tuning, "--adapt", "--track", "1",
    ]);
    let original = fixtures::power_chords();
    let pitches = |document: &guitar_tabs::Document| {
        document
            .bars
            .iter()
            .flat_map(|bar| &bar.voices)
            .flat_map(|voice| &voice.beats)
            .flat_map(|beat| &beat.notes)
            .map(|note| note.midi)
            .collect::<Vec<_>>()
    };
    assert_eq!(
        pitches(&score(&adapted).expect("readable")),
        pitches(&original)
    );
}

#[test]
fn restring_reports_bad_arguments_and_writes_nothing() {
    let scratch = Scratch::new("restring-bad");
    let song = scratch.score("song.gp", &fixtures::power_chords());
    let out = scratch.path("out.gp");
    for extra in [vec!["--track", "9"], vec!["--octave-up"], vec!["--track"]] {
        let mut args = vec!["restring", &song, &out, "35,40,45,50,55,59,64"];
        args.extend(extra);
        let result = execute(args.iter().map(|arg| arg.to_string()).collect());
        assert!(result.is_err(), "{args:?}");
    }
    assert!(!Path::new(&out).exists(), "nothing is written");
}

#[test]
fn diff_text_shows_what_changed_and_where() {
    let scratch = Scratch::new("diff-text");
    let original = fixtures::power_chords();
    let mut edited = original.clone();
    pitch::transpose_track(&mut edited, 0, 1, 1, 2).expect("transpose bar 2");
    edited.tracks[0].name = "Rhythm".into();
    let left = scratch.score("left.gp", &original);
    let right = scratch.score("right.gp", &edited);
    let text = execute(vec!["diff".into(), left.clone(), right])
        .expect("diff")
        .render();
    assert!(text.contains("track 1, bar 2"), "{text}");
    assert!(text.contains("renamed"), "{text}");
    assert!(
        !text.contains("track 1, bar 1:"),
        "unchanged bars are not listed: {text}"
    );
    let same = execute(vec!["diff".into(), left.clone(), left])
        .expect("diff")
        .render();
    assert!(same.contains("no differences"), "{same}");
}

#[test]
fn diff_json_reports_tracks_sections_and_bar_details_one_based() {
    let scratch = Scratch::new("diff-full");
    let original = fixtures::meters_and_sections();
    let mut edited = original.clone();
    edited.tracks[0].name = "Lead".into();
    guitar_tabs::edits::set_section(&mut edited, 0, Some("Verse".into())).expect("section");
    let left = scratch.score("left.gp", &original);
    let right = scratch.score("right.gp", &edited);
    let report = json(&["diff", &left, &right]);
    assert_eq!(report["tracks"][0]["kind"], "renamed");
    assert_eq!(report["tracks"][0]["track"], 1);
    assert_eq!(report["sections"][0]["bar"], 1);
    assert_eq!(report["sections"][0]["to"], "Verse");
}

#[test]
fn diff_json_bar_entries_are_flat_and_one_based() {
    let scratch = Scratch::new("diff-flat");
    let original = fixtures::power_chords();
    let mut edited = original.clone();
    pitch::transpose_track(&mut edited, 0, 1, 1, 2).expect("transpose bar 2");
    let left = scratch.score("left.gp", &original);
    let right = scratch.score("right.gp", &edited);
    let report = json(&["diff", &left, &right]);
    let bar = &report["bars"][0];
    assert_eq!(bar["kind"], "changed");
    assert_eq!(bar["bar"], 2);
    assert_eq!(bar["beats"][0], 1, "beats are one-based too");
}

/// (start, end, pitch) of each note of a track.
type Notes<'a> = &'a [(u32, u32, u8)];

/// A format 1 MIDI file, 480 ticks per quarter: a conductor track, then one
/// named track per entry holding (start, end, pitch) notes.
fn midi_file(tracks: &[(&str, Notes)]) -> Vec<u8> {
    let chunk = |data: Vec<u8>| {
        let mut out = b"MTrk".to_vec();
        out.extend((data.len() as u32).to_be_bytes());
        out.extend(data);
        out
    };
    let mut out = b"MThd\0\0\0\x06\0\x01".to_vec();
    out.extend((tracks.len() as u16 + 1).to_be_bytes());
    out.extend(480u16.to_be_bytes());
    out.extend(chunk(vec![0, 0xff, 0x58, 4, 4, 2, 24, 8, 0, 0xff, 0x2f, 0]));
    for (name, notes) in tracks {
        let mut events: Vec<(u32, [u8; 3])> = notes
            .iter()
            .flat_map(|&(start, end, pitch)| [(start, [0x90, pitch, 100]), (end, [0x80, pitch, 0])])
            .collect();
        events.sort_by_key(|(at, event)| (*at, event[0]));
        let mut data = vec![0, 0xff, 0x03, name.len() as u8];
        data.extend(name.as_bytes());
        let mut previous = 0;
        for (at, event) in events {
            // Deltas below 128 ticks fit one byte; larger ones need the varlen form.
            let mut delta = at - previous;
            let mut bytes = vec![(delta & 0x7f) as u8];
            delta >>= 7;
            while delta > 0 {
                bytes.insert(0, (delta & 0x7f) as u8 | 0x80);
                delta >>= 7;
            }
            data.extend(bytes);
            data.extend(event);
            previous = at;
        }
        data.extend([0, 0xff, 0x2f, 0]);
        out.extend(chunk(data));
    }
    out
}

#[test]
fn track_spec_reads_source_kind_and_tuning() {
    let spec = track_spec("2=Guitar L:guitar:G#1,D#2,G#2,C#3,F#3,A#3,D#4").expect("parses");
    assert_eq!(spec.source, Source::Index(1));
    assert_eq!(spec.name, "Guitar L");
    assert_eq!(spec.tuning, [32, 39, 44, 49, 54, 58, 63]);
    let spec = track_spec("Drums:drums").expect("parses");
    assert_eq!(spec.source, Source::Name("Drums".into()));
    assert_eq!(spec.instrument, Instrument::Drums);
    assert!(track_spec("Bass:bass").is_err(), "a bass needs a tuning");
    assert!(
        track_spec("0=Bass:bass:E1").is_err(),
        "track numbers start at 1"
    );
    assert!(track_spec("Bass:cello:E1").is_err());
    assert!(track_spec("Bass:bass:E1,X2").is_err());
}

#[test]
fn from_midi_writes_a_score_with_markers() {
    let scratch = Scratch::new("from-midi");
    let input = scratch.path("in.mid");
    fs::write(
        &input,
        midi_file(&[
            ("Gtr", &[(0, 480, 32), (1920, 2400, 39)]),
            ("Bass", &[(0, 960, 20)]),
        ]),
    )
    .expect("save midi");
    let markers = scratch.path("markers.json");
    fs::write(
        &markers,
        r#"[{"bar": 2, "text": "check: pitch"}, {"bar": 2, "text": "check: rhythm"}]"#,
    )
    .expect("save markers");
    let output = scratch.path("out.gp");
    let report = json(&[
        "from-midi",
        &input,
        &output,
        "--track",
        "Gtr=Guitar L:guitar:G#1,D#2,G#2,C#3,F#3,A#3,D#4",
        "--track",
        "Bass:bass:G#0,D#1,G#1,C#2,F#2",
        "--grid",
        "16,12",
        "--markers",
        &markers,
    ]);
    assert_eq!(report["command"], "from-midi");
    assert_eq!(report["tracks"], 2);
    assert_eq!(report["bars"], 2);
    assert_eq!(report["notes"], 3);
    let info = json(&["info", &output]);
    assert_eq!(info["tracks"][0]["name"], "Guitar L");
    assert_eq!(
        info["tracks"][0]["tuning"].as_array().map(Vec::len),
        Some(7)
    );
    assert_eq!(info["sections"][0]["bar"], 2);
    assert_eq!(info["sections"][0]["label"], "check: pitch / check: rhythm");
}

#[test]
fn from_midi_names_the_bar_of_an_unplayable_note() {
    let scratch = Scratch::new("from-midi-range");
    let input = scratch.path("in.mid");
    fs::write(
        &input,
        midi_file(&[("Gtr", &[(0, 480, 40), (1920, 2400, 30)])]),
    )
    .expect("save");
    let args = [
        "from-midi",
        &input,
        &scratch.path("out.gp"),
        "--track",
        "Gtr:guitar:E2,A2,D3,G3,B3,E4",
    ];
    let error = execute(args.iter().map(|arg| arg.to_string()).collect())
        .err()
        .expect("fails")
        .to_string();
    assert!(error.contains("bar 2"), "{error}");
}

#[test]
fn from_midi_takes_keyswitches_and_reports_dropped_notes() {
    let scratch = Scratch::new("from-midi-options");
    let input = scratch.path("in.mid");
    fs::write(
        &input,
        midi_file(&[(
            "Gtr",
            &[
                (0, 10, 25),
                (0, 480, 40),
                (1920, 2400, 40),
                (1920, 2400, 41),
            ],
        )]),
    )
    .expect("save");
    let output = scratch.path("out.gp");
    let report = json(&[
        "from-midi",
        &input,
        &output,
        "--keyswitch",
        "25:palm-mute",
        "--drop-unplayable",
        "--track",
        "Gtr:guitar:E2,A2,D3,G3,B3,E4",
    ]);
    assert_eq!(report["notes"], 2);
    assert_eq!(
        report["dropped"],
        serde_json::json!([{ "track": "Gtr", "bar": 2, "notes": ["F2"] }])
    );
    let document = guitar_tabs::load(&fs::read(&output).expect("read")).expect("loads");
    let mut notes = document
        .bars
        .iter()
        .flat_map(|bar| &bar.voices[0].beats)
        .flat_map(|beat| &beat.notes);
    assert!(notes.all(|note| note
        .techniques
        .contains(&guitar_tabs::model::Technique::PalmMute)));
    assert!(keyswitch("25:wah").is_err());
    assert!(keyswitch("200:sustain").is_err());
    assert!(
        FROM_MIDI_USAGE.contains("--keyswitch") && FROM_MIDI_USAGE.contains("--drop-unplayable")
    );
}

/// Meters 4/4, 3/4, 6/8, 7/8, 5/4, 12/8 with 120 BPM, a gradual 90 at bar 3 and
/// 150 at bar 5.
fn tempo_and_meters() -> guitar_tabs::Document {
    use guitar_tabs::model::TempoChange;
    let mut document = fixtures::meters_and_sections();
    document.tempo_map = vec![
        TempoChange {
            at_bar: 0,
            bpm: 120.0,
            linear: false,
        },
        TempoChange {
            at_bar: 2,
            bpm: 90.0,
            linear: true,
        },
        TempoChange {
            at_bar: 4,
            bpm: 150.0,
            linear: false,
        },
    ];
    document
}

fn close(value: &Value, expected: f64) {
    let actual = value.as_f64().expect("a number");
    assert!((actual - expected).abs() < 1e-9, "{actual} != {expected}");
}

#[test]
fn tempo_map_json_is_set_tempo_map_markers_in_quarter_notes_and_seconds() {
    let scratch = Scratch::new("tempo-map");
    let song = scratch.score("song.gp", &tempo_and_meters());
    let report = json(&["tempo-map", &song]);
    let markers = report["markers"].as_array().expect("markers");
    // (bar, quarter notes, seconds, bpm, numerator, denominator, linear)
    let expected = [
        (1, 0.0, 0.0, 120.0, 4, 4, false),
        (2, 4.0, 2.0, 120.0, 3, 4, false),
        (3, 7.0, 3.5, 90.0, 6, 8, true),
        (4, 10.0, 5.5, 90.0, 7, 8, false),
        (5, 13.5, 5.5 + 3.5 * 60.0 / 90.0, 150.0, 5, 4, false),
        (6, 18.5, 5.5 + 3.5 * 60.0 / 90.0 + 2.0, 150.0, 12, 8, false),
    ];
    assert_eq!(markers.len(), expected.len(), "{report}");
    for (marker, (bar, quarters, seconds, bpm, numerator, denominator, linear)) in
        markers.iter().zip(expected)
    {
        assert_eq!(marker["bar"], bar, "{marker}");
        close(&marker["quarter_notes"], quarters);
        close(&marker["time_seconds"], seconds);
        close(&marker["bpm"], bpm);
        assert_eq!(marker["numerator"], numerator, "{marker}");
        assert_eq!(marker["denominator"], denominator, "{marker}");
        assert_eq!(marker["linear"], linear, "{marker}");
    }
    assert_eq!(
        report
            .as_object()
            .map(|object| object.keys().collect::<Vec<_>>()),
        Some(vec![&"markers".to_string()]),
        "the document is set_tempo_map's argument object as it stands"
    );
}

#[test]
fn tempo_map_follows_the_playback_order_and_skips_bars_without_a_change() {
    let mut document = fixtures::tempo_changes();
    // Bars 1-3 play twice: 105 BPM, 72 at bar 3, back to 105, 72 again, then 160 at bar 5.
    document.master_bars[0].repeat_start = true;
    document.master_bars[2].repeat_end = Some(2);
    let scratch = Scratch::new("tempo-map-repeat");
    let song = scratch.score("song.gp", &document);
    let markers = json(&["tempo-map", &song])["markers"].clone();
    let bars: Vec<_> = markers
        .as_array()
        .expect("markers")
        .iter()
        .map(|marker| (marker["bar"].clone(), marker["quarter_notes"].clone()))
        .collect();
    assert_eq!(
        bars,
        [(1, 0.0), (3, 8.0), (1, 12.0), (3, 20.0), (5, 28.0)]
            .map(|(bar, quarters)| (json!(bar), json!(quarters)))
    );
}

#[test]
fn tempo_map_assumes_120_bpm_like_the_midi_export_when_the_score_has_none() {
    let scratch = Scratch::new("tempo-map-none");
    let song = scratch.score("song.gp", &fixtures::power_chords());
    let report = json(&["tempo-map", &song]);
    assert_eq!(report["markers"].as_array().map(Vec::len), Some(1));
    close(&report["markers"][0]["bpm"], 120.0);
    let text = execute(vec!["tempo-map".into(), song]).expect("text");
    assert!(
        text.render().contains("120 BPM assumed"),
        "{}",
        text.render()
    );
}

#[test]
fn tempo_map_text_lists_one_line_per_marker() {
    let scratch = Scratch::new("tempo-map-text");
    let song = scratch.score("song.gp", &tempo_and_meters());
    let text = execute(vec!["tempo-map".into(), song])
        .expect("text")
        .render();
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), 6, "{text}");
    assert_eq!(lines[0], "bar 1: 120 BPM, 4/4, quarter note 0, 0.000 s");
    assert_eq!(
        lines[2],
        "bar 3: 90 BPM (gradual), 6/8, quarter note 7, 3.500 s"
    );
}
