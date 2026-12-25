//! Builds small legacy Guitar Pro files from a description, for tests.
//!
//! Nothing here is transcribed from a score: a [`Song`] is assembled by hand
//! from generic material and written in the layout of the chosen [`Format`].
//! The writer covers what the reader keeps -- notes, rhythm, tuning, tempo,
//! repeats, markers and the common effects -- and nothing else.

/// Which file layout to write.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    /// Guitar Pro 3.00.
    Gp3,
    /// Guitar Pro 4.06.
    Gp4,
    /// Guitar Pro 5.00.
    Gp5v00,
    /// Guitar Pro 5.10.
    Gp5v10,
}

impl Format {
    fn major(self) -> u8 {
        match self {
            Self::Gp3 => 3,
            Self::Gp4 => 4,
            Self::Gp5v00 | Self::Gp5v10 => 5,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Gp3 => "FICHIER GUITAR PRO v3.00",
            Self::Gp4 => "FICHIER GUITAR PRO v4.06",
            Self::Gp5v00 => "FICHIER GUITAR PRO v5.00",
            Self::Gp5v10 => "FICHIER GUITAR PRO v5.10",
        }
    }
}

/// One note on a string.
#[derive(Debug, Clone, Default)]
pub struct Note {
    /// String number, 1 being the highest string.
    pub string: u8,
    /// Fret; for a drum track, the General MIDI drum number.
    pub fret: i8,
    /// Continues the previous note on this string.
    pub tie: bool,
    /// Fretting hand muted.
    pub dead: bool,
    /// Ghost note.
    pub ghost: bool,
    /// Accented note.
    pub accent: bool,
    /// Heavily accented note.
    pub heavy_accent: bool,
    /// Starts a hammer-on or pull-off.
    pub hammer: bool,
    /// Palm muted (GP4 and later).
    pub palm_mute: bool,
    /// Let ring.
    pub let_ring: bool,
    /// Slide flags as Guitar Pro 7 spells them (1 shift, 2 legato, ...).
    pub slide: u8,
    /// Bend curve as `(position, value)` points.
    pub bend: Vec<(i32, i32)>,
    /// Harmonic type: 1 natural, 3 tapped, 4 pinch, 5 semi, 2 artificial (GP4 and later).
    pub harmonic: u8,
    /// Dynamic from 1 (ppp) to 8 (fff).
    pub dynamic: Option<i8>,
}

/// One beat: a rest or a chord of notes.
#[derive(Debug, Clone, Default)]
pub struct Beat {
    /// Note value from -2 (whole) to 4 (sixty-fourth); 0 is a quarter.
    pub value: i8,
    /// Dotted.
    pub dotted: bool,
    /// Tuplet size, such as 3 for a triplet.
    pub tuplet: Option<i32>,
    /// A rest; the notes are ignored.
    pub rest: bool,
    /// The notes sounding together.
    pub notes: Vec<Note>,
    /// Text attached to the beat.
    pub text: Option<String>,
    /// Tempo change carried by a mixer table change.
    pub tempo: Option<i32>,
    /// Vibrato on every note of the beat.
    pub vibrato: bool,
    /// Pick-stroke direction byte as GP4 and GP5 store it: 0 none, 1 up,
    /// 2 down. Guitar Pro 3 has no pick stroke, so it is not written there.
    pub pick_stroke: i8,
}

/// One track of the score.
#[derive(Debug, Clone)]
pub struct Track {
    /// Track name.
    pub name: String,
    /// String pitches, highest string first, as the file stores them.
    pub tuning: Vec<i32>,
    /// A drum track.
    pub percussion: bool,
    /// General MIDI program.
    pub program: i32,
    /// Capo fret.
    pub capo: i32,
}

/// One measure of every track.
#[derive(Debug, Clone, Default)]
pub struct Bar {
    /// Time signature; the previous bar's when `None`.
    pub time: Option<(u8, u8)>,
    /// Opens a repeat.
    pub repeat_start: bool,
    /// Closes a repeat, playing this many times.
    pub repeat_end: Option<u8>,
    /// Alternative ending: the ending number before GP5, the bit mask in GP5.
    pub alternate: Option<u8>,
    /// Section marker.
    pub marker: Option<String>,
    /// Key signature set at this bar, as `(sharps, minor)`.
    pub key: Option<(i8, bool)>,
    /// Beats of the first voice, per track.
    pub voice1: Vec<Vec<Beat>>,
    /// Beats of the second voice, per track (GP5 only); empty for none.
    pub voice2: Vec<Vec<Beat>>,
}

