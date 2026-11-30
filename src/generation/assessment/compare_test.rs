use super::*;

use crate::fixtures;
use crate::model::Technique;
use crate::pitch;

fn same(doc: &Document) -> Comparison {
    compare(doc, doc, &CompareOptions::default()).expect("comparable")
}

fn palm_muted(doc: &Document) -> Document {
    let mut copy = doc.clone();
    for bar in &mut copy.bars {
        for voice in &mut bar.voices {
            for beat in &mut voice.beats {
                for note in &mut beat.notes {
                    note.techniques.push(Technique::PalmMute);
                }
            }
        }
    }
    copy
}

#[test]
fn a_document_compared_with_itself_is_identical() {
    let doc = fixtures::scale_run();
    let c = same(&doc);
    assert_eq!(c.rhythm_cell_overlap, 1.0);
    assert_eq!(c.technique_distance, 0.0);
    assert_eq!(c.register_overlap, 1.0);
    assert_eq!(c.result_density, c.reference_density);
    assert!(c.result_density > 0.0);
    assert_eq!(c.result_register, c.reference_register);
}

#[test]
fn a_transposed_copy_keeps_rhythm_and_shifts_register() {
    let doc = fixtures::scale_run();
    let mut up = doc.clone();
    pitch::transpose(&mut up, 12).expect("transposable");
    let c = compare(&up, &doc, &CompareOptions::default()).expect("comparable");
    assert_eq!(c.rhythm_cell_overlap, 1.0);
    assert_eq!(
        c.result_register.min.map(|p| p - 12),
        c.reference_register.min
    );
    assert_eq!(
        c.result_register.mean.map(|p| p - 12.0),
        c.reference_register.mean
    );
    assert!(c.register_overlap < 1.0);
}

#[test]
fn palm_mutes_on_every_note_change_technique_shares() {
    let doc = fixtures::scale_run();
    let c = compare(&palm_muted(&doc), &doc, &CompareOptions::default()).expect("comparable");
    let share = c.technique_shares["palm_mute"];
    assert_eq!(share.result, 1.0);
    assert_eq!(share.reference, 0.0);
    assert_eq!(c.technique_distance, 1.0);
}

#[test]
fn density_is_reported_per_section() {
    let doc = fixtures::meters_and_sections();
    let c = same(&doc);
    let labels: Vec<&str> = c.section_density.keys().map(String::as_str).collect();
    assert_eq!(labels, ["Chorus", "Intro", "Verse"]);
    for (result, reference) in c.section_density.values() {
        assert_eq!(result, reference);
        assert!(*result > 0.0);
    }
}

#[test]
fn a_document_without_sections_has_no_section_density() {
    assert!(same(&fixtures::scale_run()).section_density.is_empty());
}

#[test]
fn an_out_of_range_track_is_an_error() {
    let doc = fixtures::scale_run();
    let options = CompareOptions {
        reference_track: 9,
        ..CompareOptions::default()
    };
    let error = compare(&doc, &doc, &options).expect_err("missing track");
    assert!(matches!(
        error,
        CompareError::MissingTrack {
            side: "reference",
            track: 9,
            ..
        }
    ));
}

#[test]
fn a_percussion_track_is_rejected() {
    let drums = fixtures::drum_patterns();
    let error = compare(&drums, &drums, &CompareOptions::default()).expect_err("percussion");
    assert!(matches!(
        error,
        CompareError::Percussion { side: "result", .. }
    ));
}

#[test]
fn a_zero_grid_is_a_rhythm_error() {
    let doc = fixtures::scale_run();
    let options = CompareOptions {
        steps_per_quarter: 0,
        ..CompareOptions::default()
    };
    assert!(matches!(
        compare(&doc, &doc, &options),
        Err(CompareError::Rhythm { .. })
    ));
}
