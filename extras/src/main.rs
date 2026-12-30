//! Small, deterministic command-line chores for tablature files.
//!
//! Every command prints text for people by default. With `--json` anywhere on
//! the command line it prints one compact JSON document instead, for scripts and
//! agents (pipe it through `jq` to read it).
//! Track and bar numbers are one-based in both forms.

use std::env;
use std::fmt::Debug;
use std::fs;
use std::path::Path;

use guitar_tabs::diff::{BarChangeKind, ScoreDiff, TrackChange};
use guitar_tabs::format::ascii::render_track;
use guitar_tabs::format::gp::Gp;
use guitar_tabs::format::midi;
use guitar_tabs::format::midi_import::{self, Instrument, Options, Source, TrackSpec};
use guitar_tabs::format::WriteFormat;
use guitar_tabs::model::Technique;
use guitar_tabs::pitch::names::{note_name, parse_note_name};
use guitar_tabs::pitch::{OffFretboard, RestringMode};
use guitar_tabs::{edits, load, pitch, Document};
use serde_json::{json, Value};

mod export_midi;
mod harmonize;

type CliResult<T> = Result<T, Box<dyn std::error::Error>>;

/// What a command produced, in both forms; `json` selects the one printed.
struct Report {
    json: bool,
    text: String,
    value: Value,
}

impl Report {
    fn render(&self) -> String {
        if self.json {
            serde_json::to_string(&self.value).expect("a JSON value always serializes")
        } else {
            self.text.clone()
        }
    }
}

fn debug_error<E: Debug>(error: E) -> String {
    format!("{error:?}")
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let json = args.iter().any(|arg| arg == "--json");
    match execute(args) {
        Ok(report) => {
            let output = report.render();
            if !output.is_empty() {
                println!("{output}");
            }
        }
        Err(error) if json => {
            eprintln!("{}", json!({ "error": error.to_string() }));
            std::process::exit(2);
        }
        Err(error) => {
            eprintln!("{error}");
            std::process::exit(2);
        }
    }
}

fn execute(mut args: Vec<String>) -> CliResult<Report> {
    let json = args.iter().any(|arg| arg == "--json");
    args.retain(|arg| arg != "--json");
    let (text, value) = run(&args)?;
    Ok(Report { json, text, value })
}

fn run(args: &[String]) -> CliResult<(String, Value)> {
    let rest = args.get(1..).unwrap_or_default();
    match args.first().map(String::as_str) {
        Some("info") => info(rest),
        Some("tab") => tab(rest),
        Some("diff") => diff(rest),
        Some("transpose") => transpose(rest),
        Some("retune") => retune(rest),
        Some("restring") => restring(rest),
        Some("slice") => slice(rest),
        Some("append") => append(rest),
        Some("section") => section(rest),
        Some("silence") => silence(rest),
        Some("drop-track") => drop_track(rest),
        Some("midi") => midi_export(rest),
        Some("from-midi") => from_midi(rest),
        Some("tempo-map") => tempo_map(rest),
        Some("export-midi") => export_midi::export_midi(rest),
        Some("harmonize") => harmonize::harmonize(rest),
        _ => Err("usage: tabs [--json] <info|tab|diff|transpose|retune|restring|slice|append|section|silence|drop-track|midi|export-midi|harmonize|from-midi|tempo-map> ...".into()),
    }
}

fn score(path: &str) -> CliResult<Document> {
    Ok(load(&fs::read(path)?)?)
}

/// Writes `document` to a new file and reports what was written.
fn output(
    command: &str,
    input: &str,
    path: &str,
    document: &Document,
) -> CliResult<(String, Value)> {
    refuse_overwrite(path)?;
    fs::write(path, <Gp as WriteFormat>::write(document)?)?;
    let value = json!({
        "command": command,
        "input": input,
        "output": path,
        "tracks": document.tracks.len(),
        "bars": document.master_bars.len(),
        "notes": document.note_count(),
    });
    Ok((String::new(), value))
}

