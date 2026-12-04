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
