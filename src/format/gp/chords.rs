//! Chord diagrams in GPIF.
//!
//! Guitar Pro keeps a table of diagrams per staff, the `DiagramCollection` property (Guitar Pro 6
//! keeps it on the track, sometimes as `ChordCollection`), and a beat shows one by naming its id
//! in a `<Chord>` child. The model puts the diagram on the beat itself, so the reader resolves the
//! ids and the writer builds the table back from the beats, one item per distinct diagram.
//!
//! An item's `<Diagram>` gives its frets relative to `baseFret`, its fingers as `<Position>`
//! elements and its display flags as boolean properties. An item without a `<Diagram>` is a chord
//! shown by name only. The `<Chord>` child of an item (key note, bass note, degrees) is not
//! modelled; writing into the source file keeps it, a new file does not have it.

use std::collections::HashMap;

use super::dom::Element;
use super::tree::{self, Node};
use crate::model::{Beat, ChordDiagram, Document, Finger, DEFAULT_DIAGRAM_FRETS};

/// The properties a reader takes diagrams from, the first one naming an id winning.
const COLLECTIONS: [&str; 4] = [
    "DiagramCollection",
    "DiagramWorkingSet",
    "ChordCollection",
    "ChordWorkingSet",
];

/// The most strings a diagram is read with; a larger `stringCount` is cut to this, so a hostile
/// file cannot make the reader allocate without bound.
const MAX_STRINGS: usize = 32;

/// A track's diagrams by item id: its first staff's collections, then the track's own.
pub(super) fn collection(track: &Element) -> HashMap<String, ChordDiagram> {
    let staff = track
        .children_named("Staves")
        .flat_map(|staves| staves.children_named("Staff"))
        .next();
    let mut diagrams = HashMap::new();
    for holder in staff.into_iter().chain([track]) {
        for name in COLLECTIONS {
            let items = holder
                .property(name)
                .and_then(|property| property.child("Items"))
                .into_iter()
                .flat_map(|items| items.children_named("Item"));
            for item in items {
                if let Some(id) = item.attr("id") {
                    diagrams
                        .entry(id.trim().to_string())
                        .or_insert_with(|| diagram(item));
                }
            }
        }
    }
    diagrams
}

/// Gives every beat the diagram its `<Chord>` names in its own track's collection.
///
/// `chords` maps a beat id to the item id it names; `collections` has one entry per track, in
/// track order. A name that the track's collection does not hold leaves the beat without one.
pub(super) fn attach(
    doc: &mut Document,
    collections: &[HashMap<String, ChordDiagram>],
    chords: &HashMap<u32, String>,
) {
    if chords.is_empty() {
        return;
    }
    let bar_index: HashMap<i32, usize> = doc
        .bars
        .iter()
        .enumerate()
        .filter_map(|(index, bar)| Some((i32::try_from(bar.id).ok()?, index)))
        .collect();
    for master in &doc.master_bars {
        for (track, bar_id) in master.bar_ids.iter().enumerate() {
            let (Some(collection), Some(&index)) = (collections.get(track), bar_index.get(bar_id))
            else {
                continue;
            };
            let beats = doc.bars[index]
                .voices
                .iter_mut()
                .flat_map(|voice| &mut voice.beats);
            for beat in beats {
                if let Some(diagram) = chords.get(&beat.id).and_then(|id| collection.get(id)) {
                    beat.chord_diagram = Some(diagram.clone());
                }
            }
        }
    }
}

