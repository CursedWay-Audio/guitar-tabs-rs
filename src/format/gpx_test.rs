use super::*;
use crate::format::gp;

/// A GPIF payload as Guitar Pro 6 writes it: the tuning sits on the track and
/// the note has a string and a fret but no pitch.
const GP6_SCORE: &str = r#"<GPIF><Score><Title>T</Title></Score>
<MasterTrack><Tracks>0</Tracks></MasterTrack>
<Tracks><Track id="0"><Name>G</Name><Properties><Property name="Tuning"><Pitches>40 45 50 55 59 64</Pitches></Property></Properties></Track></Tracks>
<MasterBars><MasterBar><Time>4/4</Time><Bars>0</Bars></MasterBar></MasterBars>
<Bars><Bar id="0"><Voices>0</Voices></Bar></Bars>
<Voices><Voice id="0"><Beats>0</Beats></Voice></Voices>
<Beats><Beat id="0"><Rhythm ref="0"/><Notes>0</Notes></Beat></Beats>
<Notes><Note id="0"><Properties><Property name="String"><String>1</String></Property><Property name="Fret"><Fret>3</Fret></Property></Properties></Note></Notes>
<Rhythms><Rhythm id="0"><NoteValue>Quarter</NoteValue></Rhythm></Rhythms></GPIF>"#;

/// A `BCFS` image holding the files: two blank sectors, one sector per entry,
/// then the data sectors.
fn bcfs(files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut out = b"BCFS".to_vec();
    out.resize(4 + SECTOR * (2 + files.len()), 0);
    let mut next = 2 + files.len();
    for (i, (name, data)) in files.iter().enumerate() {
        let entry = 4 + SECTOR * (2 + i);
        out[entry..entry + 4].copy_from_slice(&2u32.to_le_bytes());
        out[entry + 4..entry + 4 + name.len()].copy_from_slice(name.as_bytes());
        out[entry + 0x8C..entry + 0x90].copy_from_slice(&(data.len() as u32).to_le_bytes());
        for (slot, chunk) in data.chunks(SECTOR).enumerate() {
            let at = entry + 0x94 + 4 * slot;
            out[at..at + 4].copy_from_slice(&(next as u32).to_le_bytes());
            out.extend_from_slice(chunk);
            out.resize(4 + SECTOR * (next + 1), 0);
            next += 1;
        }
    }
    out
}

struct BitWriter {
    bytes: Vec<u8>,
    at: usize,
}

impl BitWriter {
    fn bit(&mut self, bit: u32) {
        if self.at.is_multiple_of(8) {
            self.bytes.push(0);
        }
        *self.bytes.last_mut().unwrap() |= (bit as u8) << (7 - self.at % 8);
        self.at += 1;
    }
    fn bits(&mut self, value: u32, count: u32) {
        (0..count).rev().for_each(|i| self.bit((value >> i) & 1));
    }
    fn bits_reversed(&mut self, value: u32, count: u32) {
        (0..count).for_each(|i| self.bit((value >> i) & 1));
    }
}

/// `BCFZ` framing with literal runs only, the simplest valid stream.
fn bcfz(image: &[u8]) -> Vec<u8> {
    let mut w = BitWriter {
        bytes: Vec::new(),
        at: 0,
    };
    for run in image.chunks(3) {
        w.bit(0);
        w.bits_reversed(run.len() as u32, 2);
        run.iter().for_each(|b| w.bits(u32::from(*b), 8));
    }
    let mut out = b"BCFZ".to_vec();
    out.extend((image.len() as u32).to_le_bytes());
    out.extend(w.bytes);
    out
}

#[test]
fn a_compressed_and_a_plain_container_read_the_same_score() {
    let image = bcfs(&[("misc.xml", b"<x/>"), ("score.gpif", GP6_SCORE.as_bytes())]);
    for bytes in [image.clone(), bcfz(&image)] {
        assert!(Gpx::detect(&bytes));
        let doc = Gpx::read(&bytes).unwrap();
        assert_eq!(doc.title, "T");
        assert_eq!(
            doc.tracks[0].tuning,
            [40, 45, 50, 55, 59, 64],
            "track-level tuning"
        );
        let note = &doc.bars[0].voices[0].beats[0].notes[0];
        assert_eq!((note.string, note.fret), (Some(1), Some(3)));
        assert_eq!(note.midi, Some(48), "open A string plus three frets");
    }
}

