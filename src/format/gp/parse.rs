use super::dom::Element;
use crate::error::{Error, Result};
use crate::model::*;

#[path = "techniques.rs"]
mod techniques;
use techniques::techniques_of;

fn ids(text: &str) -> Vec<i32> {
    text.split_whitespace()
        .filter_map(|s| s.parse().ok())
        .collect()
}
fn num(el: Option<&Element>) -> Option<i32> {
    el.and_then(|e| e.text.trim().parse().ok())
}

fn channel_strip(track: &Element) -> Option<&Element> {
    track
        .child("ChannelStrip")
        .or_else(|| track.child("RSE").and_then(|rse| rse.child("ChannelStrip")))
}

fn channel_value(track: &Element, index: usize) -> Option<f64> {
    channel_strip(track)
        .and_then(|strip| strip.child("Parameters"))
        .and_then(|parameters| {
            parameters
                .text
                .split_whitespace()
                .filter_map(|value| value.parse::<f64>().ok())
                .nth(index)
        })
}

fn channel_flag(track: &Element, name: &str) -> bool {
    channel_strip(track).is_some_and(|strip| strip.child(name).is_some())
}

fn sound_program(sound: &Element) -> Option<i32> {
    sound
        .child("MIDI")
        .and_then(|m| num(m.child("Program")))
        .or_else(|| {
            sound
                .child("GeneralMidi")
                .and_then(|gm| num(gm.child("Program")))
        })
        .or_else(|| num(sound.child("Program")))
}

