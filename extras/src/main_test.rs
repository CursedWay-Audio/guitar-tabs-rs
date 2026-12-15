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

struct Scratch(std::path::PathBuf);

impl Scratch {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("tabs-json-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("scratch dir");
        Self(dir)
    }

    fn score(&self, name: &str, document: &guitar_tabs::Document) -> String {
        let path = self.0.join(name);
        fs::write(
            &path,
            <Gp as WriteFormat>::write(document).expect("write gp"),
        )
        .expect("save");
        path.to_string_lossy().into_owned()
    }

    fn path(&self, name: &str) -> String {
        self.0.join(name).to_string_lossy().into_owned()
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn json(args: &[&str]) -> Value {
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