#[test]
fn a_score_larger_than_one_sector_is_joined_from_its_sectors() {
    let padded = format!("{GP6_SCORE}{}", " ".repeat(3 * SECTOR));
    let doc = Gpx::read(&bcfz(&bcfs(&[("score.gpif", padded.as_bytes())]))).unwrap();
    assert_eq!(doc.note_count(), 1);
}

#[test]
fn a_gpx_score_converts_to_gp() {
    let doc = Gpx::read(&bcfs(&[("score.gpif", GP6_SCORE.as_bytes())])).unwrap();
    let saved = crate::save(&doc).unwrap();
    let back = <gp::Gp as ReadFormat>::read(&saved).unwrap();
    assert_eq!(back.tracks[0].tuning, doc.tracks[0].tuning);
    assert_eq!(back.bars[0].voices[0].beats[0].notes[0].midi, Some(48));
}

#[test]
fn back_references_copy_earlier_output() {
    // literal "ab", then a reference of offset 2 and size 2 (word size 2), then "c"
    let mut w = BitWriter {
        bytes: Vec::new(),
        at: 0,
    };
    w.bit(0);
    w.bits_reversed(2, 2);
    w.bits(u32::from(b'a'), 8);
    w.bits(u32::from(b'b'), 8);
    w.bit(1);
    w.bits(2, 4);
    w.bits_reversed(2, 2);
    w.bits_reversed(2, 2);
    w.bit(0);
    w.bits_reversed(1, 2);
    w.bits(u32::from(b'c'), 8);
    let mut body = 5u32.to_le_bytes().to_vec();
    body.extend(w.bytes);
    assert_eq!(decompress(&body).unwrap(), b"ababc");
}

#[test]
fn damaged_input_is_an_error_not_a_panic() {
    // a reference to bytes that were never written
    let mut w = BitWriter {
        bytes: Vec::new(),
        at: 0,
    };
    w.bit(1);
    w.bits(2, 4);
    w.bits_reversed(1, 2);
    w.bits_reversed(1, 2);
    let mut body = 4u32.to_le_bytes().to_vec();
    body.extend(w.bytes);
    assert!(decompress(&body).is_err());
    // a stream that ends before the promised length
    assert!(decompress(&[9, 0, 0, 0, 0]).is_err());
    // a length beyond the limit
    assert!(matches!(
        decompress(&[0xFF, 0xFF, 0xFF, 0xFF]),
        Err(Error::LimitExceeded { .. })
    ));
    let image = bcfs(&[("misc.xml", b"<x/>")]);
    assert!(Gpx::read(&image).is_err(), "no score in the file system");
    assert!(Gpx::read(b"BCFS").is_err());
    for end in 0..image.len().min(200) {
        let _ = Gpx::read(&bcfz(&image)[..end]);
    }
}

#[test]
fn drum_notes_without_an_instrument_are_reported() {
    let drums = GP6_SCORE
        .replace("<Pitches>40 45 50 55 59 64</Pitches>", "<Pitches>0 0 0 0 0 0</Pitches>")
        .replace(
            r#"<Property name="String"><String>1</String></Property><Property name="Fret"><Fret>3</Fret></Property>"#,
            r#"<Property name="Element"><Element>10</Element></Property>"#,
        );
    let (_, dropped) = Gpx::read_with_report(&bcfs(&[("score.gpif", drums.as_bytes())])).unwrap();
    assert_eq!(dropped.len(), 1);
    assert_eq!(dropped[0].count, 1);
    let (_, none) = Gpx::read_with_report(&bcfs(&[("score.gpif", GP6_SCORE.as_bytes())])).unwrap();
    assert!(none.is_empty());
}

