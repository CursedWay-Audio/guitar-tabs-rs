use super::*;
use crate::tests::{json, Scratch};
use guitar_tabs::{edits, fixtures, format::midi};

/// The power-chord guitar plus a copy of it named `Lead/2`; with `percussion`
/// the copy is a drum track (all-zero tuning) whose notes keep their keys.
fn two_tracks(percussion: bool) -> Document {
    let mut document = fixtures::power_chords();
    let copy = edits::clone_track(&mut document, 0).expect("clone track");
    document.tracks[copy].name = "Lead/2".into();
    if percussion {
        let strings = document.tracks[copy].tuning.len();
        document.tracks[copy].tuning = vec![0; strings];
    }
    document
}

/// Sorted note-on pitches of a MIDI file.
fn pitches(path: &str) -> Vec<i32> {
    let document = midi::read(&fs::read(path).expect("read midi")).expect("parse midi");
    let mut pitches: Vec<i32> = document
        .bars
        .iter()
        .flat_map(|bar| &bar.voices)
        .flat_map(|voice| &voice.beats)
        .flat_map(|beat| &beat.notes)
        .filter_map(|note| note.midi)
        .collect();
    pitches.sort_unstable();
    pitches
}

/// Sorted sounding pitches of one track of a score.
fn track_pitches(document: &Document, track: usize) -> Vec<i32> {
    let mut single = document.clone();
    for other in (0..document.tracks.len()).rev().filter(|&i| i != track) {
        edits::remove_track(&mut single, other).expect("remove track");
    }
    let mut pitches: Vec<i32> = single
        .bars
        .iter()
        .flat_map(|bar| &bar.voices)
        .flat_map(|voice| &voice.beats)
        .flat_map(|beat| &beat.notes)
        .filter_map(|note| note.midi)
        .collect();
    pitches.sort_unstable();
    pitches
}

fn fails(args: &[&str]) -> String {
    execute(args.iter().map(|arg| arg.to_string()).collect())
        .err()
        .expect("the command fails")
        .to_string()
}

#[test]
fn export_midi_writes_the_whole_score_and_one_file_per_track() {
    let scratch = Scratch::new("export-midi");
    let document = two_tracks(false);
    let song = scratch.score("song.gp", &document);
    let out = scratch.path("out");
    let report = json(&["export-midi", &song, &out]);
    assert_eq!(report["command"], "export-midi");
    assert_eq!(report["input"], song);
    assert_eq!(report["output"], out);
    assert_eq!(report["transpose"], 0);
    let all = format!("{out}/all.mid");
    let first = format!("{out}/01_gtr.mid");
    let second = format!("{out}/02_Lead_2.mid");
    assert_eq!(report["files"], json!([all, first, second]));
    assert_eq!(
        fs::read(&all).expect("all.mid"),
        guitar_tabs::facade::export_midi(&score(&song).expect("score")).expect("export"),
        "all.mid is the facade's export of the whole score"
    );
    let tracks = report["tracks"].as_array().expect("tracks");
    assert_eq!(tracks.len(), 2);
    assert_eq!(tracks[1]["number"], 2);
    assert_eq!(tracks[1]["name"], "Lead/2");
    assert_eq!(tracks[1]["file"], second);
    assert_eq!(tracks[1]["percussion"], false);
    assert_eq!(tracks[1]["tuning"], json!(document.tracks[1].tuning));
    assert_eq!(tracks[0]["notes"], track_pitches(&document, 0).len());
    assert_eq!(pitches(&first), track_pitches(&document, 0));
    assert_eq!(report["warnings"], json!([]));
}

#[test]
fn export_midi_transposes_the_pitched_tracks_and_leaves_the_drums() {
    let scratch = Scratch::new("export-midi-transpose");
    let document = two_tracks(true);
    let song = scratch.score("song.gp", &document);
    let out = scratch.path("out");
    let report = json(&["export-midi", &song, &out, "--transpose", "-2"]);
    assert_eq!(report["transpose"], -2);
    let shifted: Vec<i32> = track_pitches(&document, 0)
        .iter()
        .map(|pitch| pitch - 2)
        .collect();
    assert_eq!(pitches(&format!("{out}/01_gtr.mid")), shifted);
    assert_eq!(
        pitches(&format!("{out}/02_Lead_2.mid")),
        track_pitches(&document, 1),
        "drum keys name drums, not pitches, so they do not move"
    );
    assert_eq!(report["tracks"][1]["percussion"], true);
    let warnings = report["warnings"].to_string();
    assert!(
        warnings.contains("track 2") && warnings.contains("percussion"),
        "{warnings}"
    );
}

#[test]
fn export_midi_warns_when_the_transpose_leaves_the_midi_range() {
    let scratch = Scratch::new("export-midi-range");
    let song = scratch.score("song.gp", &fixtures::power_chords());
    let out = scratch.path("out");
    let report = json(&["export-midi", &song, &out, "--transpose", "100"]);
    let warnings = report["warnings"].to_string();
    assert!(warnings.contains("MIDI range"), "{warnings}");
    assert!(pitches(&format!("{out}/01_gtr.mid"))
        .iter()
        .all(|pitch| *pitch == 127));
}

#[test]
fn export_midi_text_lists_the_written_files() {
    let scratch = Scratch::new("export-midi-text");
    let song = scratch.score("song.gp", &two_tracks(false));
    let out = scratch.path("out");
    let text = execute(vec!["export-midi".into(), song, out.clone()])
        .expect("export")
        .render();
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), 3, "{text}");
    assert!(lines[0].starts_with(&format!("{out}/all.mid")), "{text}");
    assert!(lines[2].contains("track 2 \"Lead/2\""), "{text}");
}

#[test]
fn export_midi_refuses_an_existing_file_and_writes_nothing() {
    let scratch = Scratch::new("export-midi-exists");
    let song = scratch.score("song.gp", &two_tracks(false));
    let out = scratch.path("out");
    fs::create_dir_all(&out).expect("out dir");
    fs::write(format!("{out}/02_Lead_2.mid"), b"keep").expect("existing file");
    let error = fails(&["export-midi", &song, &out]);
    assert!(error.contains("refusing to overwrite"), "{error}");
    assert!(
        !Path::new(&format!("{out}/all.mid")).exists(),
        "nothing is written when one output exists"
    );
}

#[test]
fn export_midi_reports_usage_errors() {
    assert!(fails(&["export-midi", "song.gp"]).contains("usage"));
    assert!(fails(&["export-midi", "song.gp", "out", "--transpose"]).contains("--transpose"));
    assert!(fails(&["export-midi", "song.gp", "out", "--bogus", "1"]).contains("--bogus"));
}

#[test]
fn file_stems_keep_letters_and_digits_only() {
    assert_eq!(file_stem(0, "Lead/2"), "01_Lead_2");
    assert_eq!(file_stem(11, "Gtr ü"), "12_Gtr_ü");
    assert_eq!(file_stem(2, ""), "03_track");
}
