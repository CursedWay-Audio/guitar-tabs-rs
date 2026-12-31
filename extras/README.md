# tabs

`tabs` is a small terminal utility for everyday score chores. It uses
one-based bar and track numbers and never overwrites an existing output.

```sh
cargo run --manifest-path extras/Cargo.toml -- info song.gp
cargo run --manifest-path extras/Cargo.toml -- tab song.gp --start 3 --end 6
cargo run --manifest-path extras/Cargo.toml -- transpose song.gp transposed.gp 2
cargo run --manifest-path extras/Cargo.toml -- slice song.gp excerpt.gp 4 8
cargo run --manifest-path extras/Cargo.toml -- midi song.gp song.mid
cargo run --manifest-path extras/Cargo.toml -- export-midi song.gp midi/ --transpose -2
cargo run --manifest-path extras/Cargo.toml -- harmonize song.gp harmony.gp 1 --steps 2
cargo run --manifest-path extras/Cargo.toml -- from-midi take.mid take.gp --track "Guitar:guitar:E2,A2,D3,G3,B3,E4"
cargo run --manifest-path extras/Cargo.toml -- tempo-map song.gp --json
```

`transpose` moves every pitched note by a number of semitones and re-frets it.
A note that would fall below the nut (`-2` on drop B, where the low string is
played open) is an error and nothing is written. With `--retune`, such a track
keeps its strings and frets and its whole tuning moves by the interval instead
(drop B becomes drop A); the capo stays. Tracks whose frets can follow are
re-fretted as usual:

```sh
$ tabs transpose riff.gp lower.gp -2 --retune
retuned track 1 by -2 semitones
```

`restring` moves a track to a tuning with another number of strings (6, 7 or
8-string guitar, 4 or 5-string bass). TUNING lists open-string MIDI pitches
lowest string first. By default every note keeps its fret on the matching string
and the sound follows the new tuning; `--adapt` keeps the sounding pitch and
refingers it (`--octave-up` lifts a note that falls below the new lowest string
instead of refusing). `--track N` picks the track (default 1). Nothing is
written if a note cannot be placed:

```sh
$ tabs restring riff.gp seven.gp 35,40,45,50,55,59,64 --adapt
```

`from-midi` builds a score from a MIDI transcription, one `--track` per output
track: `[SOURCE=]NAME:guitar|bass|drums[:TUNING]`. SOURCE is a one-based MIDI
track number or a MIDI track name and defaults to NAME; TUNING lists note names
lowest string first (`G#1,D#2,G#2,C#3,F#3,A#3,D#4`) and is required for guitar
and bass. `--grid 16` (default) quantizes to sixteenths, `--grid 16,12` also
allows eighth-note triplets. `--markers file.json` (`[{"bar": 12, "text": "..."}]`)
writes section markers. A note the tuning cannot reach fails with its bar number.

`--keyswitch PITCH:sustain|palm-mute` (repeatable) reads MIDI note number PITCH on
guitar and bass tracks as a switch, not a note: from there to the next keyswitch
the notes get that technique, for example `--keyswitch 24:sustain --keyswitch 25:palm-mute`.
A chord that cannot be played with one note per string fails the import;
`--drop-unplayable` instead keeps its notes from the lowest up while they fit,
drops the rest and prints the track, bar and dropped notes (`dropped` with `--json`).

`export-midi` writes MIDI files for a DAW into a directory (created if
missing): `all.mid` with the whole score, and `NN_<track>.mid` for each track
on its own, where `NN` is the one-based track number and the track name keeps
only letters and digits (`02_Lead_2.mid` for track 2, "Lead/2"). Every file is
the library's MIDI export (`facade::export_midi`), with the same tempo map and
time signatures. `--transpose N` shifts the sounding pitch of every pitched
track by `N` semitones without touching the tablature, so it works where
`transpose` would push a note off the fretboard (for example `-2` on a drop-B
tab); drum tracks keep their keys. The command refuses to run when any of the
files already exists, and writes none of them then. It warns about a drum
track that was not transposed, notes the shift pushed past the MIDI range
(clamped to 0 or 127) and tracks without notes.

`harmonize` adds a harmony track built from one pitched track (one-based) and
writes the score to a new file. `--steps N` moves by scale degrees in the key of
the score (default `2`, a third up; `-2` is a third down); `--semitones N` moves
by a fixed interval instead. The new track uses the source track's tuning and is
named `Harmony +2` (or `--name NAME`); `--seed N` (default 1) picks between
equally playable positions. Source notes with no playable harmony are left out
and reported as warnings.