fn diagram(item: &Element) -> ChordDiagram {
    let name = unescape(item.attr("name").unwrap_or_default());
    let Some(grid) = item.child("Diagram") else {
        let mut named = ChordDiagram::new(name, Vec::new());
        named.show_diagram = false;
        named.show_fingering = false;
        return named;
    };
    let number = |key: &str| {
        grid.attr(key)
            .and_then(|value| value.trim().parse::<i64>().ok())
    };
    let strings = number("stringCount")
        .and_then(|count| usize::try_from(count).ok())
        .unwrap_or(0)
        .min(MAX_STRINGS);
    let mut diagram = ChordDiagram::new(name, vec![None; strings]);
    diagram.base_fret = number("baseFret")
        .and_then(|fret| i32::try_from(fret).ok())
        .unwrap_or(0);
    diagram.fret_count = number("fretCount")
        .and_then(|count| u32::try_from(count).ok())
        .unwrap_or(DEFAULT_DIAGRAM_FRETS);
    let position = |element: &Element| {
        let string = usize::try_from(element.attr("string")?.trim().parse::<i64>().ok()?).ok()?;
        let fret = i32::try_from(element.attr("fret")?.trim().parse::<i64>().ok()?).ok()?;
        (string < strings).then_some((string, fret))
    };
    for fret in grid.children_named("Fret") {
        if let Some((string, fret)) = position(fret) {
            diagram.frets[string] = Some(diagram.base_fret.saturating_add(fret));
        }
    }
    let positions = grid
        .children_named("Fingering")
        .flat_map(|fingering| fingering.children_named("Position"));
    for place in positions {
        let finger = place.attr("finger").and_then(finger);
        if let Some((string, _)) = position(place).filter(|(s, _)| diagram.frets[*s].is_some()) {
            diagram.fingers[string] = finger;
        }
    }
    for property in grid.children_named("Property") {
        let shown = property
            .attr("value")
            .is_none_or(|value| value.trim() == "true");
        match property.attr("name") {
            Some("ShowName") => diagram.show_name = shown,
            Some("ShowDiagram") => diagram.show_diagram = shown,
            Some("ShowFingering") => diagram.show_fingering = shown,
            _ => {}
        }
    }
    diagram
}

/// A `<Position>` finger as Guitar Pro spells it; it writes the ring finger as `Rank`.
fn finger(name: &str) -> Option<Finger> {
    match name.trim() {
        "Thumb" => Some(Finger::Thumb),
        "Index" => Some(Finger::Index),
        "Middle" => Some(Finger::Middle),
        "Rank" | "Ring" => Some(Finger::Ring),
        "Pinky" | "Little" => Some(Finger::Pinky),
        _ => None,
    }
}

fn finger_name(finger: Finger) -> &'static str {
    match finger {
        Finger::Thumb => "Thumb",
        Finger::Index => "Index",
        Finger::Middle => "Middle",
        Finger::Ring => "Rank",
        Finger::Pinky => "Pinky",
    }
}

/// The diagrams each track's beats show, each once, in the order the bars first show them.
/// `track_of_bar` maps a bar id to its track index; the result has one list per track.
pub(super) fn per_track<'a>(
    doc: &'a Document,
    track_of_bar: &HashMap<u32, usize>,
) -> Vec<Vec<&'a ChordDiagram>> {
    let mut tracks = vec![Vec::new(); doc.tracks.len()];
    for bar in &doc.bars {
        let Some(list) = track_of_bar
            .get(&bar.id)
            .and_then(|track| tracks.get_mut(*track))
        else {
            continue;
        };
        let shown = bar
            .voices
            .iter()
            .flat_map(|voice| &voice.beats)
            .filter_map(|beat| beat.chord_diagram.as_ref());
        for diagram in shown {
            if !list.contains(&diagram) {
                list.push(diagram);
            }
        }
    }
    tracks
}

/// The `<Chord>` of a beat, naming its diagram's position in `diagrams`; empty without one.
pub(super) fn beat_xml(beat: &Beat, diagrams: Option<&Vec<&ChordDiagram>>) -> String {
    beat.chord_diagram
        .as_ref()
        .and_then(|shown| diagrams?.iter().position(|diagram| *diagram == shown))
        .map(|id| format!("<Chord>{id}</Chord>"))
        .unwrap_or_default()
}