/// A whole score.
#[derive(Debug, Clone)]
pub struct Song {
    /// Title.
    pub title: String,
    /// Artist.
    pub artist: String,
    /// Opening tempo in quarter notes per minute.
    pub tempo: i32,
    /// Key signature as sharps (positive) or flats (negative).
    pub key: i8,
    /// The tracks.
    pub tracks: Vec<Track>,
    /// The bars.
    pub bars: Vec<Bar>,
    /// Lyrics track and starting measures (both one-based), with text per line.
    pub lyrics: Option<(i32, Vec<(i32, String)>)>,
}

impl Song {
    /// A one-track guitar score in standard tuning with the given bars of beats.
    pub fn guitar(bars: Vec<Vec<Beat>>) -> Self {
        Self {
            title: "Etude".into(),
            artist: "Nobody".into(),
            tempo: 120,
            key: 0,
            lyrics: None,
            tracks: vec![Track {
                name: "Guitar".into(),
                tuning: vec![64, 59, 55, 50, 45, 40],
                percussion: false,
                program: 29,
                capo: 0,
            }],
            bars: bars
                .into_iter()
                .map(|beats| Bar {
                    voice1: vec![beats],
                    ..Bar::default()
                })
                .collect(),
        }
    }
}

/// A quarter note on `string` at `fret`.
pub fn quarter(string: u8, fret: i8) -> Beat {
    Beat {
        value: 0,
        notes: vec![Note {
            string,
            fret,
            ..Note::default()
        }],
        ..Beat::default()
    }
}

struct Out(Vec<u8>);

impl Out {
    fn u8(&mut self, v: u8) {
        self.0.push(v);
    }
    fn i8(&mut self, v: i8) {
        self.0.extend(v.to_le_bytes());
    }
    fn i16(&mut self, v: i16) {
        self.0.extend(v.to_le_bytes());
    }
    fn i32(&mut self, v: i32) {
        self.0.extend(v.to_le_bytes());
    }
    fn zeros(&mut self, n: usize) {
        self.0.resize(self.0.len() + n, 0);
    }
    /// One length byte then a fixed field of `size` bytes.
    fn byte_string(&mut self, s: &str, size: usize) {
        let bytes = &s.as_bytes()[..s.len().min(size)];
        self.u8(u8::try_from(bytes.len()).unwrap_or(0));
        self.0.extend(bytes);
        self.zeros(size - bytes.len());
    }
    fn int_byte_string(&mut self, s: &str) {
        self.i32(i32::try_from(s.len() + 1).unwrap_or(0));
        self.byte_string(s, s.len());
    }
}

fn header(o: &mut Out, f: Format, song: &Song) {
    o.byte_string(f.name(), 30);
    let v5 = f.major() >= 5;
    for s in [&song.title, "", &song.artist, "", ""] {
        o.int_byte_string(s);
    }
    if v5 {
        o.int_byte_string("");
    }
    for _ in 0..3 {
        o.int_byte_string("");
    }
    o.i32(0); // notices
    if f.major() <= 4 {
        o.u8(0); // triplet feel
    }
    if f.major() >= 4 {
        o.i32(song.lyrics.as_ref().map_or(0, |(track, _)| *track));
        for index in 0..5 {
            let line = song.lyrics.as_ref().and_then(|(_, lines)| lines.get(index));
            let (start, text) = line.map_or((0, ""), |(start, text)| (*start, text.as_str()));
            o.i32(start);
            o.i32(text.len() as i32);
            o.0.extend(text.as_bytes());
        }
    }
    if v5 {
        if f == Format::Gp5v10 {
            o.zeros(19);
        }
        o.zeros(30);
        for _ in 0..10 {
            o.int_byte_string("");
        }
        o.int_byte_string("");
        o.i32(song.tempo);
        if f == Format::Gp5v10 {
            o.u8(0);
        }
        o.i8(song.key);
        o.zeros(3 + 1);
    } else {
        o.i32(song.tempo);
        o.i32(i32::from(song.key));
        if f.major() == 4 {
            o.u8(0);
        }
    }
}

/// Channel index (0-based) of a track: drums on channel 10, the rest in order.
fn channel(song: &Song, t: usize) -> usize {
    if song.tracks[t].percussion {
        9
    } else {
        t % 9
    }
}

fn mixer(o: &mut Out, song: &Song) {
    for i in 0..64 {
        let program = song
            .tracks
            .iter()
            .enumerate()
            .find(|(t, _)| channel(song, *t) == i)
            .map_or(0, |(_, t)| t.program);
        o.i32(program);
        for byte in [13u8, 8, 0, 0, 0, 0, 0, 0] {
            o.u8(byte);
        }
    }
}

