//! GPIF `<Automation>` entries: reading, writing and patching in place.
//!
//! The score's automations sit in `<MasterTrack><Automations>`; a track's
//! mixer ones (`DSPParam_*`) in its `<ChannelStrip><Automations>` and the rest
//! in the track's own `<Automations>`. A track's bar-zero sound and hidden
//! bar-zero mixer values are its starting state, not automations.
//!
//! A tempo is `<Value>bpm unit</Value>`, where `unit` names the beat the number
//! counts: 1 eighth, 2 quarter, 3 dotted quarter, 4 half, 5 dotted half.

use super::dom::Element;
use super::xml::{cdata, esc};
use crate::error::{Error, Result};
use crate::model::{Automation, AutomationValue, BeatUnit, Document};

const PAN: &str = "DSPParam_11";
const VOLUME: &str = "DSPParam_12";

const UNITS: [BeatUnit; 5] = [
    BeatUnit::Eighth,
    BeatUnit::Quarter,
    BeatUnit::DottedQuarter,
    BeatUnit::Half,
    BeatUnit::DottedHalf,
];

/// GP8 spells the kind as a child element, GP7 as an attribute.
fn kind(element: &Element) -> Option<&str> {
    element.child_text("Type").or(element.attr("type"))
}

fn tempo_bar(element: &Element) -> Result<Option<usize>> {
    let Some(bar) = element.child_text("Bar") else {
        return Ok(None);
    };
    bar.parse()
        .map(Some)
        .map_err(|_| Error::Malformed(format!("tempo bar {bar:?} is not an index")))
}

/// Quarter-note BPM and unit, tolerating both spellings: GP8's
/// `<Value>105 2</Value>` and the older `<Value><TempoValue>105</TempoValue></Value>`.
fn tempo_value(element: &Element) -> Result<Option<AutomationValue>> {
    let Some(value) = element.child("Value") else {
        return Ok(None);
    };
    let text = value.child_text("TempoValue").unwrap_or(value.text.trim());
    let mut tokens = text.split_whitespace();
    let Some(bpm) = tokens.next() else {
        return Ok(None);
    };
    let bpm: f64 = bpm
        .parse()
        .map_err(|_| Error::Malformed(format!("tempo value {bpm:?} is not a number")))?;
    let unit = match tokens.next() {
        None => BeatUnit::Quarter,
        Some(unit) => unit
            .parse::<usize>()
            .ok()
            .and_then(|n| UNITS.get(n.checked_sub(1)?).copied())
            .ok_or_else(|| {
                Error::Malformed(format!("tempo reference unit {unit:?} is not one of 1..=5"))
            })?,
    };
    Ok(Some(AutomationValue::Tempo {
        bpm: bpm * unit.quarters(),
        unit,
    }))
}

fn other_value(kind: &str, element: &Element) -> Option<AutomationValue> {
    let value = element.child("Value");
    let text = value.map_or("", |v| v.text.trim());
    let number = || text.parse::<f64>().ok().filter(|n| n.is_finite());
    let mut fields = Vec::new();
    for child in value.into_iter().flat_map(|v| &v.children) {
        if !child.children.is_empty() || !child.attrs.is_empty() {
            return None;
        }
        fields.push((child.name.clone(), child.text.clone()));
    }
    Some(match kind {
        VOLUME if fields.is_empty() && number().is_some() => AutomationValue::Volume(number()?),
        PAN if fields.is_empty() && number().is_some() => AutomationValue::Pan(number()?),
        "Sound" if fields.is_empty() => AutomationValue::Sound(text.to_string()),
        VOLUME | PAN | "Sound" => return None,
        _ => AutomationValue::Other {
            kind: kind.to_string(),
            value: text.to_string(),
            fields,
        },
    })
}

/// What one `<Automation>` element is to the model.
enum Entry {
    Model(Automation),
    /// A track's starting state, which the track itself holds.
    Initial,
    /// Something the model cannot hold.
    Dropped,
}

fn entry(element: &Element, track: Option<u32>) -> Result<Entry> {
    let Some(kind) = kind(element) else {
        return Ok(Entry::Dropped);
    };
    let tempo = kind == "Tempo" && track.is_none();
    let bar = if tempo {
        tempo_bar(element)?
    } else {
        element.child_text("Bar").and_then(|bar| bar.parse().ok())
    };
    let Some(bar) = bar else {
        return Ok(Entry::Dropped);
    };
    let value = if tempo {
        tempo_value(element)?
    } else if kind == "Tempo" {
        None
    } else {
        other_value(kind, element)
    };
    let Some(value) = value else {
        return Ok(Entry::Dropped);
    };
    let position = match element.child_text("Position") {
        None => 0.0,
        Some(text) => match text.parse::<f64>() {
            Ok(p) if p >= 0.0 && p.is_finite() && (!tempo || p <= 1.0) => p,
            _ if tempo => {
                return Err(Error::Malformed(format!(
                    "tempo position {text:?} is not a fraction of the bar"
                )))
            }
            _ => return Ok(Entry::Dropped),
        },
    };
    let visible = element.child_text("Visible") != Some("false");
    if track.is_some() && bar == 0 && position == 0.0 {
        let mixer = kind.starts_with("DSPParam_") && !visible;
        if mixer || kind == "Sound" {
            return Ok(Entry::Initial);
        }
    }
    Ok(Entry::Model(Automation {
        track,
        bar,
        position,
        linear: element.child_text("Linear") == Some("true"),
        visible,
        label: element
            .child("Text")
            .map(|text| text.text.clone())
            .filter(|text| !text.is_empty()),
        value,
    }))
}