fn refuse_overwrite(path: &str) -> CliResult<()> {
    if Path::new(path).exists() {
        return Err(format!("refusing to overwrite {path}").into());
    }
    Ok(())
}

fn number(value: Option<&String>, name: &str) -> CliResult<usize> {
    value
        .ok_or_else(|| format!("missing {name}").into())
        .and_then(|value| Ok(value.parse()?))
}

fn summary(document: &Document) -> Value {
    json!({
        "title": document.title,
        "artist": document.artist,
        "bars": document.master_bars.len(),
        "notes": document.note_count(),
        "tracks": document.tracks.iter().enumerate().map(|(index, track)| json!({
            "number": index + 1,
            "name": track.name,
            "tuning": track.tuning,
        })).collect::<Vec<_>>(),
        "sections": document.master_bars.iter().enumerate().filter_map(|(index, bar)| {
            bar.section.as_ref().map(|label| json!({ "bar": index + 1, "label": label }))
        }).collect::<Vec<_>>(),
    })
}

fn info(args: &[String]) -> CliResult<(String, Value)> {
    if args.len() != 1 {
        return Err("usage: tabs info <file.gp>".into());
    }
    let document = score(&args[0])?;
    let text = format!(
        "title: {}\nartist: {}\ntracks: {}\nbars: {}\nnotes: {}",
        document.title,
        document.artist,
        document.tracks.len(),
        document.master_bars.len(),
        document.note_count()
    );
    let mut value = summary(&document);
    value["file"] = json!(args[0]);
    Ok((text, value))
}

fn tab(args: &[String]) -> CliResult<(String, Value)> {
    if args.is_empty() {
        return Err("usage: tabs tab <file.gp> [--track N] [--start N] [--end N]".into());
    }
    let mut track = 1;
    let mut start = 1;
    let mut end = None;
    let mut index = 1;
    while index < args.len() {
        let value = number(args.get(index + 1), &args[index])?;
        match args[index].as_str() {
            "--track" => track = value,
            "--start" => start = value,
            "--end" => end = Some(value),
            flag => return Err(format!("unknown option {flag}").into()),
        }
        index += 2;
    }
    let document = score(&args[0])?;
    let end = end.unwrap_or(document.master_bars.len());
    let rendered = render_track(&document, track - 1, start - 1, end - 1)?;
    let value =
        json!({ "file": args[0], "track": track, "start": start, "end": end, "tab": rendered });
    Ok((rendered, value))
}

/// Adds one to every `track`, `bar` and `beats` number, turning the library's
/// zero-based positions into the CLI's one-based ones.
fn one_based(value: &mut Value) {
    match value {
        Value::Object(map) => {
            for (key, item) in map.iter_mut() {
                match (key.as_str(), item.as_u64()) {
                    ("track" | "bar", Some(number)) => *item = json!(number + 1),
                    ("beats", _) => {
                        if let Value::Array(beats) = item {
                            for beat in beats.iter_mut() {
                                if let Some(number) = beat.as_u64() {
                                    *beat = json!(number + 1);
                                }
                            }
                        }
                    }
                    _ => one_based(item),
                }
            }
        }
        Value::Array(items) => items.iter_mut().for_each(one_based),
        _ => {}
    }
}

/// Changed bars rendered side by side, at most this many, to keep output short.
const RENDERED_BARS: usize = 12;

