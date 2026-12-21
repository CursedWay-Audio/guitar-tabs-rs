# guitar-tabs

**Guitar tabs in Rust: convert, transpose, arrange, and get songs ready for your DAW.**

[![crates.io](https://img.shields.io/crates/v/guitar-tabs.svg)](https://crates.io/crates/guitar-tabs)
[![CI](https://github.com/CursedWay-Audio/guitar-tabs-rs/actions/workflows/ci.yml/badge.svg)](https://github.com/CursedWay-Audio/guitar-tabs-rs/actions/workflows/ci.yml)
[![Docs](https://img.shields.io/badge/docs-book%20%26%20API-blue)](https://cursedway-audio.github.io/guitar-tabs-rs/)
[![License: MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue)](#license)
![MSRV](https://img.shields.io/badge/rust-1.89%2B-orange)

```sh
cargo add guitar-tabs
```

guitar-tabs is a library for programs that work with guitar and bass tabs. It
does the jobs musicians otherwise do by hand:

- **Convert tabs.** Guitar Pro 7/8 to MIDI, MusicXML (MuseScore, Sibelius,
  Dorico), text tab, HTML, PDF or WAV, and MIDI or MusicXML back to Guitar Pro.
  Older GP3/GP4/GP5 and GPX files are planned
  ([#77](https://github.com/CursedWay-Audio/guitar-tabs-rs/issues/77)).
- **Prepare a song for a DAW.** One MIDI file with every track: tempo changes,
  time signatures, track names and instruments, dynamics and accents as
  velocity, drums on the drum channel. It stays in time in REAPER, Cubase,
  Logic or Ableton. Custom drum maps such as EZdrummer are planned
  ([#72](https://github.com/CursedWay-Audio/guitar-tabs-rs/issues/72)).
- **Transpose and change tuning.** Move a song up or down, add a capo, or switch
  to Eb Standard, Drop D, Drop C, Drop B and more, on guitar and on 4- or
  5-string bass. Keep the sound and re-fret the notes, or keep the fingering
  and let the pitch follow the tuning. A note that can no longer be played is
  an error, never silently moved, unless you ask to retune the track instead
  (drop B down a tone becomes drop A with the same frets). Moving parts between 6, 7 and 8 strings is
  planned ([#80](https://github.com/CursedWay-Audio/guitar-tabs-rs/issues/80)).
- **Arrange.** From a guitar part and its chords, generate a drum track, a bass
  line, a harmony part or a second guitar, or build a song from your riffs.
  The same input and seed always give the same result.
- **Check a tab.** Key and mode, chords with Roman numerals, tuning, and bars
  that are too long or too short.

```rust
use guitar_tabs::format::{ascii, gp::Gp};
use guitar_tabs::{pitch, ReadFormat, WriteFormat};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut doc = guitar_tabs::fixtures::power_chords(); // or guitar_tabs::load(&std::fs::read("song.gp")?)?
    pitch::transpose(&mut doc, 2)?;                  // up a whole tone
    println!("{}", ascii::render_track(&doc, 0, 0, 3)?);

    let bytes = Gp::write(&doc)?;                    // lossless round trip
    assert_eq!(Gp::read(&bytes)?.note_count(), doc.note_count());
    Ok(())
}
```

## Features

- **Formats** — GP7/8 read and write with a lossless round trip; GP3 to GP6 (`.gp3`, `.gp4`, `.gp5`, `.gpx`) read and convert to `.gp`; MIDI and
  MusicXML read and write; ASCII, HTML, PDF and WAV rendering. Each format is a
  feature; the core builds with `thiserror` as its only dependency.
- **Exact model** — an owned, immutable document with rhythm as exact
  fractions, never floats, and nodes linked by id.
- **Inspection** — statistics, key and mode with confidence, chords with Roman
  numerals, bar integrity.
- **Deterministic edits** — transpose, retune (keeping pitch or fingering),
  slice, splice, techniques over a selection; guards refuse to leave an
  over-full bar or unplayable note.
- **Generation** — seeded drums with limb-aware playability, bass, harmony,
  second guitar, solos, riffs from a declarative spec, arrangements and search.
- **Assessment** — structural and quality metrics compared against reference
  values you supply; nothing style-specific is compiled in.
- **AI, optional** — rationale and candidate comparison through Anthropic,
  OpenAI-compatible, Gemini or Ollama connectors, off by default.
- **No score files in the repo** — every test builds its documents in code
  with `guitar_tabs::fixtures`.

## Status

**0.3.** Everything above is implemented and covered by more than
500 tests, clippy runs with warnings denied, and every public item is documented.
The crate is on [crates.io](https://crates.io/crates/guitar-tabs); the API may still change before 1.0.
See the [roadmap](ROADMAP.md) for what comes next.

| area | state |
| --- | --- |
| GP7/8 codec | complete for the modelled content; lossless round trip |
| MIDI, MusicXML | read and write |
| ASCII, HTML, PDF, WAV | write |
| Inspection and edits | complete |
| Generation and assessment | complete, API may change |
| AI connectors | complete, off by default |
| Track lyrics | GP7/8 and MusicXML read and write, GP4–6 read, MIDI and ASCII export |
| Chord diagrams | GP7/8 read and write, GPX read |
| Automations, stylesheet | GP7/8 read and write |
| Extended properties | GP7/8 read and write on master bars, bars and beats |

## Install

As a library (Rust 1.89+):

```sh
cargo add guitar-tabs
# pick formats and features
cargo add guitar-tabs --features midi,musicxml,ai-anthropic
```

The `tabs` command-line tool (`info`, `tab`, `diff`, `transpose`, `retune`, `slice`, `append`, `section`, `silence`, `drop-track`, `midi`, `export-midi`, `harmonize`, `from-midi`, `tempo-map`):

```sh
cargo install --git https://github.com/CursedWay-Audio/guitar-tabs-rs tabs
tabs tab song.gp --start 3 --end 6
```

See [installation](https://cursedway-audio.github.io/guitar-tabs-rs/installation.html)
for the full feature table.

## Documentation

- [The guitar-tabs book](https://cursedway-audio.github.io/guitar-tabs-rs/) — quick start,
  formats, the application API, generation, AI connectors, architecture
- [API reference](https://cursedway-audio.github.io/guitar-tabs-rs/api/guitar_tabs/) — rustdoc
  for every public item
- [Agent guide](https://cursedway-audio.github.io/guitar-tabs-rs/agents.html) — task map,
  index conventions and rules for coding agents; the whole book as plain text in
  [`llms-full.txt`](https://cursedway-audio.github.io/guitar-tabs-rs/llms-full.txt), indexed by
  [`llms.txt`](https://cursedway-audio.github.io/guitar-tabs-rs/llms.txt)
- [Examples](examples/) — runnable with `cargo run --example <name>`

## Development

```sh
just check     # fmt, clippy, tests, docs, the no-format core build
just test      # tests only
just doc-open  # build and open the API docs
```

Without `just`, see [CONTRIBUTING.md](CONTRIBUTING.md) for the plain `cargo`
commands. CI runs the same gate on every pull request.

## Contributing

Contributions are welcome. See [CONTRIBUTING.md](CONTRIBUTING.md) for the
workflow and [CONTENT-POLICY.md](CONTENT-POLICY.md) before adding any file: no
third-party musical content, ever.

## Trademarks

Guitar Pro is a trademark of Arobas Music. This project is not affiliated with,
endorsed by, or derived from Arobas Music or its software. Format names are used
only to describe what this library can read and write.

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE) or
  <https://www.apache.org/licenses/LICENSE-2.0>)
- MIT license ([LICENSE-MIT](LICENSE-MIT) or <https://opensource.org/licenses/MIT>)

at your option.

Unless you explicitly state otherwise, any contribution intentionally submitted
for inclusion in the work by you, as defined in the Apache-2.0 license, shall be
dual licensed as above, without any additional terms or conditions.