/// Every `<Automation>` of a `<Track>`, wherever it sits.
fn of_track(track: &Element) -> impl Iterator<Item = &Element> {
    let strip = track
        .child("ChannelStrip")
        .or_else(|| track.child("RSE").and_then(|rse| rse.child("ChannelStrip")));
    [Some(track), strip]
        .into_iter()
        .flatten()
        .filter_map(|owner| owner.child("Automations"))
        .flat_map(|list| list.children_named("Automation"))
        .chain(track.children_named("Automation"))
}

/// The automations of a score and how many the model cannot hold.
pub(super) fn read(root: &Element) -> Result<(Vec<Automation>, usize)> {
    let master = root
        .child("MasterTrack")
        .and_then(|master| master.child("Automations"))
        .into_iter()
        .flat_map(|list| list.children_named("Automation"))
        .map(|element| (None, element));
    let tracks = root
        .child("Tracks")
        .into_iter()
        .flat_map(|tracks| tracks.children_named("Track"))
        .enumerate()
        .flat_map(|(index, track)| {
            // The same id the track reader assigns.
            let id = track
                .attr("id")
                .and_then(|a| a.parse().ok())
                .unwrap_or(index as u32);
            of_track(track).map(move |element| (Some(id), element))
        });
    let mut found = Vec::new();
    let mut dropped = 0;
    for (track, element) in master.chain(tracks) {
        match entry(element, track)? {
            Entry::Model(automation) => found.push(automation),
            Entry::Dropped => dropped += 1,
            Entry::Initial => {}
        }
    }
    Ok((found, dropped))
}

fn element(a: &Automation) -> String {
    let (kind, value) = match &a.value {
        AutomationValue::Tempo { bpm, unit } => (
            "Tempo".to_string(),
            format!(
                "{} {}",
                bpm / unit.quarters(),
                UNITS.iter().position(|u| u == unit).unwrap_or(1) + 1
            ),
        ),
        AutomationValue::Volume(v) => (VOLUME.to_string(), v.to_string()),
        AutomationValue::Pan(v) => (PAN.to_string(), v.to_string()),
        AutomationValue::Sound(sound) => ("Sound".to_string(), cdata(sound)),
        AutomationValue::Other {
            kind,
            value,
            fields,
        } => {
            let value = if fields.is_empty() {
                esc(value)
            } else {
                fields
                    .iter()
                    .map(|(name, text)| format!("<{name}>{}</{name}>", esc(text)))
                    .collect()
            };
            (esc(kind), value)
        }
    };
    let label = a
        .label
        .as_deref()
        .map(|text| format!("<Text>{}</Text>", cdata(text)))
        .unwrap_or_default();
    format!(
        "<Automation><Type>{kind}</Type><Linear>{}</Linear><Bar>{}</Bar>\
         <Position>{}</Position><Visible>{}</Visible><Value>{value}</Value>{label}</Automation>",
        a.linear, a.bar, a.position, a.visible
    )
}

/// The automations of one owner that one list of the file holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Group {
    Tempo,
    Score,
    Mixer(u32),
    Track(u32),
}

fn group(track: Option<u32>, kind: &str) -> Group {
    match track {
        None if kind == "Tempo" => Group::Tempo,
        None => Group::Score,
        Some(id) if kind.starts_with("DSPParam_") => Group::Mixer(id),
        Some(id) => Group::Track(id),
    }
}

fn group_of(a: &Automation) -> Group {
    match &a.value {
        AutomationValue::Tempo { .. } => group(a.track, "Tempo"),
        AutomationValue::Volume(_) => group(a.track, VOLUME),
        AutomationValue::Pan(_) => group(a.track, PAN),
        AutomationValue::Sound(_) => group(a.track, "Sound"),
        AutomationValue::Other { kind, .. } => group(a.track, kind),
    }
}

fn members(list: &[Automation], wanted: Group) -> Vec<&Automation> {
    list.iter().filter(|a| group_of(a) == wanted).collect()
}

fn xml_of(list: &[Automation], wanted: Group) -> String {
    members(list, wanted).into_iter().map(element).collect()
}

/// The `<Automations>` content of the master track.
pub(super) fn master_xml(list: &[Automation]) -> String {
    xml_of(list, Group::Tempo) + &xml_of(list, Group::Score)
}