fn side_by_side(left: &str, right: &str) -> String {
    let width = left
        .lines()
        .map(|line| line.chars().count())
        .max()
        .unwrap_or(0);
    let (a, b): (Vec<&str>, Vec<&str>) = (left.lines().collect(), right.lines().collect());
    (0..a.len().max(b.len()))
        .map(|index| {
            let l = a.get(index).copied().unwrap_or("");
            let r = b.get(index).copied().unwrap_or("");
            format!("{l:<width$}   {r}").trim_end().to_string()
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn diff_text(left: &Document, right: &Document, changes: &ScoreDiff) -> CliResult<String> {
    if changes.is_empty() {
        return Ok("no differences".into());
    }
    let mut lines = Vec::new();
    if let Some((from, to)) = &changes.title {
        lines.push(format!("title: {from:?} -> {to:?}"));
    }
    if let Some((from, to)) = &changes.artist {
        lines.push(format!("artist: {from:?} -> {to:?}"));
    }
    if changes.bar_count.0 != changes.bar_count.1 {
        lines.push(format!(
            "bars: {} -> {}",
            changes.bar_count.0, changes.bar_count.1
        ));
    }
    for change in &changes.tracks {
        lines.push(match change {
            TrackChange::Added { track } => format!("track {}: added", track + 1),
            TrackChange::Removed { track } => format!("track {}: removed", track + 1),
            TrackChange::Renamed { track, from, to } => {
                format!("track {}: renamed {from:?} -> {to:?}", track + 1)
            }
            TrackChange::Retuned { track, from, to } => {
                format!("track {}: retuned {from:?} -> {to:?}", track + 1)
            }
        });
    }
    for change in &changes.sections {
        lines.push(format!(
            "bar {}: section {:?} -> {:?}",
            change.bar + 1,
            change.from,
            change.to
        ));
    }
    for change in &changes.meters {
        lines.push(format!(
            "bar {}: time {}/{} -> {}/{}",
            change.bar + 1,
            change.from.0,
            change.from.1,
            change.to.0,
            change.to.1
        ));
    }
    for change in &changes.tempo {
        let bpm = |value: Option<f64>| value.map_or("-".to_string(), |bpm| format!("{bpm}"));
        lines.push(format!(
            "bar {}: tempo {} -> {}",
            change.bar + 1,
            bpm(change.from),
            bpm(change.to)
        ));
    }
    for (index, change) in changes.bars.iter().enumerate() {
        let place = format!("track {}, bar {}", change.track + 1, change.bar + 1);
        match &change.kind {
            BarChangeKind::Added => lines.push(format!("{place}: added")),
            BarChangeKind::Removed => lines.push(format!("{place}: removed")),
            BarChangeKind::Changed {
                notes_added,
                notes_removed,
                ..
            } => {
                lines.push(format!(
                    "{place}: changed (+{notes_added} -{notes_removed} notes)"
                ));
                if index < RENDERED_BARS {
                    let render = |doc| render_track(doc, change.track, change.bar, change.bar);
                    lines.push(side_by_side(&render(left)?, &render(right)?));
                }
            }
        }
    }
    if changes.bars.len() > RENDERED_BARS {
        lines.push(format!(
            "({} more changed bars not drawn; use --json for the full list)",
            changes.bars.len() - RENDERED_BARS
        ));
    }
    Ok(lines.join("\n"))
}

fn diff(args: &[String]) -> CliResult<(String, Value)> {
    if args.len() != 2 {
        return Err("usage: tabs diff <left.gp> <right.gp>".into());
    }
    let left = score(&args[0])?;
    let right = score(&args[1])?;
    let changes = guitar_tabs::diff::diff(&left, &right);
    let text = diff_text(&left, &right, &changes)?;
    let mut value = serde_json::to_value(&changes)?;
    one_based(&mut value);
    value["changed"] = json!(changes
        .bars
        .iter()
        .map(|change| json!({ "track": change.track + 1, "bar": change.bar + 1 }))
        .collect::<Vec<_>>());
    value["left"] = json!({ "file": args[0], "tracks": left.tracks.len(), "bars": left.master_bars.len(), "notes": left.note_count() });
    value["right"] = json!({ "file": args[1], "tracks": right.tracks.len(), "bars": right.master_bars.len(), "notes": right.note_count() });
    Ok((text, value))
}

fn transform<F>(command: &str, args: &[String], operation: F) -> CliResult<(String, Value)>
where
    F: FnOnce(&mut Document) -> CliResult<()>,
{
    if args.len() != 3 {
        return Err(format!("usage: tabs {command} <input.gp> <output.gp> <value>").into());
    }
    let mut document = score(&args[0])?;
    operation(&mut document)?;
    output(command, &args[0], &args[1], &document)
}

/// `tabs transpose <input.gp> <output.gp> <semitones> [--retune]`: with
/// `--retune`, a track whose frets cannot follow keeps them and moves its tuning.
fn transpose(args: &[String]) -> CliResult<(String, Value)> {
    let retune = args.iter().any(|arg| arg == "--retune");
    let args: Vec<String> = args
        .iter()
        .filter(|arg| *arg != "--retune")
        .cloned()
        .collect();
    let off = if retune {
        OffFretboard::Retune
    } else {
        OffFretboard::Strict
    };
    let mut retuned = Vec::new();
    let (mut text, mut value) = transform("transpose", &args, |document| {
        let semitones = args[2].parse()?;
        retuned = pitch::transpose_with(document, semitones, off).map_err(|error| {
            let hint = matches!(error, pitch::PitchError::Unplayable { .. }) && !retune;
            let hint = if hint {
                "; pass --retune to retune the track instead"
            } else {
                ""
            };
            format!("{}{hint}", debug_error(error))
        })?;
        Ok(())
    })?;
    if retune {
        let tracks: Vec<usize> = retuned.iter().map(|track| track + 1).collect();
        if !tracks.is_empty() {
            let list = tracks
                .iter()
                .map(usize::to_string)
                .collect::<Vec<_>>()
                .join(", ");
            let noun = if tracks.len() == 1 { "track" } else { "tracks" };
            text = format!("retuned {noun} {list} by {} semitones", args[2]);
        }
        value["retuned"] = json!(tracks);
    }
    Ok((text, value))
}

fn retune(args: &[String]) -> CliResult<(String, Value)> {
    transform("retune", args, |document| {
        let tuning = args[2]
            .split(',')
            .map(str::parse)
            .collect::<Result<Vec<i32>, _>>()?;
        pitch::retune_preserve_pitch(document, 0, &tuning).map_err(debug_error)?;
        Ok(())
    })
}

/// Options of `tabs restring`, parsed from the arguments after the three positionals.
#[derive(Debug, PartialEq, Eq)]
struct RestringOptions {
    track: usize,
    mode: RestringMode,
}

/// Reads `[--track N] [--adapt [--octave-up]]`; `--track` is one-based and defaults to 1.
fn restring_options(flags: &[String]) -> CliResult<RestringOptions> {
    let mut track = 0;
    let (mut adapt, mut octave_up) = (false, false);
    let mut flags = flags.iter();
    while let Some(flag) = flags.next() {
        match flag.as_str() {
            "--track" => {
                track = number(flags.next(), "track")?
                    .checked_sub(1)
                    .ok_or("track numbers start at 1")?
            }
            "--adapt" => adapt = true,
            "--octave-up" => octave_up = true,
            other => return Err(format!("unknown option {other}").into()),
        }
    }
    if octave_up && !adapt {
        return Err("--octave-up needs --adapt".into());
    }
    let mode = if adapt {
        RestringMode::Adapt { octave_up }
    } else {
        RestringMode::Transpose
    };
    Ok(RestringOptions { track, mode })
}

/// `tabs restring <input.gp> <output.gp> <tuning> [--track N] [--adapt [--octave-up]]`: moves a
/// track to a tuning with another string count. By default the shapes are kept; `--adapt` keeps
/// the sounding pitch instead.
fn restring(args: &[String]) -> CliResult<(String, Value)> {
    if args.len() < 3 {
        return Err("usage: tabs restring <input.gp> <output.gp> <tuning> [--track N] [--adapt [--octave-up]]".into());
    }
    let options = restring_options(&args[3..])?;
    let tuning = args[2]
        .split(',')
        .map(str::parse)
        .collect::<Result<Vec<i32>, _>>()?;
    let mut document = score(&args[0])?;
    pitch::restring(&mut document, options.track, &tuning, options.mode).map_err(debug_error)?;
    output("restring", &args[0], &args[1], &document)
}

fn slice(args: &[String]) -> CliResult<(String, Value)> {
    if args.len() != 4 {
        return Err("usage: tabs slice <input.gp> <output.gp> <start> <end>".into());
    }
    let document = score(&args[0])?;
    let sliced = edits::slice(
        &document,
        number(args.get(2), "start")? - 1,
        number(args.get(3), "end")? - 1,
    )
    .map_err(debug_error)?;
    output("slice", &args[0], &args[1], &sliced)
}

fn append(args: &[String]) -> CliResult<(String, Value)> {
    if args.len() != 3 {
        return Err("usage: tabs append <destination.gp> <source.gp> <output.gp>".into());
    }
    let mut destination = score(&args[0])?;
    edits::append(&mut destination, &score(&args[1])?).map_err(debug_error)?;
    output("append", &args[0], &args[2], &destination)
}

fn section(args: &[String]) -> CliResult<(String, Value)> {
    if args.len() != 4 {
        return Err("usage: tabs section <input.gp> <output.gp> <bar> <label>".into());
    }
    let mut document = score(&args[0])?;
    edits::set_section(
        &mut document,
        args[2].parse::<usize>()? - 1,
        Some(args[3].clone()),
    )
    .map_err(debug_error)?;
    output("section", &args[0], &args[1], &document)
}

fn silence(args: &[String]) -> CliResult<(String, Value)> {
    if args.len() != 4 {
        return Err("usage: tabs silence <input.gp> <output.gp> <start> <end>".into());
    }
    let mut document = score(&args[0])?;
    edits::silence(
        &mut document,
        args[2].parse::<usize>()? - 1,
        args[3].parse::<usize>()? - 1,
    )
    .map_err(debug_error)?;
    output("silence", &args[0], &args[1], &document)
}

fn drop_track(args: &[String]) -> CliResult<(String, Value)> {
    if args.len() != 3 {
        return Err("usage: tabs drop-track <input.gp> <output.gp> <track>".into());
    }
    let mut document = score(&args[0])?;
    edits::remove_track(&mut document, args[2].parse::<usize>()? - 1).map_err(debug_error)?;
    output("drop-track", &args[0], &args[1], &document)
}

fn midi_export(args: &[String]) -> CliResult<(String, Value)> {
    if args.len() != 2 {
        return Err("usage: tabs midi <input.gp> <output.mid>".into());
    }
    refuse_overwrite(&args[1])?;
    let bytes = midi::write(&score(&args[0])?);
    fs::write(&args[1], &bytes)?;
    let value =
        json!({ "command": "midi", "input": args[0], "output": args[1], "bytes": bytes.len() });
    Ok((String::new(), value))
}

/// The tempo the MIDI export writes when a score has no tempo map.
const DEFAULT_BPM: f64 = 120.0;

/// Tempo and meter markers in playback order, shaped as the `markers` argument
/// of reaper-mcp-rs `set_tempo_map`: one marker at the first bar and at every
/// bar where the tempo or the time signature changes, placed in quarter notes
/// from the start like the bars of `tabs midi`. `time_seconds` treats a gradual
/// (`linear`) change as a step at its bar, as `set_tempo_map` does (the MIDI
/// export writes it as a ramp).
fn tempo_map(args: &[String]) -> CliResult<(String, Value)> {
    if args.len() != 1 {
        return Err("usage: tabs tempo-map <file.gp>".into());
    }
    let document = score(&args[0])?;
    let (mut quarters, mut seconds) = (0.0, 0.0);
    let mut previous: Option<(f64, (u32, u32))> = None;
    let (mut markers, mut lines) = (Vec::new(), Vec::new());
    for index in guitar_tabs::inspect::playback_order(&document) {
        let master = &document.master_bars[index];
        let bpm = document.tempo_at(index).unwrap_or(DEFAULT_BPM);
        if previous != Some((bpm, master.time)) {
            let linear = document
                .tempo_map
                .iter()
                .any(|change| change.at_bar == index && change.linear);
            let (numerator, denominator) = master.time;
            markers.push(json!({
                "bar": index + 1,
                "quarter_notes": quarters,
                "time_seconds": seconds,
                "bpm": bpm,
                "numerator": numerator,
                "denominator": denominator,
                "linear": linear,
            }));
            let gradual = if linear { " (gradual)" } else { "" };
            lines.push(format!(
                "bar {}: {bpm} BPM{gradual}, {numerator}/{denominator}, quarter note {quarters}, {seconds:.3} s",
                index + 1
            ));
            previous = Some((bpm, master.time));
        }
        let length = f64::from(master.time.0) * 4.0 / f64::from(master.time.1.max(1));
        quarters += length;
        seconds += length * 60.0 / bpm;
    }
    if document.tempo_map.is_empty() {
        lines.push(format!(
            "(the score has no tempo; {DEFAULT_BPM} BPM assumed, as in the MIDI export)"
        ));
    }
    Ok((lines.join("\n"), json!({ "markers": markers })))
}

const FROM_MIDI_USAGE: &str = "usage: tabs from-midi <input.mid> <output.gp> --track [SOURCE=]NAME:guitar|bass|drums[:TUNING] ... [--grid 16[,12]] [--markers markers.json] [--keyswitch PITCH:sustain|palm-mute] ... [--drop-unplayable]
  --keyswitch        MIDI note number that sets a technique on guitar and bass instead of
                     being written, until the next keyswitch; e.g. 24:sustain 25:palm-mute
  --drop-unplayable  drop notes from a chord that cannot be played with one note per
                     string and report track, bar and notes (default: fail)";

fn from_midi(args: &[String]) -> CliResult<(String, Value)> {
    if args.len() < 2 {
        return Err(FROM_MIDI_USAGE.into());
    }
    let mut options = Options::default();
    let mut markers = None;
    let mut drop_unplayable = false;
    let mut index = 2;
    while index < args.len() {
        if args[index] == "--drop-unplayable" {
            drop_unplayable = true;
            index += 1;
            continue;
        }
        let value = args
            .get(index + 1)
            .ok_or_else(|| format!("missing value for {}", args[index]))?;
        match args[index].as_str() {
            "--track" => options.tracks.push(track_spec(value)?),
            "--grid" => {
                options.grids = value
                    .split(',')
                    .map(|grid| grid.trim().parse())
                    .collect::<Result<_, _>>()?
            }
            "--markers" => markers = Some(value),
            "--keyswitch" => {
                let (pitch, technique) = keyswitch(value)?;
                options.keyswitches.insert(pitch, technique);
            }
            flag => return Err(format!("unknown option {flag}\n{FROM_MIDI_USAGE}").into()),
        }
        index += 2;
    }
    if options.tracks.is_empty() {
        return Err(FROM_MIDI_USAGE.into());
    }
    refuse_overwrite(&args[1])?;
    let bytes = fs::read(&args[0])?;
    let (mut document, dropped) = if drop_unplayable {
        midi_import::import_dropping(&bytes, &options)?
    } else {
        (midi_import::import(&bytes, &options)?, Vec::new())
    };
    document.title = Path::new(&args[1])
        .file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
        .unwrap_or_default();
    if let Some(path) = markers {
        add_markers(&mut document, &fs::read_to_string(path)?)?;
    }
    let (_, mut report) = output("from-midi", &args[0], &args[1], &document)?;
    let mut lines = Vec::new();
    let dropped: Vec<Value> = dropped
        .iter()
        .map(|chord| {
            let notes: Vec<String> = chord.notes.iter().map(|&note| note_name(note)).collect();
            lines.push(format!(
                "track {:?}, bar {}: dropped {}",
                chord.track,
                chord.bar,
                notes.join(" ")
            ));
            json!({ "track": chord.track, "bar": chord.bar, "notes": notes })
        })
        .collect();
    if drop_unplayable {
        report["dropped"] = dropped.into();
    }
    Ok((lines.join("\n"), report))
}

/// Parses `PITCH:sustain` or `PITCH:palm-mute`.
fn keyswitch(text: &str) -> CliResult<(u8, Option<Technique>)> {
    let parsed = text.split_once(':').and_then(|(pitch, technique)| {
        let pitch = pitch.trim().parse().ok().filter(|pitch| *pitch < 128)?;
        match technique.trim() {
            "sustain" => Some((pitch, None)),
            "palm-mute" => Some((pitch, Some(Technique::PalmMute))),
            _ => None,
        }
    });
    parsed.ok_or_else(|| {
        format!("keyswitch {text:?}: expected PITCH:sustain or PITCH:palm-mute").into()
    })
}

/// Parses `[SOURCE=]NAME:KIND[:TUNING]`. SOURCE is a one-based MIDI track
/// number or a MIDI track name and defaults to NAME; TUNING is note names,
/// lowest string first.
fn track_spec(text: &str) -> CliResult<TrackSpec> {
    let (source, rest) = text
        .split_once('=')
        .map_or((None, text), |(s, r)| (Some(s), r));
    let fields: Vec<&str> = rest.split(':').map(str::trim).collect();
    let (name, kind, tuning) = match fields[..] {
        [name, kind] => (name, kind, None),
        [name, kind, tuning] => (name, kind, Some(tuning)),
        _ => return Err(format!("track {text:?}: expected [SOURCE=]NAME:KIND[:TUNING]").into()),
    };
    let instrument = match kind {
        "guitar" => Instrument::Guitar,
        "bass" => Instrument::Bass,
        "drums" => Instrument::Drums,
        _ => return Err(format!("track {text:?}: kind must be guitar, bass or drums").into()),
    };
    let tuning = tuning
        .map(|tuning| {
            tuning
                .split(',')
                .map(|note| {
                    parse_note_name(note)
                        .ok_or_else(|| format!("{note:?} is not a note name such as G#1"))
                })
                .collect::<Result<Vec<i32>, String>>()
        })
        .transpose()?
        .unwrap_or_default();
    if instrument != Instrument::Drums && tuning.is_empty() {
        return Err(
            format!("track {text:?}: a {kind} needs a tuning such as E2,A2,D3,G3,B3,E4").into(),
        );
    }
    let source = match source.map(str::trim) {
        None => Source::Name(name.into()),
        Some(number) if number.parse::<usize>().is_ok() => match number.parse::<usize>()? {
            0 => return Err(format!("track {text:?}: MIDI track numbers start at 1").into()),
            number => Source::Index(number - 1),
        },
        Some(source) => Source::Name(source.into()),
    };
    Ok(TrackSpec {
        source,
        name: name.into(),
        instrument,
        tuning,
    })
}

/// Writes `[{"bar": 12, "text": "..."}]` (one-based bars) as section markers;
/// markers on one bar are joined with " / ".
fn add_markers(document: &mut Document, json: &str) -> CliResult<()> {
    let markers: Vec<Value> = serde_json::from_str(json)?;
    let mut by_bar: std::collections::BTreeMap<usize, Vec<String>> = Default::default();
    for marker in markers {
        let bar = marker["bar"].as_u64().filter(|bar| *bar > 0);
        let text = marker["text"].as_str();
        let (Some(bar), Some(text)) = (bar, text) else {
            return Err(
                format!("marker {marker}: expected {{\"bar\": N, \"text\": \"...\"}}").into(),
            );
        };
        by_bar
            .entry(bar as usize)
            .or_default()
            .push(text.to_string());
    }
    let bars = document.master_bars.len();
    for (bar, texts) in by_bar {
        if bar > bars {
            return Err(format!("marker bar {bar} is past the last bar ({bars})").into());
        }
        edits::set_section(document, bar - 1, Some(texts.join(" / "))).map_err(debug_error)?;
    }
    Ok(())
}

#[cfg(test)]
#[path = "main_test.rs"]
mod tests;
