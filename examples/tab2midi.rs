//! Tab to MIDI for DAW import: `tab2midi <in.gp> <out_dir> [--transpose N]`.
//!
//! Writes `<out_dir>/all.mid` plus one `NN_<track>.mid` per track, and prints a JSON
//! summary (tempo, tuning, program, channel per track) on stdout.

use std::{collections::HashSet, env, fs, path::PathBuf, process};

use guitar_tabs::{edits, facade::file, model::Document};

fn main() {
    if let Err(error) = run() {
        eprintln!("tab2midi: {error}");
        process::exit(1);
    }
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = env::args().skip(1);
    let input = args
        .next()
        .ok_or("usage: tab2midi <in.gp> <out_dir> [--transpose N]")?;
    let out_dir = PathBuf::from(args.next().ok_or("missing <out_dir>")?);
    let mut semitones = 0i32;
    while let Some(flag) = args.next() {
        match flag.as_str() {
            "--transpose" => semitones = args.next().ok_or("--transpose needs N")?.parse()?,
            other => return Err(format!("unknown argument {other}").into()),
        }
    }

    let mut document = file::read(&fs::read(&input)?)?;
    if semitones != 0 {
        shift_midi_pitch(&mut document, semitones);
    }
    fs::create_dir_all(&out_dir)?;
    fs::write(
        out_dir.join("all.mid"),
        guitar_tabs::facade::export_midi(&document)?,
    )?;

    let mut tracks = Vec::new();
    for (index, track) in document.tracks.iter().enumerate() {
        let mut single = document.clone();
        for other in (0..document.tracks.len()).rev().filter(|&i| i != index) {
            edits::remove_track(&mut single, other).map_err(|e| format!("remove_track: {e:?}"))?;
        }
        let name: String = track
            .name
            .chars()
            .map(|c| if c.is_alphanumeric() { c } else { '_' })
            .collect();
        let path = out_dir.join(format!("{index:02}_{name}.mid"));
        fs::write(&path, guitar_tabs::facade::export_midi(&single)?)?;
        tracks.push(serde_json::json!({
            "index": index,
            "name": track.name,
            "file": path.file_name().and_then(|n| n.to_str()),
            "tuning": track.tuning,
            "midi_program": track.midi_program,
            "midi_channel": track.midi_channel,
        }));
    }
    let summary = serde_json::json!({
        "title": document.title,
        "transpose": semitones,
        "bars": document.master_bars.len(),
        "tempo": document.tempo_map.first().map(|t| format!("{t:?}")),
        "tracks": tracks,
    });
    println!("{}", serde_json::to_string_pretty(&summary)?);
    Ok(())
}

/// Shifts the sounding MIDI pitch of every pitched track. Unlike `pitch::transpose`
/// it ignores fret limits, because the target is a synth, not a fretboard.
fn shift_midi_pitch(document: &mut Document, semitones: i32) {
    let pitched: Vec<bool> = document
        .tracks
        .iter()
        .map(|track| track.midi_channel != Some(9))
        .collect();
    let ids: HashSet<u32> = document
        .master_bars
        .iter()
        .flat_map(|master| {
            master
                .bar_ids
                .iter()
                .enumerate()
                .filter(|(track, id)| pitched[*track] && **id >= 0)
                .map(|(_, id)| *id as u32)
                .collect::<Vec<_>>()
        })
        .collect();
    for bar in document.bars.iter_mut().filter(|bar| ids.contains(&bar.id)) {
        for note in bar
            .voices
            .iter_mut()
            .flat_map(|voice| voice.beats.iter_mut())
            .flat_map(|beat| beat.notes.iter_mut())
        {
            note.midi = note.midi.map(|midi| (midi + semitones).clamp(0, 127));
        }
    }
}
