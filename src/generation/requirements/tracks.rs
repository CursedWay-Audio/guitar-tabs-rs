//! Track-level requirements: duplicated tracks and repeated track names.

use std::collections::BTreeMap;

use super::{bar_of, Region, Requirement, Violation, CLONE_PERCENT};
use crate::inspect::{self, TrackKind};
use crate::model::Document;

/// A bar's written content, as the string a comparison can be made on.
fn bar_signature(doc: &Document, bar_index: usize, track_index: usize) -> Option<String> {
    let bar = bar_of(doc, bar_index, track_index)?;
    let mut signature = String::new();
    for voice in &bar.voices {
        for beat in &voice.beats {
            let (num, den) = beat.rhythm.as_fraction();
            signature.push_str(&format!("{num}/{den}:"));
            for note in &beat.notes {
                signature.push_str(&format!(
                    "{:?}.{:?}.{:?};",
                    note.string, note.fret, note.midi
                ));
            }
            signature.push('|');
        }
        signature.push('&');
    }
    Some(signature)
}

pub(super) fn check_track_duplication(doc: &Document, out: &mut Vec<Violation>) {
    let sounding: Vec<usize> = (0..doc.tracks.len())
        .filter(|index| {
            !matches!(
                inspect::classify_track(doc, *index).map(|(kind, _)| kind),
                Some(TrackKind::Empty) | None
            )
        })
        .collect();
    for (position, later) in sounding.iter().enumerate() {
        for earlier in &sounding[..position] {
            let mut compared = 0i64;
            let mut identical = 0i64;
            for bar in 0..doc.master_bars.len() {
                let (Some(left), Some(right)) = (
                    bar_signature(doc, bar, *earlier),
                    bar_signature(doc, bar, *later),
                ) else {
                    continue;
                };
                compared += 1;
                if left == right {
                    identical += 1;
                }
            }
            if compared == 0 {
                continue;
            }
            let percent = identical * 100 / compared;
            if percent > CLONE_PERCENT {
                out.push(Violation {
                    requirement: Requirement::TrackDuplication,
                    region: Region {
                        bar: 0,
                        track: Some(*later),
                        voice: None,
                        beat: None,
                    },
                    detail: percent,
                });
            }
        }
    }
}

pub(super) fn check_track_name_collisions(doc: &Document, out: &mut Vec<Violation>) {
    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    for track in &doc.tracks {
        *counts.entry(track.name.as_str()).or_default() += 1;
    }
    let mut seen: BTreeMap<&str, usize> = BTreeMap::new();
    for (index, track) in doc.tracks.iter().enumerate() {
        let total = counts.get(track.name.as_str()).copied().unwrap_or(1);
        let occurrence = seen.entry(track.name.as_str()).or_default();
        *occurrence += 1;
        if total < 2 || *occurrence == 1 {
            continue;
        }
        let Ok(detail) = i64::try_from(total) else {
            continue;
        };
        out.push(Violation {
            requirement: Requirement::TrackNameCollision,
            region: Region {
                bar: 0,
                track: Some(index),
                voice: None,
                beat: None,
            },
            detail,
        });
    }
}
