//! Adds a harmony track: `harmonize <in.gp> <out.gp> <source_track> [steps]`.
//! Steps are diatonic scale degrees (2 = third up, -2 = third down).

use std::{env, fs};

use guitar_tabs::facade::{
    file,
    generation::{self, HarmonyConfig, HarmonyType},
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let a: Vec<String> = env::args().skip(1).collect();
    if a.len() < 3 {
        return Err("usage: harmonize <in.gp> <out.gp> <source_track> [steps]".into());
    }
    let mut document = file::read(&fs::read(&a[0])?)?;
    let source: usize = a[2].parse()?;
    let steps: i32 = a.get(3).map_or(Ok(2), |s| s.parse())?;
    let tuning = document
        .tracks
        .get(source)
        .ok_or("no such track")?
        .tuning
        .clone();
    let mut config = HarmonyConfig::diatonic_third(source, 1);
    config.harmony = HarmonyType::Diatonic { steps };
    config.tuning = tuning;
    config.track_name = format!("Harmony {steps:+}");
    let result = generation::generate_harmony(&mut document, config)?;
    eprintln!("{result:?}");
    fs::write(&a[1], file::write(&document)?)?;
    Ok(())
}
