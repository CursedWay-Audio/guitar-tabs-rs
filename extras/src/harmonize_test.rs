use super::*;
use crate::tests::{json, Scratch};
use guitar_tabs::facade::generation::{generate_harmony, HarmonyConfig};
use guitar_tabs::fixtures;

/// What the library adds for `harmony` on track 0 of the power-chord riff, as
/// sorted pitches, with the CLI's defaults.
fn expected(harmony: HarmonyType) -> Vec<i32> {
    let mut document = fixtures::power_chords();
    let mut config = HarmonyConfig::diatonic_third(0, DEFAULT_SEED);
    config.harmony = harmony;
    config.tuning = document.tracks[0].tuning.clone();
    let added = generate_harmony(&mut document, config).expect("harmony");
    pitches(&document, added.track_index)
}

fn pitches(document: &Document, track: usize) -> Vec<i32> {
    let ids: Vec<i32> = document
        .master_bars
        .iter()
        .map(|master| master.bar_ids[track])
        .collect();
    let mut pitches: Vec<i32> = document
        .bars
        .iter()
        .filter(|bar| ids.contains(&(bar.id as i32)))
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
fn harmonize_adds_a_diatonic_third_above_by_default() {
    let scratch = Scratch::new("harmonize");
    let song = scratch.score("song.gp", &fixtures::power_chords());
    let out = scratch.path("out.gp");
    let report = json(&["harmonize", &song, &out, "1"]);
    assert_eq!(report["command"], "harmonize");
    assert_eq!(report["input"], song);
    assert_eq!(report["output"], out);
    assert_eq!(report["tracks"], 2);
    assert_eq!(report["source"], 1);
    assert_eq!(report["track"], 2);
    assert_eq!(report["name"], "Harmony +2");
    let written = score(&out).expect("output is a readable score");
    assert_eq!(written.tracks[1].name, "Harmony +2");
    assert_eq!(written.tracks[1].tuning, written.tracks[0].tuning);
    let added = pitches(&written, 1);
    assert_eq!(added, expected(HarmonyType::Diatonic { steps: 2 }));
    assert_eq!(report["harmony_notes"], added.len());
    assert_eq!(report["notes"], written.note_count());
    assert_eq!(report["diagnostics"]["unplayable_notes"], 0);
    assert_eq!(report["warnings"], json!([]));
}

#[test]
fn harmonize_takes_diatonic_steps_or_a_parallel_interval() {
    let scratch = Scratch::new("harmonize-interval");
    let song = scratch.score("song.gp", &fixtures::power_chords());
    let below = scratch.path("below.gp");
    let report = json(&["harmonize", &song, &below, "1", "--steps", "-2"]);
    assert_eq!(report["name"], "Harmony -2");
    let down = expected(HarmonyType::Diatonic { steps: -2 });
    assert_ne!(down, expected(HarmonyType::Diatonic { steps: 2 }));
    assert_eq!(pitches(&score(&below).expect("score"), 1), down);

    let fifth = scratch.path("fifth.gp");
    let report = json(&[
        "harmonize",
        &song,
        &fifth,
        "1",
        "--semitones",
        "7",
        "--name",
        "Fifths",
    ]);
    assert_eq!(report["name"], "Fifths");
    assert_eq!(
        pitches(&score(&fifth).expect("score"), 1),
        expected(HarmonyType::Parallel { semitones: 7 })
    );
}

#[test]
fn harmonize_text_names_the_new_track() {
    let scratch = Scratch::new("harmonize-text");
    let song = scratch.score("song.gp", &fixtures::power_chords());
    let text = execute(vec![
        "harmonize".into(),
        song,
        scratch.path("out.gp"),
        "1".into(),
    ])
    .expect("harmonize")
    .render();
    assert!(
        text.starts_with("added track 2 \"Harmony +2\" from track 1:"),
        "{text}"
    );
}

#[test]
fn harmonize_refuses_bad_tracks_options_and_existing_outputs() {
    let scratch = Scratch::new("harmonize-errors");
    let mut drums = fixtures::power_chords();
    drums.tracks[0].tuning = vec![0; drums.tracks[0].tuning.len()];
    let kit = scratch.score("kit.gp", &drums);
    let song = scratch.score("song.gp", &fixtures::power_chords());
    let out = scratch.path("out.gp");
    assert!(fails(&["harmonize", &kit, &out, "1"]).contains("percussion"));
    assert!(fails(&["harmonize", &song, &out, "0"]).contains("start at 1"));
    assert!(fails(&["harmonize", &song, &out, "2"]).contains("no track 2"));
    assert!(fails(&[
        "harmonize",
        &song,
        &out,
        "1",
        "--steps",
        "2",
        "--semitones",
        "4"
    ])
    .contains("either"));
    assert!(fails(&["harmonize", &song, &out, "1", "--bogus", "1"]).contains("--bogus"));
    assert!(fails(&["harmonize", &song]).contains("usage"));
    assert!(fails(&["harmonize", &song, &song, "1"]).contains("refusing to overwrite"));
    assert!(!Path::new(&out).exists());
}

#[test]
fn harmony_warnings_count_the_notes_left_out() {
    let diagnostics = HarmonyDiagnostics {
        unplayable_notes: 3,
        voice_leading_rejections: 9,
        voice_leading_rejected_notes: 2,
    };
    let warnings = warnings(&diagnostics);
    assert_eq!(warnings.len(), 2, "{warnings:?}");
    assert!(warnings[0].starts_with("3 source notes"), "{warnings:?}");
    assert!(warnings[1].starts_with("2 source notes"), "{warnings:?}");
    assert!(super::warnings(&HarmonyDiagnostics::default()).is_empty());
}