/// Adds a track's automations to the `<Track>` a template produced.
pub(super) fn insert_into_track(xml: &str, track: u32, list: &[Automation]) -> String {
    let mut out = xml.to_string();
    for wanted in [Group::Mixer(track), Group::Track(track)] {
        let added = xml_of(list, wanted);
        if added.is_empty() {
            continue;
        }
        // The mixer list closes inside the channel strip, the other one ends the track.
        let at = if wanted == Group::Mixer(track) {
            out.find("</ChannelStrip>")
                .and_then(|end| out[..end].rfind("</Automations>"))
        } else {
            out.rfind("</Automations>")
        };
        if let Some(at) = at {
            out.insert_str(at, &added);
        }
    }
    out
}

/// Byte range of the first `open ... close` at or after `from`.
fn span(xml: &str, from: usize, open: &str, close: &str) -> Option<std::ops::Range<usize>> {
    let start = from + xml.get(from..)?.find(open)?;
    let end = start + xml[start..].find(close)? + close.len();
    Some(start..end)
}

/// Replaces the model's blocks of one group inside `region` with `added`,
/// keeping the track's starting state and whatever the model cannot hold.
fn replace_blocks(region: &str, wanted: Group, added: &str) -> Option<String> {
    let owner = match wanted {
        Group::Tempo | Group::Score => None,
        Group::Mixer(id) | Group::Track(id) => Some(id),
    };
    let mut out = String::with_capacity(region.len() + added.len());
    let mut at = 0;
    let mut first = None;
    loop {
        let open = ["<Automation>", "<Automation "]
            .iter()
            .filter_map(|open| region[at..].find(open))
            .min();
        let Some(open) = open else {
            break;
        };
        let block = span(region, at + open, "<Automation", "</Automation>")?;
        out.push_str(&region[at..block.start]);
        let text = &region[block.clone()];
        let root = super::dom::parse_xml(&format!("<GPIF>{text}</GPIF>")).ok()?;
        let parsed = root.child("Automation")?;
        let replaced = matches!(entry(parsed, owner), Ok(Entry::Model(_)))
            && kind(parsed).is_some_and(|k| group(owner, k) == wanted);
        if replaced {
            first.get_or_insert(out.len());
        } else {
            out.push_str(text);
        }
        at = block.end;
    }
    out.push_str(&region[at..]);
    if added.is_empty() {
        return Some(out);
    }
    if let Some(at) = first {
        out.insert_str(at, added);
    } else if let Some(at) = out.find("<Automations>") {
        out.insert_str(at + "<Automations>".len(), added);
    } else if let Some(at) = out.find("<Automations/>") {
        out.replace_range(
            at..at + "<Automations/>".len(),
            &format!("<Automations>{added}</Automations>"),
        );
    } else {
        let at = out.rfind("</")?;
        out.insert_str(at, &format!("<Automations>{added}</Automations>"));
    }
    Some(out)
}

fn track_span(payload: &str, id: u32) -> Option<std::ops::Range<usize>> {
    span(payload, 0, &format!("<Track id=\"{id}\""), "</Track>")
}

fn patch_group(payload: &str, wanted: Group, added: &str) -> Option<String> {
    let range = match wanted {
        Group::Tempo | Group::Score => span(payload, 0, "<MasterTrack>", "</MasterTrack>")?,
        Group::Track(id) => track_span(payload, id)?,
        Group::Mixer(id) => {
            let track = track_span(payload, id)?;
            span(
                &payload[..track.end],
                track.start,
                "<ChannelStrip",
                "</ChannelStrip>",
            )?
        }
    };
    let region = &payload[range.clone()];
    // A track's own list must not be taken for the one in its channel strip.
    let region = if matches!(wanted, Group::Track(_)) {
        let strip = span(region, 0, "<ChannelStrip", "</ChannelStrip>").unwrap_or(0..0);
        let (head, tail) = (&region[..strip.end], &region[strip.end..]);
        format!("{head}{}", replace_blocks(tail, wanted, added)?)
    } else {
        replace_blocks(region, wanted, added)?
    };
    let mut out = payload.to_string();
    out.replace_range(range, &region);
    Some(out)
}

/// Rewrites, in a source payload, the automation lists that differ between what
/// it was read as and `doc`. `None` when a list has nowhere to go.
pub(super) fn patch(payload: &str, source: &Document, doc: &Document) -> Option<String> {
    let (before, after) = (source.automations(), doc.automations());
    let mut groups = vec![Group::Tempo, Group::Score];
    for track in &doc.tracks {
        groups.extend([Group::Mixer(track.id), Group::Track(track.id)]);
    }
    groups
        .into_iter()
        .filter(|&wanted| members(&before, wanted) != members(&after, wanted))
        .try_fold(payload.to_string(), |xml, wanted| {
            patch_group(&xml, wanted, &xml_of(&after, wanted))
        })
}

#[cfg(test)]
#[path = "automations_test.rs"]
mod tests;

#[cfg(test)]
#[path = "tempo_test.rs"]
mod tempo_tests;