fn measure_headers(o: &mut Out, f: Format, song: &Song) {
    let mut time = (4, 4);
    for (n, bar) in song.bars.iter().enumerate() {
        if f.major() >= 5 && n > 0 {
            o.u8(0);
        }
        let new_time = bar.time.filter(|t| *t != time || n == 0);
        let mut flags = 0u8;
        if let Some(t) = new_time {
            time = t;
            flags |= 0x03;
        }
        flags |= [(bar.repeat_start, 0x04), (bar.repeat_end.is_some(), 0x08)]
            .iter()
            .filter(|(on, _)| *on)
            .fold(0, |acc, (_, bit)| acc | bit);
        if bar.alternate.is_some() {
            flags |= 0x10;
        }
        if bar.marker.is_some() {
            flags |= 0x20;
        }
        if bar.key.is_some() {
            flags |= 0x40;
        }
        o.u8(flags);
        if new_time.is_some() {
            o.u8(time.0);
            o.u8(time.1);
        }
        if let Some(count) = bar.repeat_end {
            o.u8(count);
        }
        if f.major() < 5 {
            if let Some(alt) = bar.alternate {
                o.u8(alt);
            }
        }
        if let Some(marker) = &bar.marker {
            o.int_byte_string(marker);
            o.zeros(4);
        }
        if let Some((fifths, minor)) = bar.key {
            o.i8(fifths);
            o.u8(u8::from(minor));
        }
        if f.major() >= 5 {
            if new_time.is_some() {
                o.zeros(4);
            }
            o.u8(bar.alternate.unwrap_or(0));
            o.u8(0);
        }
    }
}

fn track_headers(o: &mut Out, f: Format, song: &Song) {
    for (t, track) in song.tracks.iter().enumerate() {
        if f.major() >= 5 && (t == 0 || f == Format::Gp5v00) {
            o.u8(0);
        }
        o.u8(u8::from(track.percussion) | if f.major() >= 5 { 0x08 } else { 0 });
        o.byte_string(&track.name, 40);
        o.i32(i32::try_from(track.tuning.len()).unwrap_or(0));
        for i in 0..7 {
            o.i32(track.tuning.get(i).copied().unwrap_or(-1));
        }
        o.i32(1); // port
        o.i32(i32::try_from(channel(song, t) + 1).unwrap_or(1));
        o.i32(2); // effects channel
        o.i32(24); // frets
        o.i32(track.capo);
        o.zeros(4); // colour
        if f.major() >= 5 {
            o.i16(0x0143);
            o.zeros(3 + 12 + 12); // accentuation, bank, humanize, reserved
            o.zeros(12);
            o.zeros(if f == Format::Gp5v00 { 3 } else { 4 });
            if f == Format::Gp5v10 {
                o.zeros(4);
                o.int_byte_string("");
                o.int_byte_string("");
            }
        }
    }
    if f.major() >= 5 {
        o.zeros(if f == Format::Gp5v00 { 2 } else { 1 });
    }
}

fn write_note(o: &mut Out, f: Format, n: &Note) {
    let mut flags = 0x20; // type and fret always present
    if n.accent {
        flags |= 0x40;
    }
    if n.heavy_accent {
        flags |= 0x02;
    }
    if n.ghost {
        flags |= 0x04;
    }
    if n.dynamic.is_some() {
        flags |= 0x10;
    }
    let effects = n.hammer
        || n.let_ring
        || n.slide != 0
        || !n.bend.is_empty()
        || (f.major() >= 4 && (n.palm_mute || n.harmonic != 0));
    if effects {
        flags |= 0x08;
    }
    o.u8(flags);
    o.u8(if n.tie {
        2
    } else if n.dead {
        3
    } else {
        1
    });
    if let Some(d) = n.dynamic {
        o.i8(d);
    }
    o.i8(n.fret);
    if f.major() >= 5 {
        o.u8(0);
    }
    if !effects {
        return;
    }
    let bend = !n.bend.is_empty();
    let mut flags1 =
        u8::from(bend) | if n.hammer { 0x02 } else { 0 } | if n.let_ring { 0x08 } else { 0 };
    if f.major() == 3 {
        flags1 |= if n.slide != 0 { 0x04 } else { 0 };
        o.u8(flags1);
    } else {
        let flags2 = u8::from(n.palm_mute) << 1
            | if n.slide != 0 { 0x08 } else { 0 }
            | if n.harmonic != 0 { 0x10 } else { 0 };
        o.u8(flags1);
        o.u8(flags2);
    }
    if bend {
        o.u8(1);
        o.i32(n.bend.iter().map(|p| p.1).max().unwrap_or(0));
        o.i32(i32::try_from(n.bend.len()).unwrap_or(0));
        for (position, value) in &n.bend {
            o.i32(*position);
            o.i32(*value);
            o.u8(0);
        }
    }
    if f.major() >= 4 {
        if n.slide != 0 {
            o.u8(if f.major() >= 5 {
                n.slide
            } else {
                u8::try_from(n.slide.trailing_zeros() + 1).unwrap_or(1)
            });
        }
        if n.harmonic != 0 {
            let kind = if f.major() == 4 && n.harmonic == 2 {
                15
            } else {
                n.harmonic
            };
            o.u8(kind);
            if f.major() >= 5 && n.harmonic == 2 {
                o.zeros(3);
            } else if f.major() >= 5 && n.harmonic == 3 {
                o.zeros(1);
            }
        }
    }
}