fn select_initial_sound<'a>(track: &'a Element, sounds: &[&'a Element]) -> Option<&'a Element> {
    if sounds.is_empty() {
        return None;
    }

    // 1. Initial sound selected by the bar-zero Sound automation.
    let mut bar_zero_sound_automations: Vec<&Element> = track
        .child("Automations")
        .into_iter()
        .flat_map(|a| a.children_named("Automation"))
        .chain(track.children_named("Automation"))
        .filter(|a| {
            a.child_text("Type").map(str::trim) == Some("Sound")
                && a.child_text("Bar")
                    .and_then(|b| b.trim().parse::<i32>().ok())
                    == Some(0)
        })
        .collect();

    if !bar_zero_sound_automations.is_empty() {
        bar_zero_sound_automations.sort_by(|a, b| {
            let pos_a = a
                .child_text("Position")
                .and_then(|p| p.trim().parse::<f64>().ok())
                .unwrap_or(0.0);
            let pos_b = b
                .child_text("Position")
                .and_then(|p| p.trim().parse::<f64>().ok())
                .unwrap_or(0.0);
            pos_a.total_cmp(&pos_b)
        });

        for auto in bar_zero_sound_automations {
            if let Some(val) = auto.child_text("Value").map(str::trim) {
                let parts: Vec<&str> = val.split(';').collect();
                if let Some(matched) = sounds.iter().copied().find(|s| {
                    let s_name = s.child_text("Name").map(str::trim);
                    let s_label = s.child_text("Label").map(str::trim);
                    let s_path = s.child_text("Path").map(str::trim);
                    let s_role = s.child_text("Role").map(str::trim);

                    if let (Some(path), Some(name), Some(role)) = (s_path, s_name, s_role) {
                        if val == format!("{path};{name};{role}") {
                            return true;
                        }
                    }
                    if let (Some(path), Some(label), Some(role)) = (s_path, s_label, s_role) {
                        if val == format!("{path};{label};{role}") {
                            return true;
                        }
                    }
                    if parts.len() >= 2 {
                        let name_part = parts[1].trim();
                        if s_name == Some(name_part) || s_label == Some(name_part) {
                            return true;
                        }
                    }
                    s_name == Some(val) || s_label == Some(val)
                }) {
                    return Some(matched);
                }
            }
        }
    }

    // 2. ForcedSound
    if let Some(fs) = track.child_text("ForcedSound").map(str::trim) {
        if let Ok(idx) = fs.parse::<usize>() {
            if let Some(s) = sounds.get(idx) {
                return Some(*s);
            }
        } else if let Some(matched) = sounds.iter().copied().find(|s| {
            s.child_text("Name").map(str::trim) == Some(fs)
                || s.child_text("Label").map(str::trim) == Some(fs)
        }) {
            return Some(matched);
        }
    }

    // 3. First <Sound>
    sounds.first().copied()
}

fn track_program(track: &Element) -> Option<i32> {
    let sounds: Vec<&Element> = track
        .child("Sounds")
        .into_iter()
        .flat_map(|s| s.children_named("Sound"))
        .collect();

    let initial_sound = select_initial_sound(track, &sounds);
    let from_sound = initial_sound.and_then(sound_program);

    from_sound
        .or_else(|| {
            track
                .child("MidiConnection")
                .and_then(|m| num(m.child("Program")))
        })
        .or_else(|| {
            track
                .child("GeneralMidi")
                .and_then(|gm| num(gm.child("Program")))
        })
        .or_else(|| num(track.child("Program")))
}

fn track_channel(track: &Element) -> Option<i32> {
    track
        .child("MidiConnection")
        .and_then(|m| num(m.child("PrimaryChannel")).or_else(|| num(m.child("Channel"))))
        .or_else(|| {
            track
                .child("GeneralMidi")
                .and_then(|g| num(g.child("PrimaryChannel")).or_else(|| num(g.child("Channel"))))
        })
        .or_else(|| num(track.child("PrimaryChannel")))
        .or_else(|| num(track.child("Channel")))
}

/// `<Rhythms><Rhythm id="N">` -- keyed by id, referenced from beats as
/// `<Rhythm ref="N"/>`. Writing the index as element text instead produces a
/// file neither Guitar Pro nor a correct reader can resolve, and every note
/// silently becomes a quarter.
pub(super) fn rhythm_table(root: &Element) -> Vec<(u32, Rhythm)> {
    root.child("Rhythms")
        .into_iter()
        .flat_map(|r| r.children_named("Rhythm"))
        .filter_map(|r| {
            let id: u32 = r.attr("id")?.parse().ok()?;
            let value = super::note_value::parse(r.child_text("NoteValue")?)?;
            let dots = r
                .child("AugmentationDot")
                .and_then(|d| d.attr("count").and_then(|c| c.parse().ok()))
                .unwrap_or(if r.child("AugmentationDot").is_some() {
                    1
                } else {
                    0
                });
            let tuplet = r
                .child("PrimaryTuplet")
                .and_then(|t| Some((t.attr("num")?.parse().ok()?, t.attr("den")?.parse().ok()?)));
            Some((
                id,
                Rhythm {
                    value,
                    dots,
                    tuplet,
                },
            ))
        })
        .collect()
}

/// Articulations of a drum-kit `<InstrumentSet>`, keyed by their position in
/// the flattened `Element`/`Articulation` list -- the index a note's
/// `<InstrumentArticulation>` refers to -- and resolved through each
/// articulation's `<OutputMidiNumber>`.
///
/// Notes on such a staff usually carry no `<Midi>` of their own, so without
/// this table their instrument is unknown.
fn kit_articulations(track: &Element) -> Vec<crate::percussion::PercussionArticulation> {
    let Some(set) = track
        .child("InstrumentSet")
        .filter(|set| set.child_text("Type") == Some("drumKit"))
    else {
        return Vec::new();
    };
    set.child("Elements")
        .into_iter()
        .flat_map(|elements| elements.children_named("Element"))
        .flat_map(|element| element.children_named("Articulations"))
        .flat_map(|articulations| articulations.children_named("Articulation"))
        .enumerate()
        .filter_map(|(index, articulation)| {
            let raw_id = i32::try_from(index).ok()?;
            let midi = num(articulation.child("OutputMidiNumber"))?;
            crate::percussion::articulation(raw_id, midi)
        })
        .collect()
}

/// Parses a GPIF payload into a [`Document`].
pub(crate) fn parse(xml: &str) -> Result<Document> {
    parse_with_limits(xml, super::dom::DEFAULT_XML_LIMITS)
}

/// Parses a GPIF payload with explicit XML resource limits.
pub(crate) fn parse_with_limits(xml: &str, limits: super::dom::XmlLimits) -> Result<Document> {
    let root = super::dom::parse_xml_with_limits(xml, limits)?;
    if root.name != "GPIF" {
        return Err(Error::Malformed("root element is not <GPIF>".into()));
    }
    let score = root.child("Score");
    let source = fingerprint(xml);
    let origin = |id: u32| Some(Origin { source, id });

    let mut doc = Document {
        title: score
            .and_then(|s| s.child_text("Title"))
            .unwrap_or_default()
            .to_string(),
        artist: score
            .and_then(|s| s.child_text("Artist"))
            .unwrap_or_default()
            .to_string(),
        ..Default::default()
    };

    let mut diagrams = Vec::new();
    for (i, t) in root
        .child("Tracks")
        .into_iter()
        .flat_map(|t| t.children_named("Track"))
        .enumerate()
    {
        diagrams.push(super::chords::collection(t));
        let color = t.child_text("Color").and_then(|c| {
            let v = ids(c);
            (v.len() >= 3).then(|| (v[0] as u8, v[1] as u8, v[2] as u8))
        });
        let tuning = t
            .children_named("Staves")
            .flat_map(|s| s.children_named("Staff"))
            .find_map(|s| {
                s.property("Tuning")
                    .and_then(|p| p.child_text("Pitches").map(ids))
            })
            // Guitar Pro 6 keeps the tuning on the track rather than its staff.
            .or_else(|| {
                t.property("Tuning")
                    .and_then(|p| p.child_text("Pitches").map(ids))
            })
            // A drum staff is spelled as zero pitches; the model keeps it empty.
            .filter(|pitches| pitches.iter().any(|pitch| *pitch != 0))
            .unwrap_or_default();
        let generator_metadata = t
            .property("GeneratorMetadata")
            .and_then(|property| property.child_text("Text"))
            .map(serde_json::from_str)
            .transpose()
            .map_err(|_| Error::Malformed("invalid generator metadata".into()))?;
        let capo = t
            .children_named("Staves")
            .flat_map(|s| s.children_named("Staff"))
            .find_map(|s| s.property("CapoFret"))
            .or_else(|| t.property("CapoFret"))
            .and_then(|p| p.child_text("Fret"))
            .and_then(|f| f.trim().parse::<i32>().ok())
            .unwrap_or(0)
            .max(0);
        doc.tracks.push(Track {
            origin: origin(
                t.attr("id")
                    .and_then(|a| a.parse().ok())
                    .unwrap_or(i as u32),
            ),
            id: t
                .attr("id")
                .and_then(|a| a.parse().ok())
                .unwrap_or(i as u32),
            name: t.child_text("Name").unwrap_or_default().to_string(),
            color,
            tuning,
            midi_program: track_program(t),
            midi_channel: track_channel(t),
            pan: channel_value(t, 11),
            volume: channel_value(t, 12),
            mute: channel_flag(t, "Mute"),
            solo: channel_flag(t, "Solo"),
            percussion_articulations: kit_articulations(t),
            generator_metadata,
            capo,
        });
        let lines: Vec<_> = t
            .child("Lyrics")
            .into_iter()
            .flat_map(|lyrics| lyrics.children_named("Line"))
            .map(|line| LyricLine {
                start_bar: line
                    .child_text("Offset")
                    .and_then(|n| n.parse().ok())
                    .unwrap_or(0),
                text: line
                    .child("Text")
                    .map_or_else(String::new, |text| text.text.clone()),
            })
            .collect();
        if lines
            .iter()
            .any(|line| line.start_bar != 0 || !line.text.is_empty())
        {
            let id = doc.tracks[i].id;
            doc.lyrics.entry(id).or_default().lines = lines;
        }
    }

    for (i, m) in root
        .child("MasterBars")
        .into_iter()
        .flat_map(|m| m.children_named("MasterBar"))
        .enumerate()
    {
        let time = match m.child_text("Time") {
            Some(text) => {
                let (numerator, denominator) = text
                    .split_once('/')
                    .ok_or_else(|| Error::Malformed("invalid time signature".into()))?;
                let numerator = numerator
                    .trim()
                    .parse::<u32>()
                    .map_err(|_| Error::Malformed("invalid time numerator".into()))?;
                let denominator = denominator
                    .trim()
                    .parse::<u32>()
                    .map_err(|_| Error::Malformed("invalid time denominator".into()))?;
                if numerator == 0 || denominator == 0 {
                    return Err(Error::Malformed("time signature must be non-zero".into()));
                }
                (numerator, denominator)
            }
            None => (4, 4),
        };
        doc.master_bars.push(MasterBar {
            origin: origin(i as u32),
            index: i,
            time,
            section: m
                .child("Section")
                .and_then(|s| s.child_text("Text"))
                .map(str::to_string),
            double_bar: m.child("DoubleBar").is_some(),
            bar_ids: m.child_text("Bars").map(ids).unwrap_or_default(),
            repeat_start: m
                .child("Repeat")
                .and_then(|r| r.attr("start"))
                .is_some_and(|value| value == "true"),
            repeat_end: m.child("Repeat").and_then(|r| {
                let is_end = r.attr("end") == Some("true");
                is_end.then(|| r.attr("count").and_then(|c| c.parse().ok()).unwrap_or(2))
            }),
            alternate_ending: alternate_endings_of(m),
            direction: m.child_text("Direction").map(str::to_string),
            extended_properties: super::xproperties::read(m),
        });
    }

    // A master bar lists one bar per staff, and a track may own several staves (a piano has
    // two). Keep the first staff of each track, which is what `bar_ids` means, and count the
    // others so a caller can report them.
    let staves: Vec<usize> = root
        .child("Tracks")
        .into_iter()
        .flat_map(|t| t.children_named("Track"))
        .map(|t| {
            t.children_named("Staves")
                .flat_map(|s| s.children_named("Staff"))
                .count()
                .max(1)
        })
        .collect();
    if staves.len() == doc.tracks.len() && staves.iter().any(|&count| count > 1) {
        let firsts: Vec<usize> = staves
            .iter()
            .scan(0, |offset, &count| {
                let first = *offset;
                *offset += count;
                Some(first)
            })
            .collect();
        for master in &mut doc.master_bars {
            master.bar_ids = firsts
                .iter()
                .filter_map(|&first| master.bar_ids.get(first).copied())
                .collect();
        }
        for (track, &count) in doc.tracks.iter().zip(&staves) {
            if count > 1 {
                doc.extra_staves.insert(track.id, (count - 1) as u32);
            }
        }
    }

    let rhythms = rhythm_table(&root);

    doc.key = root
        .child("MasterBars")
        .and_then(|m| m.children_named("MasterBar").next())
        .and_then(super::key::read);
    let (mut automations, _) = super::automations::read(&root)?;
    crate::model::automation::sort(&mut automations, &doc);
    doc.tempo_map = crate::model::tempo_map_of(&automations, doc.master_bars.len());
    doc.automations = automations;

    let beat_els: Vec<&Element> = root
        .child("Beats")
        .into_iter()
        .flat_map(|b| b.children_named("Beat"))
        .collect();
    let note_els: Vec<&Element> = root
        .child("Notes")
        .into_iter()
        .flat_map(|n| n.children_named("Note"))
        .collect();
    let voice_els: Vec<&Element> = root
        .child("Voices")
        .into_iter()
        .flat_map(|v| v.children_named("Voice"))
        .collect();

    // Index by id once. A linear scan per reference is O(n^2) and on an
    // 8000-note score that is the whole parse time.
    fn index(els: &[&Element]) -> std::collections::HashMap<i32, usize> {
        els.iter()
            .enumerate()
            .filter_map(|(i, e)| Some((e.attr("id")?.parse::<i32>().ok()?, i)))
            .collect()
    }
    let beat_ix = index(&beat_els);
    let note_ix = index(&note_els);
    let voice_ix = index(&voice_els);
    let rhythm_ix: std::collections::HashMap<u32, Rhythm> = rhythms.iter().copied().collect();

    let build_note = |id: i32| -> Option<Note> {
        let n = note_els[*note_ix.get(&id)?];
        Some(Note {
            origin: origin(id as u32),
            id: id as u32,
            midi: n.property("Midi").and_then(|p| num(p.child("Number"))),
            string: n
                .property("String")
                .and_then(|p| num(p.child("String")))
                .map(|v| v as u32),
            fret: n.property("Fret").and_then(|p| num(p.child("Fret"))),
            articulation: num(n.child("InstrumentArticulation")),
            techniques: techniques_of(n),
        })
    };
    let build_beat = |id: i32| -> Option<Beat> {
        let b = beat_els[*beat_ix.get(&id)?];
        let r = b.child("Rhythm")?.attr("ref")?.parse::<u32>().ok()?;
        let grace = match b.child_text("GraceNotes") {
            Some("OnBeat") => Some(Technique::Grace { on_beat: true }),
            Some("BeforeBeat") => Some(Technique::Grace { on_beat: false }),
            _ => None,
        };
        let pick_stroke = techniques::pick_stroke_of(b);
        let let_ring = b.child("LetRing").is_some() || b.has_property("LetRing");
        Some(Beat {
            origin: origin(id as u32),
            id: id as u32,
            rhythm: rhythm_ix
                .get(&r)
                .copied()
                .unwrap_or(Rhythm::new(NoteValue::Quarter)),
            notes: b
                .child_text("Notes")
                .map(ids)
                .unwrap_or_default()
                .into_iter()
                .filter_map(build_note)
                .map(|mut note| {
                    if let Some(grace) = grace {
                        note.techniques.push(grace);
                    }
                    if let_ring && !note.techniques.contains(&Technique::LetRing) {
                        note.techniques.push(Technique::LetRing);
                    }
                    if let Some(tremolo) = techniques::tremolo_of(b) {
                        note.techniques.push(tremolo);
                    }
                    for effect in techniques::beat_effects_of(b) {
                        note.techniques.push(Technique::Unsupported(effect));
                    }
                    if pick_stroke.is_none()
                        && (b.child("PickStroke").is_some() || b.has_property("PickStroke"))
                    {
                        note.techniques
                            .push(Technique::Unsupported(UnsupportedTechnique::PickStroke));
                    }
                    note
                })
                .collect(),
            dynamic: b.child_text("Dynamic").map(str::to_string),
            pick_stroke,
            chord_diagram: None,
            extended_properties: super::xproperties::read(b),
        })
    };
    let build_voice = |id: i32| -> Option<Voice> {
        let v = voice_els[*voice_ix.get(&id)?];
        Some(Voice {
            id: id as u32,
            beats: v
                .child_text("Beats")
                .map(ids)
                .unwrap_or_default()
                .into_iter()
                .filter_map(build_beat)
                .collect(),
        })
    };

    for b in root
        .child("Bars")
        .into_iter()
        .flat_map(|b| b.children_named("Bar"))
    {
        doc.bars.push(Bar {
            origin: b.attr("id").and_then(|a| a.parse().ok()).and_then(origin),
            id: b.attr("id").and_then(|a| a.parse().ok()).unwrap_or(0),
            clef: b.child_text("Clef").map(str::to_string),
            voices: b
                .child_text("Voices")
                .map(ids)
                .unwrap_or_default()
                .into_iter()
                .filter(|v| *v >= 0)
                .filter_map(build_voice)
                .collect(),
            extended_properties: super::xproperties::read(b),
        });
    }
    let beat_lyrics: std::collections::HashMap<_, _> = beat_ix
        .iter()
        .filter_map(|(&id, &index)| Some((id as u32, beat_els[index].child("Lyrics")?)))
        .collect();
    if !beat_lyrics.is_empty() {
        let bars: std::collections::HashMap<_, _> =
            doc.bars.iter().map(|bar| (bar.id as i32, bar)).collect();
        for (bar_index, master) in doc.master_bars.iter().enumerate() {
            for (track, bar_id) in doc.tracks.iter().zip(&master.bar_ids) {
                let Some(bar) = bars.get(bar_id) else {
                    continue;
                };
                for (voice_index, voice) in bar.voices.iter().enumerate() {
                    for (beat_index, beat) in voice.beats.iter().enumerate() {
                        if let Some(lyrics) = beat_lyrics.get(&beat.id) {
                            let verses = lyrics
                                .children_named("Line")
                                .map(|line| line.text.clone())
                                .collect();
                            doc.lyrics
                                .entry(track.id)
                                .or_default()
                                .beats
                                .push(((bar_index, voice_index, beat_index), verses));
                        }
                    }
                }
            }
        }
    }
    let chords: std::collections::HashMap<u32, String> = beat_ix
        .iter()
        .filter_map(|(&id, &index)| Some((id as u32, beat_els[index].child_text("Chord")?.into())))
        .collect();
    super::chords::attach(&mut doc, &diagrams, &chords);
    for (track_index, track) in doc.tracks.iter_mut().enumerate() {
        if !track.is_percussion() {
            continue;
        }
        for master in &doc.master_bars {
            let Some(bar_id) = master.bar_ids.get(track_index).copied() else {
                continue;
            };
            let Some(bar) = doc.bars.iter().find(|bar| bar.id == bar_id as u32) else {
                continue;
            };
            for note in bar
                .voices
                .iter()
                .flat_map(|voice| voice.beats.iter())
                .flat_map(|beat| beat.notes.iter())
            {
                let (Some(raw_id), Some(midi)) = (note.articulation, note.midi) else {
                    continue;
                };
                if !track
                    .percussion_articulations
                    .iter()
                    .any(|mapping| mapping.raw_id == raw_id)
                {
                    if let Some(mapping) = crate::percussion::articulation(raw_id, midi) {
                        track.percussion_articulations.push(mapping);
                    }
                }
            }
        }
    }
    Ok(doc)
}

/// The identity of a score, which the origins of its nodes carry.
pub(super) fn fingerprint(xml: &str) -> u64 {
    use sha2::{Digest, Sha256};
    let digest = Sha256::digest(xml.as_bytes());
    let mut first = [0; 8];
    first.copy_from_slice(&digest[..8]);
    u64::from_be_bytes(first)
}

/// The alternate-ending passes of a master bar as a mask (pass 1 is bit zero). Guitar Pro 7 and 8
/// write `<AlternateEndings>1 2</AlternateEndings>`, pass numbers separated by spaces; the older
/// `<Alternative mask="3"/>` spelling this crate used to write is read too.
fn alternate_endings_of(master: &Element) -> u32 {
    if let Some(text) = master.child_text("AlternateEndings") {
        return text
            .split_whitespace()
            .filter_map(|pass| pass.parse::<u32>().ok())
            .filter(|pass| (1..=32).contains(pass))
            .fold(0, |mask, pass| mask | (1 << (pass - 1)));
    }
    master
        .child("Alternative")
        .and_then(|a| a.attr("mask").and_then(|v| v.parse().ok()))
        .unwrap_or(0)
}

#[cfg(test)]
#[path = "parse_test.rs"]
mod tests;