/// The id under which `track` holds `diagram`, adding it to the track's
/// collections when it does not hold it yet.
pub(super) fn item_id(track: &mut Node, diagram: &ChordDiagram) -> Option<String> {
    let dom = super::dom::parse_xml(&format!("<GPIF>{}</GPIF>", track.xml())).ok()?;
    let held = collection(dom.child("Track")?);
    let number = |id: &String| id.parse::<u64>().ok();
    let found = held
        .iter()
        .filter(|(_, other)| *other == diagram)
        .map(|(id, _)| id)
        .min_by_key(|id| number(id));
    if let Some(id) = found {
        return Some(id.clone());
    }
    let id = held.keys().filter_map(number).max().map_or(0, |id| id + 1);
    let item = tree::parse(&item_xml(id, diagram))
        .ok()?
        .child("Item")?
        .clone();
    let staff = track.child_mut("Staves")?.child_mut("Staff")?;
    if staff.child("Properties").is_none() {
        staff.insert(None, Node::leaf("Properties", ""));
    }
    let properties = staff.child_mut("Properties")?;
    for name in &COLLECTIONS[..2] {
        let has = |node: &Node| node.attr("name") == Some(*name);
        if !properties.nodes().any(has) {
            let mut property = Node::leaf("Property", "");
            property.set_attr("name", name);
            properties.insert(None, property);
        }
        let property = properties.nodes_mut().find(|node| has(node))?;
        if property.child("Items").is_none() {
            property.insert(None, Node::leaf("Items", ""));
        }
        property.child_mut("Items")?.insert(None, item.clone());
    }
    Some(id.to_string())
}

/// The `<Items>` of the staff's `DiagramCollection` and `DiagramWorkingSet` properties: `<Items/>`
/// when there are no diagrams, as the track templates hold it, so a track without diagrams is
/// written exactly as before. Both properties get every item.
pub(super) fn items_xml(diagrams: &[&ChordDiagram]) -> String {
    if diagrams.is_empty() {
        return "<Items/>".into();
    }
    let items: String = diagrams
        .iter()
        .enumerate()
        .map(|(id, diagram)| item_xml(id, diagram))
        .collect();
    format!("<Items>{items}</Items>")
}

fn item_xml(id: impl std::fmt::Display, diagram: &ChordDiagram) -> String {
    let name = escape(&diagram.name);
    let name_only = diagram.frets.is_empty()
        && diagram.show_name
        && !diagram.show_diagram
        && !diagram.show_fingering;
    if name_only {
        return format!("<Item id=\"{id}\" name=\"{name}\"/>");
    }
    let base = diagram.base_fret;
    let relative = |fret: i32| i64::from(fret) - i64::from(base);
    let mut frets = String::new();
    let mut fingering = String::new();
    for (string, fret) in diagram.frets.iter().enumerate() {
        let Some(fret) = fret else { continue };
        let fret = relative(*fret);
        frets.push_str(&format!("<Fret string=\"{string}\" fret=\"{fret}\"/>"));
        if let Some(Some(finger)) = diagram.fingers.get(string) {
            fingering.push_str(&format!(
                "<Position finger=\"{}\" fret=\"{fret}\" string=\"{string}\"/>",
                finger_name(*finger)
            ));
        }
    }
    let flags: String = [
        ("ShowName", diagram.show_name),
        ("ShowDiagram", diagram.show_diagram),
        ("ShowFingering", diagram.show_fingering),
    ]
    .iter()
    .map(|(flag, on)| format!("<Property name=\"{flag}\" type=\"bool\" value=\"{on}\"/>"))
    .collect();
    format!(
        "<Item id=\"{id}\" name=\"{name}\"><Diagram stringCount=\"{}\" fretCount=\"{}\" baseFret=\"{base}\" barsStates=\"{}\">{frets}<Fingering>{fingering}</Fingering>{flags}</Diagram></Item>",
        diagram.frets.len(),
        diagram.fret_count,
        vec!["1"; diagram.frets.len()].join(" ")
    )
}

/// An attribute value with the characters XML reserves replaced by references.
fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

/// The text of an attribute value: the XML reader hands attributes over as written, with their
/// references unresolved.
fn unescape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find('&') {
        out.push_str(&rest[..start]);
        let tail = &rest[start..];
        let resolved = tail.find(';').and_then(|end| {
            let character = match &tail[1..end] {
                "amp" => Some('&'),
                "lt" => Some('<'),
                "gt" => Some('>'),
                "quot" => Some('"'),
                "apos" => Some('\''),
                reference => reference
                    .strip_prefix("#x")
                    .map(|hex| u32::from_str_radix(hex, 16))
                    .or_else(|| reference.strip_prefix('#').map(str::parse))
                    .and_then(Result::ok)
                    .and_then(char::from_u32),
            }?;
            Some((character, end + 1))
        });
        match resolved {
            Some((character, length)) => {
                out.push(character);
                rest = &tail[length..];
            }
            None => {
                out.push('&');
                rest = &tail[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
#[path = "chords_test.rs"]
mod tests;
