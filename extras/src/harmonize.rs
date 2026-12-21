//! `tabs harmonize`: adds a harmony track derived from one pitched track.
//!
//! A thin layer over [`guitar_tabs::facade::generation::generate_harmony`]: the
//! new track uses the source track's tuning and the library's playability
//! limits, and is written with the score to a new file.

use super::*;
use guitar_tabs::facade::generation::{
    generate_harmony, HarmonyConfig, HarmonyDiagnostics, HarmonyType,
};

const USAGE: &str = "usage: tabs harmonize <input> <output.gp> <track> [--steps N | --semitones N] [--seed N] [--name NAME]";

/// The seed that resolves equally playable positions when `--seed` is absent.
pub(crate) const DEFAULT_SEED: u64 = 1;

/// Diatonic steps when neither `--steps` nor `--semitones` is given: a third up.
const DEFAULT_STEPS: i32 = 2;

pub(crate) fn harmonize(args: &[String]) -> CliResult<(String, Value)> {
    if args.len() < 3 {
        return Err(USAGE.into());
    }
    let source = number(args.get(2), "track")?;
    if source == 0 {
        return Err("track numbers start at 1".into());
    }
    let (mut steps, mut semitones, mut seed, mut name) = (None, None, DEFAULT_SEED, None);
    let mut index = 3;
    while index < args.len() {
        let value = args
            .get(index + 1)
            .ok_or_else(|| format!("missing value for {}\n{USAGE}", args[index]))?;
        match args[index].as_str() {
            "--steps" => steps = Some(value.parse::<i32>()?),
            "--semitones" => semitones = Some(value.parse::<i32>()?),
            "--seed" => seed = value.parse()?,
            "--name" => name = Some(value.clone()),
            flag => return Err(format!("unknown option {flag}\n{USAGE}").into()),
        }
        index += 2;
    }
    let harmony = match (steps, semitones) {
        (Some(_), Some(_)) => return Err("give either --steps or --semitones, not both".into()),
        (_, Some(semitones)) => HarmonyType::Parallel { semitones },
        (steps, None) => HarmonyType::Diatonic {
            steps: steps.unwrap_or(DEFAULT_STEPS),
        },
    };
    refuse_overwrite(&args[1])?;
    let mut document = score(&args[0])?;
    let count = document.tracks.len();
    let track = document
        .tracks
        .get(source - 1)
        .ok_or_else(|| format!("no track {source}; the score has {count} tracks"))?;
    if track.is_percussion() {
        return Err(format!(
            "track {source} ({:?}) is percussion; harmonize a pitched track",
            track.name
        )
        .into());
    }
    let name = name.unwrap_or_else(|| match harmony {
        HarmonyType::Diatonic { steps } => format!("Harmony {steps:+}"),
        HarmonyType::Parallel { semitones } => format!("Harmony {semitones:+} semitones"),
    });
    let mut config = HarmonyConfig::diatonic_third(source - 1, seed);
    config.harmony = harmony;
    config.tuning = track.tuning.clone();
    config.track_name = name.clone();
    let added = generate_harmony(&mut document, config)?;
    let (_, mut value) = output("harmonize", &args[0], &args[1], &document)?;
    let warnings = warnings(&added.diagnostics);
    let diagnostics = &added.diagnostics;
    value["source"] = json!(source);
    value["track"] = json!(added.track_index + 1);
    value["name"] = json!(name);
    value["harmony_notes"] = json!(added.note_count);
    value["diagnostics"] = json!({
        "unplayable_notes": diagnostics.unplayable_notes,
        "voice_leading_rejections": diagnostics.voice_leading_rejections,
        "voice_leading_rejected_notes": diagnostics.voice_leading_rejected_notes,
    });
    value["warnings"] = json!(warnings);
    let mut lines = vec![format!(
        "added track {} {name:?} from track {source}: {} notes",
        added.track_index + 1,
        added.note_count
    )];
    lines.extend(warnings.iter().map(|warning| format!("warning: {warning}")));
    Ok((lines.join("\n"), value))
}

/// One line for each kind of source note the harmony left out.
pub(crate) fn warnings(diagnostics: &HarmonyDiagnostics) -> Vec<String> {
    let mut warnings = Vec::new();
    if diagnostics.unplayable_notes > 0 {
        warnings.push(format!(
            "{} source notes have no playable harmony on this tuning and were left out",
            diagnostics.unplayable_notes
        ));
    }
    if diagnostics.voice_leading_rejected_notes > 0 {
        warnings.push(format!(
            "{} source notes were left out because every playable harmony leapt too far from the previous one",
            diagnostics.voice_leading_rejected_notes
        ));
    }
    warnings
}

#[cfg(test)]
#[path = "harmonize_test.rs"]
mod tests;
