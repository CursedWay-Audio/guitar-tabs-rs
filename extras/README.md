# tabs

`tabs` is a small terminal utility for everyday score chores. It uses
one-based bar and track numbers and never overwrites an existing output.

```sh
cargo run --manifest-path extras/Cargo.toml -- info song.gp
cargo run --manifest-path extras/Cargo.toml -- tab song.gp --start 3 --end 6
cargo run --manifest-path extras/Cargo.toml -- transpose song.gp transposed.gp 2
cargo run --manifest-path extras/Cargo.toml -- slice song.gp excerpt.gp 4 8
cargo run --manifest-path extras/Cargo.toml -- midi song.gp song.mid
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

`from-midi` builds a score from a MIDI transcription, one `--track` per output
track: `[SOURCE=]NAME:guitar|bass|drums[:TUNING]`. SOURCE is a one-based MIDI
track number or a MIDI track name and defaults to NAME; TUNING lists note names
lowest string first (`G#1,D#2,G#2,C#3,F#3,A#3,D#4`) and is required for guitar
and bass. `--grid 16` (default) quantizes to sixteenths, `--grid 16,12` also
allows eighth-note triplets. `--markers file.json` (`[{"bar": 12, "text": "..."}]`)
writes section markers. A note the tuning cannot reach fails with its bar number.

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
change as a step at its bar, as the MIDI export and `set_tempo_map` do.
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
| `tempo-map` | `markers[]` (`bar`, `quarter_notes`, `time_seconds`, `bpm`, `numerator`, `denominator`, `linear`) |

```sh
tabs info song.gp --json | jq '.sections'
tabs diff old.gp new.gp --json | jq '.changed'
```