fn write_beat(o: &mut Out, f: Format, b: &Beat, strings: usize) {
    let pick_stroke = f.major() >= 4 && b.pick_stroke != 0;
    let effects = b.vibrato || pick_stroke;
    let flags = u8::from(b.dotted)
        | if b.text.is_some() { 0x04 } else { 0 }
        | if effects { 0x08 } else { 0 }
        | if b.tempo.is_some() { 0x10 } else { 0 }
        | if b.tuplet.is_some() { 0x20 } else { 0 }
        | if b.rest { 0x40 } else { 0 };
    o.u8(flags);
    if b.rest {
        o.u8(2);
    }
    o.i8(b.value);
    if let Some(n) = b.tuplet {
        o.i32(n);
    }
    if let Some(text) = &b.text {
        o.int_byte_string(text);
    }
    if effects {
        o.u8(u8::from(b.vibrato));
        if f.major() >= 4 {
            o.u8(if pick_stroke { 0x02 } else { 0 });
        }
        if pick_stroke {
            o.i8(b.pick_stroke);
        }
    }
    if let Some(tempo) = b.tempo {
        o.i8(-1);
        if f.major() >= 5 {
            o.zeros(16);
        }
        for _ in 0..6 {
            o.i8(-1);
        }
        if f.major() >= 5 {
            o.int_byte_string("");
        }
        o.i32(tempo);
        o.u8(0);
        if f == Format::Gp5v10 {
            o.u8(0);
        }
        if f.major() == 4 {
            o.u8(0);
        }
        if f.major() >= 5 {
            o.zeros(2);
            if f == Format::Gp5v10 {
                o.int_byte_string("");
                o.int_byte_string("");
            }
        }
    }
    let notes: &[Note] = if b.rest { &[] } else { &b.notes };
    let mut mask = 0u8;
    for n in notes {
        mask |= 0x80 >> n.string;
    }
    o.u8(mask);
    let mut sorted: Vec<&Note> = notes.iter().collect();
    sorted.sort_by_key(|n| n.string);
    for n in sorted {
        debug_assert!(usize::from(n.string) <= strings);
        write_note(o, f, n);
    }
    if f.major() >= 5 {
        o.i16(0);
    }
}

fn write_voice(o: &mut Out, f: Format, beats: &[Beat], strings: usize) {
    o.i32(i32::try_from(beats.len()).unwrap_or(0));
    for b in beats {
        write_beat(o, f, b, strings);
    }
}

/// Writes the song in the given layout.
pub fn write(song: &Song, f: Format) -> Vec<u8> {
    let mut o = Out(Vec::new());
    header(&mut o, f, song);
    mixer(&mut o, song);
    if f.major() >= 5 {
        for _ in 0..19 {
            o.i16(-1);
        }
        o.i32(0);
    }
    o.i32(i32::try_from(song.bars.len()).unwrap_or(0));
    o.i32(i32::try_from(song.tracks.len()).unwrap_or(0));
    measure_headers(&mut o, f, song);
    track_headers(&mut o, f, song);
    for bar in &song.bars {
        for (t, track) in song.tracks.iter().enumerate() {
            let strings = track.tuning.len();
            write_voice(
                &mut o,
                f,
                bar.voice1.get(t).map_or(&[][..], Vec::as_slice),
                strings,
            );
            if f.major() >= 5 {
                write_voice(
                    &mut o,
                    f,
                    bar.voice2.get(t).map_or(&[][..], Vec::as_slice),
                    strings,
                );
                o.u8(0);
            }
        }
    }
    o.0
}

#[cfg(test)]
#[path = "fixture_test.rs"]
mod tests;
