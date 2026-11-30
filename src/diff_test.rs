use super::*;
use crate::model::TempoChange;
use crate::{edits, fixtures, pitch};

#[test]
fn identical_documents_have_an_empty_diff() {
    let doc = fixtures::meters_and_sections();
    let diff = diff(&doc, &doc);
    assert!(diff.is_empty(), "{diff:?}");
    assert_eq!(
        diff.bar_count,
        (doc.master_bars.len(), doc.master_bars.len())
    );
}

#[test]
fn renumbered_ids_are_not_a_change() {
    let left = fixtures::power_chords();
    let mut right = left.clone();
    for bar in &mut right.bars {
        for voice in &mut bar.voices {
            for beat in &mut voice.beats {
                beat.id += 1000;
                for note in &mut beat.notes {
                    note.id += 1000;
                }
            }
        }
    }
    assert!(diff(&left, &right).is_empty());
}

#[test]
fn a_transposed_bar_is_the_only_changed_bar() {
    let left = fixtures::power_chords();
    let mut right = left.clone();
    pitch::transpose_track(&mut right, 0, 1, 1, 2).expect("transpose bar 2");
    let diff = diff(&left, &right);
    assert_eq!(diff.bars.len(), 1, "{:?}", diff.bars);
    let change = &diff.bars[0];
    assert_eq!((change.track, change.bar), (0, 1));
    let BarChangeKind::Changed {
        notes_added,
        notes_removed,
        ..
    } = change.kind
    else {
        panic!("expected a changed bar, got {:?}", change.kind);
    };
    assert!(notes_added > 0);
    assert_eq!(
        notes_added, notes_removed,
        "every note moved, none appeared"
    );
    assert!(diff.tracks.is_empty() && diff.sections.is_empty());
}

#[test]
fn a_changed_rhythm_is_a_changed_beat_without_note_churn() {
    let left = fixtures::power_chords();
    let mut right = left.clone();
    let id = right.master_bars[0].bar_ids[0] as u32;
    let bar = right.bars.iter_mut().find(|bar| bar.id == id).expect("bar");
    bar.voices[0].beats[0].dynamic = Some("FF".into());
    let diff = diff(&left, &right);
    let BarChangeKind::Changed {
        ref beats,
        notes_added,
        notes_removed,
    } = diff.bars[0].kind
    else {
        panic!("expected a changed bar");
    };
    assert_eq!(beats, &vec![0]);
    assert_eq!((notes_added, notes_removed), (0, 0));
}

#[test]
fn appended_bars_are_reported_as_added_for_every_track() {
    let left = fixtures::power_chords();
    let mut right = left.clone();
    edits::append(&mut right, &left).expect("append");
    let diff = diff(&left, &right);
    assert_eq!(
        diff.bar_count,
        (left.master_bars.len(), 2 * left.master_bars.len())
    );
    assert!(diff
        .bars
        .iter()
        .all(|change| change.kind == BarChangeKind::Added && change.bar >= left.master_bars.len()));
    assert_eq!(diff.bars.len(), left.master_bars.len() * left.tracks.len());
    let reverse = super::diff(&right, &left);
    assert!(reverse
        .bars
        .iter()
        .all(|change| change.kind == BarChangeKind::Removed));
}

#[test]
fn track_names_and_tunings_are_compared_by_position() {
    let left = fixtures::power_chords();
    let mut right = left.clone();
    right.tracks[0].name = "Rhythm".into();
    right.tracks[0].tuning = fixtures::TUNING_E_STANDARD.to_vec();
    let diff = diff(&left, &right);
    assert!(diff.tracks.contains(&TrackChange::Renamed {
        track: 0,
        from: left.tracks[0].name.clone(),
        to: "Rhythm".into(),
    }));
    assert!(diff.tracks.contains(&TrackChange::Retuned {
        track: 0,
        from: left.tracks[0].tuning.clone(),
        to: fixtures::TUNING_E_STANDARD.to_vec(),
    }));
    let mut more = left.clone();
    more.tracks.push(more.tracks[0].clone());
    assert_eq!(
        super::diff(&left, &more).tracks,
        vec![TrackChange::Added { track: 1 }]
    );
}

#[test]
fn sections_meters_and_tempo_are_reported_per_bar() {
    let left = fixtures::meters_and_sections();
    let mut right = left.clone();
    edits::set_section(&mut right, 0, Some("Verse".into())).expect("section");
    right.master_bars[1].time = (7, 8);
    right.tempo_map.push(TempoChange {
        at_bar: 2,
        bpm: 90.0,
        linear: false,
    });
    let diff = diff(&left, &right);
    assert_eq!(diff.sections.len(), 1);
    assert_eq!(diff.sections[0].bar, 0);
    assert_eq!(diff.sections[0].to.as_deref(), Some("Verse"));
    assert_eq!(
        diff.meters,
        vec![MeterChange {
            bar: 1,
            from: left.master_bars[1].time,
            to: (7, 8)
        }]
    );
    assert!(diff
        .tempo
        .iter()
        .any(|change| change.bar == 2 && change.to == Some(90.0)));
}

#[test]
fn title_and_artist_changes_are_reported() {
    let left = fixtures::power_chords();
    let mut right = left.clone();
    right.title = "New title".into();
    let diff = diff(&left, &right);
    assert_eq!(diff.title, Some((left.title.clone(), "New title".into())));
    assert_eq!(diff.artist, None);
}