```sh
$ tabs export-midi song.gp midi --transpose -2
midi/all.mid: 2 tracks, 100 notes
midi/01_Guitar.mid: track 1 "Guitar", 50 notes
midi/02_Drums.mid: track 2 "Drums", 50 notes
warning: track 2 ("Drums") is percussion; its drum keys were not transposed
$ tabs harmonize song.gp harmony.gp 1
added track 3 "Harmony +2" from track 1: 50 notes
```

`tempo-map` lists the tempo and time-signature changes for a DAW: one marker at
the first bar and at every bar where the tempo or the meter changes, in playback
order (repeats unrolled, as `midi` writes them), with its position in quarter
notes and in seconds. A score without a tempo gets 120 BPM, as in the MIDI
export. With `--json` the document is the argument object of
[reaper-mcp-rs](https://github.com/CursedWay-Audio/reaper-mcp-rs) `set_tempo_map`
as it stands, so the tempo map of a REAPER project matches the exported MIDI:

```sh
$ tabs tempo-map song.gp
bar 1: 120 BPM, 4/4, quarter note 0, 0.000 s
bar 2: 120 BPM, 3/4, quarter note 4, 2.000 s
bar 3: 90 BPM (gradual), 6/8, quarter note 7, 3.500 s
bar 4: 90 BPM, 7/8, quarter note 10, 5.500 s
bar 5: 150 BPM, 5/4, quarter note 13.5, 7.833 s
bar 6: 150 BPM, 12/8, quarter note 18.5, 9.833 s
$ tabs tempo-map song.gp --json | jq -c '.markers[2]'
{"bar":3,"bpm":90.0,"denominator":8,"linear":true,"numerator":6,"quarter_notes":7.0,"time_seconds":3.5}
```

`bar` is the one-based score bar the marker starts (a repeated bar appears again
at its later position). `linear` is true where the score reaches the tempo
gradually (Guitar Pro's linear tempo change); `time_seconds` counts such a
change as a step at its bar, as `set_tempo_map` does (the MIDI export writes it
as a ramp, so its seconds differ after a gradual change).
`set_tempo_map` reads `quarter_notes`, `bpm`, `numerator` and `denominator` and
ignores the other fields.

## Machine-readable output

Add `--json` anywhere on the command line to get one compact JSON document on
stdout instead of text (pipe it through `jq` to read it). Numbers stay
one-based. Errors go to stderr as `{"error": "..."}` with exit status 2.

| command | JSON |
| --- | --- |
| `info` | `file`, `title`, `artist`, `bars`, `notes`, `tracks[]` (`number`, `name`, `tuning`), `sections[]` (`bar`, `label`) |
| `tab` | `file`, `track`, `start`, `end`, `tab` (the rendered text) |
| `diff` | `left` and `right` (`file`, `tracks`, `bars`, `notes`); `title`, `artist`, `bar_count`; `tracks[]` (`kind`: added, removed, renamed, retuned); `sections[]`, `meters[]`, `tempo[]` (`bar`, `from`, `to`); `bars[]` (`track`, `bar`, `kind`: added, removed, changed, with `beats`, `notes_added`, `notes_removed`); `changed[]` (`track`, `bar`) |
| commands that write a score (including `from-midi`) | `command`, `input`, `output`, `tracks`, `bars`, `notes` of the written file |
| `transpose --retune` | as above, plus `retuned[]`: the track numbers whose tuning moved |
| `midi` | `command`, `input`, `output`, `bytes` |
| `export-midi` | `command`, `input`, `output` (the directory), `transpose`, `files[]` (written paths, `all.mid` first), `tracks[]` (`number`, `name`, `file`, `notes`, `percussion`, `tuning`, `midi_program`, `midi_channel`), `warnings[]` |
| `harmonize` | the fields of a written score, plus `source` and `track` (the new track's number), `name`, `harmony_notes`, `diagnostics` (`unplayable_notes`, `voice_leading_rejections`, `voice_leading_rejected_notes`), `warnings[]` |
| `tempo-map` | `markers[]` (`bar`, `quarter_notes`, `time_seconds`, `bpm`, `numerator`, `denominator`, `linear`) |

```sh
tabs info song.gp --json | jq '.sections'
tabs diff old.gp new.gp --json | jq '.changed'
```
