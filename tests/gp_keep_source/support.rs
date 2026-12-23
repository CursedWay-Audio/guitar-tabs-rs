//! A score built in the test, with content the model does not hold, and the
//! helpers that compare saved scores through their id references.

use std::io::{Cursor, Read, Write};

use guitar_tabs::format::gp::{parse_xml, Element};

/// One track of two staves and two master bars. Beat 2 is shared by the first
/// and the second bar of the first staff.
pub const SCORE: &str = concat!(
    r#"<?xml version="1.0" encoding="UTF-8"?><GPIF><GPVersion>8.1.5</GPVersion>"#,
    r#"<Score><Title><![CDATA[T]]></Title><Artist><![CDATA[A]]></Artist></Score>"#,
    r#"<RootUnknown a="1"/>"#,
    r#"<Tracks><Track id="0"><Name><![CDATA[Guitar]]></Name><Color>255 0 0</Color>"#,
    r#"<TrackUnknown/><Staves>"#,
    r#"<Staff><Properties><Property name="Tuning"><Pitches>40 45 50 55 59 64</Pitches></Property></Properties></Staff>"#,
    r#"<Staff><Properties><Property name="Tuning"><Pitches>40 45 50 55 59 64</Pitches></Property></Properties></Staff>"#,
    r#"</Staves></Track></Tracks>"#,
    r#"<MasterBars>"#,
    r#"<MasterBar><Key><AccidentalCount>0</AccidentalCount><Mode>Major</Mode></Key><Time>4/4</Time><Bars>0 1</Bars><MasterUnknown/></MasterBar>"#,
    r#"<MasterBar><Time>4/4</Time><Bars>2 3</Bars></MasterBar>"#,
    r#"</MasterBars><Bars>"#,
    r#"<Bar id="0"><Clef>G2</Clef><Voices>0 1 -1 -1</Voices><BarUnknown/></Bar>"#,
    r#"<Bar id="1"><Clef>G2</Clef><Voices>2 -1 -1 -1</Voices></Bar>"#,
    r#"<Bar id="2"><Clef>G2</Clef><Voices>3 -1 -1 -1</Voices></Bar>"#,
    r#"<Bar id="3"><Clef>G2</Clef><Voices>2 -1 -1 -1</Voices></Bar>"#,
    r#"</Bars><Voices>"#,
    r#"<Voice id="0"><Beats>0 2</Beats><VoiceUnknown/></Voice>"#,
    r#"<Voice id="1"><Beats>3</Beats></Voice>"#,
    r#"<Voice id="2"><Beats>4</Beats></Voice>"#,
    r#"<Voice id="3"><Beats>2</Beats></Voice>"#,
    r#"</Voices><Beats>"#,
    r#"<Beat id="0"><Rhythm ref="0"/><Notes>0 1</Notes><FreeText><![CDATA[BeatUnknown-b0]]></FreeText></Beat>"#,
    r#"<Beat id="2"><Rhythm ref="0"/><Notes>2</Notes><FreeText><![CDATA[BeatUnknown-b1]]></FreeText></Beat>"#,
    r#"<Beat id="3"><Rhythm ref="0"/><FreeText><![CDATA[BeatUnknown-voice2]]></FreeText></Beat>"#,
    r#"<Beat id="4"><Rhythm ref="0"/><FreeText><![CDATA[BeatUnknown-staff2]]></FreeText></Beat>"#,
    r#"</Beats><Notes>"#,
    r#"<Note id="0"><Properties><Property name="Fret"><Fret>1</Fret></Property><Property name="Midi"><Number>41</Number></Property><Property name="String"><String>0</String></Property><Property name="NoteUnknown-n0"><Enable/></Property></Properties></Note>"#,
    r#"<Note id="1"><NoteUnknown-n1/><Properties><Property name="Fret"><Fret>2</Fret></Property><Property name="Midi"><Number>47</Number></Property><Property name="String"><String>1</String></Property></Properties></Note>"#,
    r#"<Note id="2"><Properties><Property name="Fret"><Fret>3</Fret></Property><Property name="Midi"><Number>43</Number></Property><Property name="String"><String>0</String></Property></Properties></Note>"#,
    r#"</Notes><Rhythms><Rhythm id="0"><NoteValue>Quarter</NoteValue></Rhythm></Rhythms></GPIF>"#
);

