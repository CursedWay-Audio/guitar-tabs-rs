# Formats

Formats are adapters behind a trait; the core knows nothing about files.
Reading and writing are separate capabilities, because a rendering is a view of
a score rather than a container for one.

| adapter | reads | writes | round-trips | feature |
| --- | :-: | :-: | :-: | --- |
| `gp` — version 7 and 8 containers | yes | yes | yes | `gp` *(default)* |
| `gp3`, `gp4`, `gp5` — legacy Guitar Pro binary files | yes | no | no | `gp3`, `gp4`, `gp5` *(default)* |
| `gpx` — Guitar Pro 6 container | yes | no | no | `gpx` *(default)*, needs `gp` |
| `ascii` — plain-text tablature | no | yes | no | `ascii` |
| `html` — standalone responsive tablature | no | yes | no | `html` |
| `pdf` — deterministic print tablature | no | yes | no | `pdf` |
| `midi` | yes | yes | yes | `midi` |
| `musicxml` | yes | yes | yes | `musicxml` |
| `wav` — PCM rendering | no | yes | no | `wav` |

`cargo build --no-default-features` gives you the model, inspection and edits
with no format code and `thiserror` as the only dependency. CI enforces it.

See [Architecture](architecture.md).

## Legacy Guitar Pro files

`.gp3`, `.gp4` and `.gp5` (versions 3.00, 4.x, 5.00 and 5.10) are binary files;
each has its own feature and its own adapter (`format::legacy::{Gp3, Gp4, Gp5}`),
which claims only files of its own major version. `.gpx` is the Guitar Pro 6
container, a small file system (`BCFS`, or `BCFZ` when compressed) around a
GPIF score; the `gpx` adapter (`format::gpx::Gpx`) unpacks it and hands the XML to
the GP7/8 reader. `guitar_tabs::load` detects all of them by content.

The readers do not write. To keep a score, convert it:
`guitar_tabs::save(&guitar_tabs::load(&bytes)?)?` returns a `.gp` file.

| | GP3 / GP4 / GP5 | GPX |
| --- | --- | --- |
| read | tracks, tunings (capo added to the pitch), mixer program, volume and pan, mute and solo, bars, time signatures, repeats and alternative endings, markers, navigation signs (GP5), key signatures and their changes, tempo and tempo changes, rhythm (dots, tuplets of 3, 5, 6, 7 and 9 to 13), voices (two in GP5), notes with string, fret and pitch, drum numbers, pick-stroke direction (GP4 and GP5) as `Beat::pick_stroke` | everything the `.gp` reader reads; the pitch is the open string plus the fret |
| techniques | palm mute, dead, ghost, accent, heavy accent, staccato, let-ring, vibrato, tapping, hammer-on/pull-off, slide, bend, harmonics, ties | as `.gp` |
| text | Windows-1252, or Windows-1251 when the text is plainly Cyrillic: the files name no code page | UTF-8 |

Content the model has no place for is not dropped silently.
`format::legacy::read_with_report` and `format::gpx::Gpx::read_with_report`
return a list of `Dropped { what, count }` next to the document: chord diagrams,
beat text, tremolo bar, slap and pop, strokes (brush strokes; a pick stroke is read), grace notes, trills,
fade-in, mixer changes inside
bars, sound-engine settings and score credits. A mixer tempo change inside a bar
takes effect at the start of that bar. Drum notes of a GPX file name a kit
element and variation by number and the file holds no table for them, so their
instrument is not known (reported as `drum instruments`); drum tracks of GP3 to
GP5 carry the General MIDI number and are complete.

GP4 and GP5 read the lyric lines of the selected track. GPX reads track and
beat lyrics through the same GPIF adapter as GP7/8. GP3 has no lyric lines.

## Key signatures

The `.gp`, `.gpx` and GP3 to GP5 readers and the `.gp` writer keep a key
signature per bar:

- `Document::key` is the key of the first bar.
- `MasterBar::key` is `Some` on a later bar where the signature changes, a
  return to C major included, and `None` on a bar that keeps the key before it.
