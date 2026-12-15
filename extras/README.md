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
```

`from-midi` builds a score from a MIDI transcription, one `--track` per output
track: `[SOURCE=]NAME:guitar|bass|drums[:TUNING]`. SOURCE is a one-based MIDI
track number or a MIDI track name and defaults to NAME; TUNING lists note names
lowest string first (`G#1,D#2,G#2,C#3,F#3,A#3,D#4`) and is required for guitar
and bass. `--grid 16` (default) quantizes to sixteenths, `--grid 16,12` also
allows eighth-note triplets. `--markers file.json` (`[{"bar": 12, "text": "..."}]`)
writes section markers. A note the tuning cannot reach fails with its bar number.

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
| `midi` | `command`, `input`, `output`, `bytes` |

```sh
tabs info song.gp --json | jq '.sections'
tabs diff old.gp new.gp --json | jq '.changed'
```