pub fn container(score: &str) -> Vec<u8> {
    let mut out = Vec::new();
    let mut zip = zip::ZipWriter::new(Cursor::new(&mut out));
    let options = zip::write::SimpleFileOptions::default();
    zip.start_file("Content/score.gpif", options).unwrap();
    zip.write_all(score.as_bytes()).unwrap();
    zip.start_file("Content/Unknown.bin", options).unwrap();
    zip.write_all(b"opaque").unwrap();
    zip.start_file("Content/PartConfiguration", options)
        .unwrap();
    zip.write_all(b"views").unwrap();
    zip.finish().unwrap();
    out
}

pub fn entry(bytes: &[u8], name: &str) -> Vec<u8> {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut data = Vec::new();
    zip.by_name(name).unwrap().read_to_end(&mut data).unwrap();
    data
}

pub fn score(bytes: &[u8]) -> String {
    String::from_utf8(entry(bytes, "Content/score.gpif")).unwrap()
}

fn table<'a>(root: &'a Element, table: &str, id: &str) -> &'a Element {
    root.child(table)
        .unwrap()
        .children
        .iter()
        .find(|e| e.attr("id") == Some(id))
        .unwrap_or_else(|| panic!("{table} {id} is missing"))
}

fn refs(element: &Element, name: &str) -> Vec<String> {
    element
        .child_text(name)
        .unwrap_or_default()
        .split_whitespace()
        .filter(|id| *id != "-1")
        .map(str::to_string)
        .collect()
}

/// An element without its ids and reference lists, as XML-like text.
fn render(element: &Element) -> String {
    let attrs: String = element
        .attrs
        .iter()
        .filter(|(key, _)| key != "id" && key != "ref")
        .map(|(key, value)| format!(" {key}={value}"))
        .collect();
    let children: String = element
        .children
        .iter()
        .filter(|c| !["Notes", "Beats", "Voices", "Bars", "Rhythm"].contains(&c.name.as_str()))
        .map(render)
        .collect();
    let text = if element.children.is_empty() {
        element.text.as_str()
    } else {
        ""
    };
    format!(
        "<{}{attrs}>{text}{children}</{}>",
        element.name, element.name
    )
}

/// The score with every reference followed: one line per master bar, bar,
/// voice and beat, so two files compare without their ids.
pub fn expand(score: &str) -> Vec<String> {
    let root = parse_xml(score).unwrap();
    let mut lines = Vec::new();
    for master in root.child("MasterBars").unwrap().children.iter() {
        lines.push(render(master));
        for bar in refs(master, "Bars") {
            let bar = table(&root, "Bars", &bar);
            lines.push(render(bar));
            for voice in refs(bar, "Voices") {
                let voice = table(&root, "Voices", &voice);
                lines.push(render(voice));
                for beat in refs(voice, "Beats") {
                    let beat = table(&root, "Beats", &beat);
                    let rhythm = beat.child("Rhythm").and_then(|r| r.attr("ref")).unwrap();
                    let notes: String = refs(beat, "Notes")
                        .iter()
                        .map(|note| render(table(&root, "Notes", note)))
                        .collect();
                    lines.push(format!(
                        "{}{}{notes}",
                        render(beat),
                        render(table(&root, "Rhythms", rhythm))
                    ));
                }
            }
        }
    }
    lines
}

pub fn master_bar_refs(score: &str) -> Vec<Vec<String>> {
    parse_xml(score)
        .unwrap()
        .child("MasterBars")
        .unwrap()
        .children
        .iter()
        .map(|master| refs(master, "Bars"))
        .collect()
}