- The readers never set it on the first bar. If you set it there, it wins over
  `Document::key`. So an edit of `Document::key` changes the opening key up to
  the next change and leaves the changes as they are.
- `Document::key_at(bar)` gives the key in force at a bar.
- `KeySignature::accidental_count()` gives the written sharps (positive) or flats
  (negative), -7 to 7. `tonic` is a pitch class, so a spelling other than the usual
  one (six flats rather than six sharps, seven sharps or flats) is held in
  `KeySignature::accidentals`, and a change between two spellings of one key is a
  change. `KeySignature::from_accidentals` builds a key from a count.

`slice`, `splice`, `append` and arrangements move bars with the key they are
in. Riff composition and key adaptation state one key and clear the changes.

## MIDI export

`format::midi::write` produces a format-1 file at 480 ticks per quarter note,
following the playback order (repeats are unrolled). The first track is a
conductor track with the tempo map and the time signatures, so the file lines
up with the score in a DAW; a `linear` tempo change is written as a ramp: one
tempo event per sixteenth note, moving in a straight line from the change before
it (120 BPM from the first bar when there is none) to its target tempo, which it
reaches at its bar. Every other track carries its name, program change and channel. Note
velocity follows the written dynamic and the accent, ghost, dead and palm-mute
techniques; a tie destination extends the sounding note; all voices of a bar
sound. Lyric syllables are UTF-8 lyric meta events (`FF 05`) at the beat onset
on their own track, including during repeats. The reader skips lyric and tempo
events and leaves `tempo_map` empty. `format::midi::read_with_report` returns
counts for the skipped lyric and tempo events alongside the document.

