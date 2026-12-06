# Formats

Formats are adapters behind a trait; the core knows nothing about files.
Reading and writing are separate capabilities, because a rendering is a view of
a score rather than a container for one.

| adapter | reads | writes | round-trips | feature |
| --- | :-: | :-: | :-: | --- |
| `gp` — version 7 and 8 containers | yes | yes | yes | `gp` *(default)* |
| `ascii` — plain-text tablature | no | yes | no | `ascii` |
| `html` — standalone responsive tablature | no | yes | no | `html` |
| `pdf` — deterministic print tablature | no | yes | no | `pdf` |
| `midi` | yes | yes | yes | `midi` |
| `musicxml` | yes | yes | yes | `musicxml` |
| `wav` — PCM rendering | no | yes | no | `wav` |

`cargo build --no-default-features` gives you the model, inspection and edits
with no format code and `thiserror` as the only dependency. CI enforces it.

See [Architecture](architecture.md).

## MIDI export

`format::midi::write` produces a format-1 file at 480 ticks per quarter note,
following the playback order (repeats are unrolled). The first track is a
conductor track with the tempo map and the time signatures, so the file lines
up with the score in a DAW; a `linear` tempo change is written as a step to its
target tempo at its bar (no intermediate ramp). Every other track carries its name, program change and channel. Note
velocity follows the written dynamic and the accent, ghost, dead and palm-mute
techniques; a tie destination extends the sounding note; all voices of a bar
sound. The reader skips tempo events and leaves `tempo_map` empty.

## GP adapter coverage

Reading and writing are covered by deterministic model and codec tests. The GP
adapter retains unmodelled container data, and the interchange/rendering
adapters are feature-gated.

| | |
| --- | --- |
| container | zip read and write, deterministic (fixed timestamp) |
| read | tracks, tunings, colours, master bars, sections, time signatures, clefs, bars, voices, beats, rhythms, notes, techniques |
| techniques | palm mute, dead, tapped, hammer-on/pull-off, let-ring, vibrato, slide (with flags), bend (with values), harmonics (with type and fret) |
| write | the above, in the shapes the originating application emits; regenerated tracks follow [Guitar Pro compatibility](#guitar-pro-compatibility) |
| **not yet** | stylesheets, extended properties, lyrics, chord diagrams, automations, older container versions |

Unknown GP container entries and unmodelled GPIF content are retained where the
adapter can patch the edited model in place; structural edits fall back to
deterministic regeneration.

## Guitar Pro compatibility

Two write paths exist. An edit that keeps every note (a transposition, a refret)
patches the original GPIF in place and keeps everything Guitar Pro wrote. Any
structural edit (`slice`, `append`, `remove_track`, generated tracks) regenerates
the whole payload. A regenerated file must still open in Guitar Pro 8; these are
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
  articulation that plays its pitch (the note's MIDI pitch, or the pitch its index
  plays in the track's source kit); an index that already plays that pitch is
  kept. A pitch the kit does not play (outside General MIDI 35 to 81) gets no
  articulation, since any index would sound another drum. On read, `Track::percussion_articulations` maps each index back to a pitch,
  so resolve a drum note through it before treating an index as a MIDI key.
  A drum staff's tuning is written as six zero pitches and read back as empty.
- **Zoom.** A regenerated score opens at 150% (`<ScoreZoom>1.5</ScoreZoom>`).
  `restyle` changes it; a patched file keeps the zoom of its source.
- **Note pitch.** The octave is `midi / 12`, so MIDI 60 is C5; accidentals are
  sharps. `TransposedPitch` is an octave above `ConcertPitch` on fretted tracks
  (the templates transpose by an octave, as Guitar Pro does for guitar and bass)
  and equal to it on drums, where both are C at octave -1. Note properties are
  sorted by name, and `<Vibrato>`, `<Tie origin=".." destination="..">` and
  `<InstrumentArticulation>` come before `<Properties>`.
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
