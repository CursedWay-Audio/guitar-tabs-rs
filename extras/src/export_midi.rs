//! `tabs export-midi`: the whole score and one MIDI file per track, for a DAW.
//!
//! Writes `all.mid` and `NN_<track>.mid` (one-based `NN`, the track name with
//! anything but letters and digits replaced by `_`) into an output directory,
//! through the facade's MIDI export. `--transpose N` shifts the sounding pitch
//! of every pitched track by `N` semitones and leaves the tablature and the drum
//! keys alone: the target is a synth, not a fretboard, so no fret limit applies.

use super::*;
use guitar_tabs::facade;
use std::collections::HashSet;

const USAGE: &str = "usage: tabs export-midi <input> <out_dir> [--transpose N]";

pub(crate) fn export_midi(args: &[String]) -> CliResult<(String, Value)> {
    if args.len() < 2 {
        return Err(USAGE.into());
    }
    let mut semitones = 0i32;
    let mut index = 2;
    while index < args.len() {
        let value = args
            .get(index + 1)
            .ok_or_else(|| format!("missing value for {}\n{USAGE}", args[index]))?;
        match args[index].as_str() {
            "--transpose" => {
                semitones = value.parse().map_err(|_| {
                    format!("--transpose needs a whole number of semitones, not {value:?}")
                })?
            }
            flag => return Err(format!("unknown option {flag}\n{USAGE}").into()),
        }
        index += 2;
    }
    let (input, dir) = (&args[0], &args[1]);
    let mut document = score(input)?;
    let mut warnings = if semitones == 0 {
        Vec::new()
    } else {
        shift_sounding_pitch(&mut document, semitones)
    };
    let path = |name: &str| Path::new(dir).join(name).to_string_lossy().into_owned();
    let all = path("all.mid");
    let files: Vec<String> = document
        .tracks
        .iter()
        .enumerate()
        .map(|(index, track)| path(&format!("{}.mid", file_stem(index, &track.name))))
        .collect();
    for file in std::iter::once(&all).chain(&files) {
        refuse_overwrite(file)?;
    }

    // Build every file before writing any, so a failed export leaves nothing behind.
    let mut written = vec![(all.clone(), facade::export_midi(&document)?)];
    let mut lines = vec![format!(
        "{all}: {} tracks, {} notes",
        document.tracks.len(),
        document.note_count()
    )];
    let mut tracks = Vec::new();
    for (index, (track, file)) in document.tracks.iter().zip(&files).enumerate() {
        let single = only_track(&document, index)?;
        let notes = single.note_count();
        if notes == 0 {
            warnings.push(format!(
                "track {} ({:?}) has no notes",
                index + 1,
                track.name
            ));
        }
        written.push((file.clone(), facade::export_midi(&single)?));
        lines.push(format!(
            "{file}: track {} {:?}, {notes} notes",
            index + 1,
            track.name
        ));
        tracks.push(json!({
            "number": index + 1,
            "name": track.name,
            "file": file,
            "notes": notes,
            "percussion": track.is_percussion(),
            "tuning": track.tuning,
            "midi_program": track.midi_program,
            "midi_channel": track.midi_channel,
        }));
    }
    fs::create_dir_all(dir)?;
    for (file, bytes) in &written {
        fs::write(file, bytes)?;
    }
    lines.extend(warnings.iter().map(|warning| format!("warning: {warning}")));
    let value = json!({
        "command": "export-midi",
        "input": input,
        "output": dir,
        "transpose": semitones,
        "files": written.iter().map(|(file, _)| file).collect::<Vec<_>>(),
        "tracks": tracks,
        "warnings": warnings,
    });
    Ok((lines.join("\n"), value))
}

/// `NN_<name>`: the one-based track number and the name with anything but
/// letters and digits replaced by `_` (`track` for an unnamed track).
pub(crate) fn file_stem(index: usize, name: &str) -> String {
    let name: String = name
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { '_' })
        .collect();
    let name = if name.is_empty() { "track" } else { &name };
    format!("{:02}_{name}", index + 1)
}

/// The score with every track but `index` removed.
fn only_track(document: &Document, index: usize) -> CliResult<Document> {
    let mut single = document.clone();
    for other in (0..document.tracks.len()).rev().filter(|&i| i != index) {
        edits::remove_track(&mut single, other).map_err(debug_error)?;
    }
    Ok(single)
}

/// Shifts the sounding MIDI pitch of every pitched track by `semitones`,
/// clamping to the MIDI range, and returns a warning for each percussion track
/// left alone and each track with notes pushed to the edge of the range.
fn shift_sounding_pitch(document: &mut Document, semitones: i32) -> Vec<String> {
    let mut warnings = Vec::new();
    for (index, track) in document.tracks.iter().enumerate() {
        let name = &track.name;
        if track.is_percussion() {
            warnings.push(format!(
                "track {} ({name:?}) is percussion; its drum keys were not transposed",
                index + 1
            ));
            continue;
        }
        let ids: HashSet<u32> = document
            .master_bars
            .iter()
            .filter_map(|master| master.bar_ids.get(index))
            .filter_map(|id| u32::try_from(*id).ok())
            .collect();
        let mut clamped = 0;
        for note in document
            .bars
            .iter_mut()
            .filter(|bar| ids.contains(&bar.id))
            .flat_map(|bar| bar.voices.iter_mut())
            .flat_map(|voice| voice.beats.iter_mut())
            .flat_map(|beat| beat.notes.iter_mut())
        {
            if let Some(midi) = note.midi {
                let shifted = midi.saturating_add(semitones);
                clamped += usize::from(!(0..=127).contains(&shifted));
                note.midi = Some(shifted.clamp(0, 127));
            }
        }
        if clamped > 0 {
            warnings.push(format!(
                "track {} ({name:?}): {clamped} notes fell outside the MIDI range 0-127 and were clamped",
                index + 1
            ));
        }
    }
    warnings
}

#[cfg(test)]
#[path = "export_midi_test.rs"]
mod tests;
