//! Bars and tracks that the drum and bass workflows write into a document.

use crate::edits;
use crate::error::{Error, Result};
use crate::model::{Bar, Beat, Document, Note, NoteValue, Rhythm, Track, Voice};

use super::drums::DrumHit;
use super::rhythm::{BassFretPosition, BassHit};

pub(super) fn build_drum_bar(steps: u32, hits: &[DrumHit]) -> Bar {
    let mut notes = vec![Vec::new(); steps as usize];
    for hit in hits {
        if let Some(slot) = notes.get_mut(hit.step as usize) {
            slot.push(Note {
                origin: None,
                id: 0,
                midi: Some(i32::from(hit.midi)),
                string: None,
                fret: None,
                articulation: Some(i32::from(hit.midi)),
                techniques: Vec::new(),
            });
        }
    }
    build_bar(notes)
}

pub(super) fn build_bass_bar(
    steps: u32,
    hits: &[BassHit],
    positions: &[BassFretPosition],
) -> Result<Bar> {
    if hits.len() != positions.len() {
        return Err(Error::Malformed(
            "bass position count does not match generated events".into(),
        ));
    }
    let mut beats = Vec::new();
    let mut cursor = 0;
    for (index, (hit, position)) in hits.iter().zip(positions).enumerate() {
        if hit.step < cursor || hit.step >= steps {
            return Err(Error::Malformed("bass event steps are out of order".into()));
        }
        append_rest_beats(&mut beats, hit.step - cursor);
        let next_step = hits.get(index + 1).map(|next| next.step).unwrap_or(steps);
        let duration = hit
            .duration_steps
            .max(1)
            .min(next_step.saturating_sub(hit.step).max(1))
            .min(steps - hit.step);
        let chunks = rhythm_chunks(duration);
        for (chunk_index, rhythm) in chunks.iter().copied().enumerate() {
            let mut techniques = Vec::new();
            if chunk_index > 0 {
                techniques.push(crate::model::Technique::TieDestination);
            }
            if chunk_index + 1 < chunks.len() {
                techniques.push(crate::model::Technique::TieOrigin);
            }
            beats.push(Beat {
                origin: None,
                extended_properties: Vec::new(),
                id: 0,
                rhythm,
                notes: vec![Note {
                    origin: None,
                    id: 0,
                    midi: Some(i32::from(hit.midi)),
                    string: Some(position.string),
                    fret: Some(i32::try_from(position.fret).map_err(|_| {
                        Error::Malformed("optimized bass fret exceeds model range".into())
                    })?),
                    articulation: None,
                    techniques,
                }],
                dynamic: (chunk_index == 0 && hit.accent).then(|| "F".to_string()),
                pick_stroke: None,
                chord_diagram: None,
            });
        }
        cursor = hit.step.saturating_add(duration);
    }
    if cursor < steps {
        append_rest_beats(&mut beats, steps - cursor);
    }
    Ok(Bar {
        origin: None,
        extended_properties: Vec::new(),
        id: 0,
        clef: Some("F4".into()),
        voices: vec![Voice { id: 0, beats }],
    })
}

fn append_rest_beats(beats: &mut Vec<Beat>, steps: u32) {
    beats.extend(rhythm_chunks(steps).into_iter().map(|rhythm| Beat {
        origin: None,
        extended_properties: Vec::new(),
        id: 0,
        rhythm,
        notes: Vec::new(),
        dynamic: None,
        pick_stroke: None,
        chord_diagram: None,
    }));
}

fn rhythm_chunks(mut steps: u32) -> Vec<Rhythm> {
    let choices = [
        (28, NoteValue::Whole, 2),
        (24, NoteValue::Whole, 1),
        (16, NoteValue::Whole, 0),
        (14, NoteValue::Half, 2),
        (12, NoteValue::Half, 1),
        (8, NoteValue::Half, 0),
        (7, NoteValue::Quarter, 2),
        (6, NoteValue::Quarter, 1),
        (4, NoteValue::Quarter, 0),
        (3, NoteValue::Eighth, 1),
        (2, NoteValue::Eighth, 0),
        (1, NoteValue::Sixteenth, 0),
    ];
    let mut result = Vec::new();
    while steps > 0 {
        let mut selected = (1, NoteValue::Sixteenth, 0);
        for choice in choices {
            if choice.0 <= steps {
                selected = choice;
                break;
            }
        }
        let (duration, value, dots) = selected;
        result.push(Rhythm {
            value,
            dots,
            tuplet: None,
        });
        steps -= duration;
    }
    result
}

fn build_bar(notes: Vec<Vec<Note>>) -> Bar {
    Bar {
        origin: None,
        extended_properties: Vec::new(),
        id: 0,
        clef: Some("Neutral".into()),
        voices: vec![Voice {
            id: 0,
            beats: notes
                .into_iter()
                .map(|notes| Beat {
                    origin: None,
                    extended_properties: Vec::new(),
                    id: 0,
                    rhythm: Rhythm::new(NoteValue::Sixteenth),
                    notes,
                    dynamic: None,
                    pick_stroke: None,
                    chord_diagram: None,
                })
                .collect(),
        }],
    }
}

pub(super) fn append_track(doc: &mut Document, track: Track, mut bars: Vec<Bar>) -> Result<usize> {
    let track_index = edits::create_track(doc, track);
    let mut next_bar_id = doc
        .bars
        .iter()
        .map(|bar| bar.id)
        .max()
        .unwrap_or(0)
        .saturating_add(1);
    let mut next_note_id = doc
        .bars
        .iter()
        .flat_map(|bar| bar.voices.iter())
        .flat_map(|voice| voice.beats.iter())
        .flat_map(|beat| beat.notes.iter())
        .map(|note| note.id)
        .max()
        .unwrap_or(0)
        .saturating_add(1);
    let mut next_voice_id = doc
        .bars
        .iter()
        .flat_map(|bar| bar.voices.iter())
        .map(|voice| voice.id)
        .max()
        .unwrap_or(0)
        .saturating_add(1);
    let mut next_beat_id = doc
        .bars
        .iter()
        .flat_map(|bar| bar.voices.iter())
        .flat_map(|voice| voice.beats.iter())
        .map(|beat| beat.id)
        .max()
        .unwrap_or(0)
        .saturating_add(1);
    for (bar_index, bar) in bars.iter_mut().enumerate() {
        bar.id = next_bar_id;
        next_bar_id = next_bar_id.saturating_add(1);
        for voice in &mut bar.voices {
            voice.id = next_voice_id;
            next_voice_id = next_voice_id.saturating_add(1);
            for beat in &mut voice.beats {
                beat.id = next_beat_id;
                next_beat_id = next_beat_id.saturating_add(1);
                for note in &mut beat.notes {
                    note.id = next_note_id;
                    next_note_id = next_note_id.saturating_add(1);
                }
            }
        }
        let Some(master) = doc.master_bars.get_mut(bar_index) else {
            return Err(Error::Malformed(
                "generated bar count does not match score".into(),
            ));
        };
        let Some(reference) = master.bar_ids.get_mut(track_index) else {
            return Err(Error::Malformed(
                "generated track bar reference is missing".into(),
            ));
        };
        *reference = i32::try_from(bar.id)
            .map_err(|_| Error::Malformed("generated bar id exceeds format range".into()))?;
    }
    doc.bars.extend(bars);
    Ok(track_index)
}

#[cfg(test)]
#[path = "workflow_bars_test.rs"]
mod tests;