`tabs tempo-map song.gp --json` lists the same tempo and time-signature changes,
in the same playback order, as markers in quarter notes and seconds that
reaper-mcp-rs `set_tempo_map` takes directly, so a DAW project can get the tempo
map before the MIDI file goes in (see the
[`tabs` README](https://github.com/CursedWay-Audio/guitar-tabs-rs/blob/main/extras/README.md)).

### Percussion maps

Drum notes are written with their General MIDI key by default. A drum
instrument in a DAW often has its own map, so `format::midi::write_with`
(`try_write_with`, `facade::export_midi_with`, `facade::file::export_midi_with`,
`Midi::write_with`) takes an optional `percussion::PercussionMap` from the
caller. The library ships no vendor maps; read one from a file of your own:

```json
{
  "articulations": { "42": 8, "46": 17 },
  "roles": { "Kick": 24, "Snare": 26 }
}
```

- `articulations` maps a note's articulation as the score stores it to a MIDI
  note. Use it to keep hi-hat states, cymbal chokes and extra toms apart. What
  that number is depends on where the track came from: on a track read from a
  file with a drum kit (Guitar Pro, including legacy GP), it is the index of a
  kit slot (`0`, `1`, `2`, ..., see `Track::percussion_articulations`); on
  generated drums and drums imported from MIDI, it is the General MIDI key, as
  in the example above (`42` closed hi-hat, `46` open hi-hat). For a kit-backed
  track, key the map by kit index, or use `roles`, which always goes by the
  General MIDI key.
- `roles` maps every sound of a role (`Kick`, `Snare`, `HiHat`, `Tom`, `Ride`,
  `Cymbal`, `Other`) to one MIDI note, for the sounds that have no articulation
  entry. The role is that of the note's General MIDI key.
- A sound neither part names keeps its General MIDI key. Both parts are
  optional; any other field is an error.

Values are MIDI notes, 0 to 127: `try_write_with` rejects a larger one, and
`write_with` falls back to General MIDI for it. Pitched tracks are not affected.

## MIDI import for transcriptions

`format::midi_import::import` builds a tablature score from a MIDI file with one
track per instrument, such as the output of an audio-to-MIDI transcription
(`tabs from-midi` on the command line). Each output track names its MIDI track
(by name or chunk index), its kind (guitar, bass or drums) and its tuning.

- Every time-signature change is kept, so the bars are the MIDI bars; a change
  inside a bar is an error.
- The tempo map is kept at bar resolution: each bar gets the tempo that gives it
  its length in seconds, so a tempo that moves inside a bar still keeps every
  bar where it was.
- Note starts and ends are quantized to the grid (sixteenths by default). With
  several grids, each quarter-note span of each track takes the one its note
  starts fit best, so `16,12` mixes sixteenths and eighth-note triplets. Notes
  get the fewest written rhythms that fill their length, tied across barlines,
  with rests in between.
- Notes that start together are one beat; a note still sounding at the next
  beat is cut there (one voice per track).
- Guitar and bass notes get a string and fret: a minimum-cost path over the
  playable placements, one note per string, that prefers open strings, low
  positions and no skipped strings (the octave shape excepted) and keeps the hand
  still. In a drop tuning a power chord up to fret 12 is one finger across the
  lowest strings, and a chord that comes back keeps its shape. A note out of the tuning's range (below
  the lowest open string or above fret 24 of the highest) is an error naming the
  bar.
- Drum notes keep their General MIDI pitch.
- MIDI has no palm-mute mark: `Options::keyswitches` (`--keyswitch 25:palm-mute`)
  reads chosen pitches as switches that set the technique of the notes after them.
- A chord that cannot be played with one note per string is an error.
  `import_dropping` (`--drop-unplayable`) drops notes from it instead and returns
  the track, bar and pitches.
- Velocities become dynamic marks, with ghost notes and accents for the notes
  that stand out, at the levels MIDI export strikes them with. They are rounded
  to those levels, so a velocity comes back close but not equal. A track at
  velocity 100 gets no marks.

```sh
tabs from-midi demo.mid demo.gp \
  --track "Guitar L:guitar:G#1,D#2,G#2,C#3,F#3,A#3,D#4" \
  --track "Bass:bass:G#0,D#1,G#1,C#2,F#2" \
  --track "3=Drums:drums" \
  --grid 16,12 --markers check.json   # [{"bar": 12, "text": "check: pitch"}]
```

## Lyrics in MusicXML and ASCII

MusicXML reads and writes lyric text on notes, preserving beat positions and
numeric verse order in the supported first-voice score-partwise subset.
Compact ASCII tablature adds an aligned lyric row below the strings when the
selected range contains first-voice lyrics.
`format::musicxml::read_with_report` also returns `Dropped { what, count }` for the
elements the reader recognises and skips: directions, chord symbols, barlines
(repeats and endings), ties, dots, tuplets and credits. Other unknown elements
are not enumerated.

## GP adapter coverage

Reading and writing are covered by deterministic model and codec tests. The GP
adapter retains unmodelled container data, and the interchange/rendering
adapters are feature-gated.

| | |
| --- | --- |
| container | zip read and write, deterministic (fixed timestamp) |
| read | tracks, tunings, colours, master bars, sections, time signatures, clefs, bars, voices, beats, rhythms, beat pick strokes (`PickStroke` property, `Down` or `Up`), chord diagrams, notes, techniques, track and beat lyrics, automations, stylesheet, extended properties |
| techniques | palm mute, dead, tapped, hammer-on/pull-off, let-ring, vibrato, slide (with flags), bend (with values), harmonics (with type and fret) |
| write | the above, in the shapes the originating application emits; regenerated tracks follow [Guitar Pro compatibility](#guitar-pro-compatibility) |
| **not yet** | extended properties outside master bars, bars and beats, older container versions |

Effects without a model equivalent are retained as `Technique::Unsupported` so an
importer can report them. This includes trill, wide
vibrato, whammy bar, and a pick stroke on a note or with a direction other than
`Down` or `Up` (a beat's `Down` or `Up` stroke is `Beat::pick_stroke`, written back as
the beat's `PickStroke` property). Regenerated files do not write these markers;
a document read from a `.gp` file keeps them in the source it is written back into.

### Keeping what the model does not hold

A document read from a `.gp` file keeps that file, and `Gp::write` writes the
edits into it rather than regenerating it. Each track, master bar, bar, beat and
note carries a `model::Origin` naming the element it was read from. The writer
compares what it would write for the node as read with what it would write for
it now, and changes only what differs in the source element. So unknown elements
and attributes, extra staves and container entries stay; content moves and is
copied with its node, and goes when the node is deleted. An unchanged document
is written back byte for byte. A node without an origin is written as for a new
file.

- `Document::source_bytes` returns the opened file. To restore a saved state,
  read those bytes again and set the saved nodes, with their origins, on the
  result.
- Before pasting nodes from another document, call `Document::add_source` with
  it; without that they are written from the model alone.
- The kept source is not part of the native JSON format.
- `.gpx`, `.gp3`, `.gp4` and `.gp5` files are not kept: saving one writes a new
  `.gp` from the model.

#### Writing only the edits of an application's own model

An application that converts a score into its own model and back loses detail on
the way, so comparing its result with the file would count every loss as an edit.
`Gp::write_edits(source, baseline, current, as_shown)` compares two renderings of the
application's model instead: `baseline` before any edit, `current` after, both
with the origins of what they stand for. Only what differs between them is
written into `source`. How `baseline` was made does not matter.

- Beats and notes are matched by origin: a changed fret changes that note and
  nothing else.
- A beat or note with an origin stays in the voice the file has it in, also when
  the application's model keeps one voice per bar. A new one goes into the first
  voice. A bar the file does not have keeps the voices `current` gives it.
- A source element neither rendering holds is kept. One `baseline` holds in a bar
  and `current` does not is removed from that bar.
- The one exception: in an edited bar, a rest of the file that the model does
  not show and that is nothing but silence (no notes, text, lyrics, chord or
  content no reader knows) gives way to what is new or re-timed in its voice. It
  is left out where that takes all of its time, and otherwise what is left of the
  silence is written as rests, so the bar keeps its length.
- An origin used more often than in `baseline` is a full copy under new ids; for
  another file's nodes, call `Document::add_source` on `current`.
- Each is compared with the one of its origin in the same bar of `baseline`. A
  copied or moved one takes the rendering of that origin that says the same, or
  else the closest one.
- An unedited copy of a whole bar is a full copy of the file's bar, with all its
  voices. A copy keeps the bar's origin.
- A beat keeps the length the file gives it only where it stands in its own bar
  as it did. A copied or moved beat, and every beat of a bar that was copied and
  then edited, has the length `current` shows.
- A `baseline` beat without an origin that is still unchanged, such as a rest
  filling a bar, is not written, unless a new or re-timed beat follows it in its
  voice; then it is written as a rest.
- Every note must be saved as far from its time in the file as the edit moved it
  in the application's model, and a new or re-timed beat at the time `current`
  has it. Where the file's voices do not allow that (only one of them moves,
  another holds the rest of the bar, or `baseline` cut a longer beat in two), the
  call fails with `EditsError::Misplaced`, the source of `Error::Format`, which
  names every such bar and track, counted from one.
- Passing those back as `as_shown` writes each bar with the voices, onsets and
  lengths of `current`. It keeps its clef and the content no reader knows, as do
  its beats and notes; what `current` does not show in it is left out.

Automations stay the file's and move with their master bar, so a deleted bar
takes its own and moves the later ones. Only the fields `current` changed from
`baseline` are applied to them. A copied bar gets the tempo `current` gives it,
not the file's other automations.

### Chord diagrams

A chord diagram is `Beat::chord_diagram`, a `model::ChordDiagram`: the chord's
name, one fret per string (lowest string first, as `Note::string` counts them;
`None` for a string not played), the finger on each string, the fret the grid
starts at and how many frets it shows, and whether the name, the grid and the
fingering are shown. A chord shown by name only has no frets. The diagram sits on
the beat, so it moves with the beat through every edit.

Guitar Pro keeps one table of diagrams per staff (`DiagramCollection`, with a
`DiagramWorkingSet` beside it; Guitar Pro 6 keeps it on the track, sometimes as
`ChordCollection`) and a beat names an entry by id in its `<Chord>`. The reader
resolves the ids; the writer builds both tables back from the beats, one item per
distinct diagram in the order the bars show them. Two things the model does not
hold are kept only when the document keeps its source: an item no beat shows,
and an item's chord analysis (key note, bass note, degrees). A diagram set or
changed after reading takes a matching item of the track's table or adds one. The legacy GP3 to
GP5 readers still report chord diagrams as dropped.

### Automations, stylesheet and extended properties

`Document::automations` lists tempo, volume, pan, sound and other automations at
exact positions; `Document::tempo_map` is derived from the tempo ones, and an
edited map wins over them. `Document::stylesheet` holds the settings of the
`Content/BinaryStylesheet` entry by key. `MasterBar`, `Bar` and `Beat` have
`extended_properties`: Guitar Pro's `<XProperties>` as numeric ids and typed
values, not interpreted. These spellings have been tested on synthetic files
only, not against a file from Guitar Pro.

`format::gp::Gp::read_with_report` reports what a `.gp` file holds that the model
does not: `automations` and `stylesheets` it cannot decode, and `extended
properties` elsewhere or with another value type. A document that keeps its
source writes them back; a new file does not have them.

## Guitar Pro compatibility

Two write paths exist. A document read from a `.gp` file is written into its
source, as described in [Keeping what the model does not
hold](#keeping-what-the-model-does-not-hold). A document without a source is
generated whole. A regenerated file must still open in Guitar Pro 8; these are
the rules it enforces, each found by opening regenerated files in Guitar Pro
8.1.5. Unit tests cannot prove that Guitar Pro accepts a file: after changing the
writer, open a regenerated file with a guitar, a bass and a drum track in
Guitar Pro and look at the tablature.

| Element | What Guitar Pro needs | What happens without it |
| --- | --- | --- |
| `<Track>` | the full instrument: `<InstrumentSet>` (for drums, a kit whose articulations name their RSE sounds) plus `ShortName`, `PlayingStyle`, `IconId`, a `<Sound>` with `Path`, `Role` and an RSE patch, `PlaybackState`, `AudioEngineState`, `Lyrics` and staff properties | no instrument set: each note's MIDI number is shown as its fret; an instrument set without the rest: Guitar Pro hangs or crashes on open |
| `<Note>` | `ConcertPitch` and `TransposedPitch` properties | the note is dropped and shown as a rest |
| `HarmonicType` | the kind in an `<HType>` child, the fret in `<HFret>` | a bare kind crashes Guitar Pro on open |
| `<Clef>` | `G2` for guitar, `F4` for bass, `Neutral` for drums | a pitched staff with `Neutral` is drawn with a percussion clef |
| `<Bar>`, `<GPIF>` | a voice in every bar; `GPRevision` and `Encoding` after `GPVersion`, a `<Key>` in every `<MasterBar>`, `ScoreViews` at the end | with complete tracks but none of these, Guitar Pro crashes on open; which one it needs was not isolated, so the writer emits all of them, as Guitar Pro does |

How the writer meets them:

- **Tracks** come from templates Guitar Pro produced (`src/format/gp/templates`):
  distortion guitar, clean guitar (programs 24 to 28), bass (programs 32 to 39, or
  at most five strings starting at or below B1) and drum kit (an empty or all-zero
  tuning). The track's id, name, colour, tuning, program, MIDI channels, pan,
  volume, mute and solo are filled in; a value the document leaves open gets the
  template's default, so it reads back as that default.
- **MIDI channels.** A track without a channel gets the next free pair
  (0/1, 2/3, 4/5, 6/7, 10/11, 12/13, 14/15), drums get 9. The seven pairs use
  every channel but 8 and 9, so from the eighth pitched track on the pairs repeat
  and those tracks share a channel in playback. The secondary channel is the
  primary plus one, or the primary itself when that would be 9 or above 15.
- **Drum notes.** `<InstrumentArticulation>` indexes the kit's articulations in
  file order across all elements, not General MIDI keys. The template kit has
  Guitar Pro's 95 articulations. The writer maps each drum note to the first
  articulation that plays its pitch (`Track::drum_key`: the pitch its index
  plays in the track's source kit, or the note's MIDI pitch); an index that
  already plays that pitch is kept. A pitch the kit does not play (outside
  General MIDI 35 to 81), or an index the source kit does not map, gets no
  articulation, since any index would sound another drum. On read,
  `Track::percussion_articulations` maps each index back to a pitch, so resolve
  a drum note with `Track::drum_key` before treating an index as a MIDI key.
  A drum staff's tuning is written as six zero pitches and read back as empty.
- **Zoom.** A regenerated score opens at 150% (`<ScoreZoom>1.5</ScoreZoom>`).
  `restyle` changes it; a patched file keeps the zoom of its source.
- **Note pitch.** The octave is `midi / 12`, so MIDI 60 is C5; accidentals are
  sharps. `TransposedPitch` is an octave above `ConcertPitch` on fretted tracks
  (the templates transpose by an octave, as Guitar Pro does for guitar and bass)
  and equal to it on drums, where both are C at octave -1. Note properties are
  sorted by name, and `<Vibrato>`, `<Tie origin=".." destination="..">` and
  `<InstrumentArticulation>` come before `<Properties>`. Note articulation
  children carry staccato (`<Accent>` bit 0), heavy accent (bit 2), accent (bit 3) and ghost
  (`<AntiAccent>Normal</AntiAccent>`); multiple accent bits combine. Let ring
  reads as a `LetRing` child or property of the note or of its beat (a beat's applies to every note in it). Tremolo picking is written
  on the beat as `<Tremolo>1/8</Tremolo>`, with 8, 16 or 32 as the subdivision.
- **Pick strokes.** `Beat::pick_stroke` is written as the beat's
  `<Properties><Property name="PickStroke"><Direction>Down</Direction></Property></Properties>`
  (or `Up`) after `<Notes>`; a beat without one has no `<Properties>`. A pick
  stroke set or changed after reading is written into the beat of the source. This spelling has not yet been checked by opening a
  regenerated file in Guitar Pro.
- **Chord diagrams.** The templates' empty `DiagramCollection` and
  `DiagramWorkingSet` staff properties get one `<Item id=".." name="..">` per
  diagram, with a `<Diagram stringCount fretCount baseFret barsStates>` holding
  `<Fret string fret>` relative to the base fret, `<Fingering>` positions (the
  ring finger spelled `Rank`) and the `ShowName`, `ShowDiagram` and
  `ShowFingering` flags; a beat names its item in `<Chord>`, after `<Dynamic>`.
  A track without diagrams is written exactly as before. This spelling has not
  yet been checked by opening a regenerated file in Guitar Pro.
- **Empty bars** get one voice of rests that fills the bar: a whole rest in 4/4,
  a half rest in 2/4, a dotted value when it fits, otherwise the fewest values.

Guitar Pro's start screen previews the most recent file, so a file it cannot open
can make it hang at start; clear the recent files and open test files with
File > Open.

## Reading and writing

```rust,ignore
use guitar_tabs::{format::gp::Gp, ReadFormat, WriteFormat};

let bytes = std::fs::read("song.gp")?;

// whichever compiled-in adapter recognises the bytes
let doc = guitar_tabs::load(&bytes)?;
// or name the format, for a precise error when it is malformed
let doc = Gp::read(&bytes)?;

println!("{} — {} notes, {} sections", doc.title, doc.note_count(), doc.section_count());

let out = Gp::write(&doc)?;
```

Adding a format means implementing one trait and touching nothing else:

```rust,ignore
impl WriteFormat for MyRendering {
    const NAME: &'static str = "myrendering";
    fn write(doc: &Document) -> Result<Vec<u8>> { /* ... */ }
}
```