#[test]
fn reads_gp6_lyrics_via_the_shared_gpif_model() {
    let score = GP6_SCORE.replace("</Track>",
        "<Lyrics dispatched=\"false\"><Line><Text>sky</Text><Offset>0</Offset></Line></Lyrics></Track>");
    let doc = Gpx::read(&bcfs(&[("score.gpif", score.as_bytes())])).unwrap();
    assert_eq!(doc.lyric_lines(0)[0].text, "sky");
    assert_eq!(doc.lyrics_by_beat(0)[&(0, 0, 0)], ["sky"]);
}

#[test]
fn a_gp6_capo_is_kept_on_the_track_and_counted_in_the_pitch() {
    let score = GP6_SCORE.replace(
        "</Pitches></Property>",
        "</Pitches></Property><Property name=\"CapoFret\"><Fret>2</Fret></Property>",
    );
    let doc = Gpx::read(&bcfs(&[("score.gpif", score.as_bytes())])).unwrap();
    assert_eq!(doc.tracks[0].capo, 2);
    let note = &doc.bars[0].voices[0].beats[0].notes[0];
    assert_eq!(
        (note.string, note.fret),
        (Some(1), Some(3)),
        "the fret counts from the capo"
    );
    assert_eq!(
        note.midi,
        Some(50),
        "open A string plus the capo plus three frets"
    );
    let back = <gp::Gp as ReadFormat>::read(&crate::save(&doc).unwrap()).unwrap();
    assert_eq!(
        back.tracks[0].capo, 2,
        "the capo survives conversion to .gp"
    );
    assert_eq!(back.bars[0].voices[0].beats[0].notes[0].midi, Some(50));
}

#[test]
fn a_gpx_score_keeps_its_key_changes() {
    let bars = concat!(
        "<MasterBars><MasterBar><Key><AccidentalCount>1</AccidentalCount></Key>",
        "<Time>4/4</Time><Bars>0</Bars></MasterBar>",
        "<MasterBar><Key><AccidentalCount>0</AccidentalCount></Key>",
        "<Time>4/4</Time><Bars>0</Bars></MasterBar></MasterBars>"
    );
    let from = GP6_SCORE.find("<MasterBars>").unwrap();
    let to = GP6_SCORE.find("<Bars><Bar ").unwrap();
    let score = format!("{}{bars}{}", &GP6_SCORE[..from], &GP6_SCORE[to..]);
    let doc = Gpx::read(&bcfs(&[("score.gpif", score.as_bytes())])).unwrap();
    assert_eq!(doc.key.map(|k| k.tonic), Some(7));
    assert_eq!(doc.master_bars[1].key.map(|k| k.tonic), Some(0));
}

#[test]
fn a_gpx_score_keeps_the_written_accidental_count() {
    let bars = concat!(
        "<MasterBars><MasterBar><Key><AccidentalCount>-6</AccidentalCount></Key>",
        "<Time>4/4</Time><Bars>0</Bars></MasterBar>",
        "<MasterBar><Key><AccidentalCount>6</AccidentalCount></Key>",
        "<Time>4/4</Time><Bars>0</Bars></MasterBar></MasterBars>"
    );
    let from = GP6_SCORE.find("<MasterBars>").unwrap();
    let to = GP6_SCORE.find("<Bars><Bar ").unwrap();
    let score = format!("{}{bars}{}", &GP6_SCORE[..from], &GP6_SCORE[to..]);
    let doc = Gpx::read(&bcfs(&[("score.gpif", score.as_bytes())])).unwrap();
    let back = <gp::Gp as ReadFormat>::read(&crate::save(&doc).unwrap()).unwrap();
    assert!(doc.master_bars[1].key.is_some(), "the change is kept");
    assert_eq!(back.key, doc.key);
    assert_eq!(back.master_bars[1].key, doc.master_bars[1].key);
    let payload = score_of(&crate::save(&doc).unwrap());
    assert!(payload.contains("<AccidentalCount>-6</AccidentalCount>"));
    assert!(payload.contains("<AccidentalCount>6</AccidentalCount>"));
}

/// The score payload of a `.gp` container.
fn score_of(container: &[u8]) -> String {
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(container)).unwrap();
    let mut payload = String::new();
    let mut entry = zip.by_name("Content/score.gpif").unwrap();
    std::io::Read::read_to_string(&mut entry, &mut payload).unwrap();
    payload
}
