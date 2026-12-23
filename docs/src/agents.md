# Agent guide

A compact reference for coding agents and scripts that use guitar-tabs. The whole
book is also available as one Markdown file, [`llms-full.txt`](llms-full.txt),
with an index in [`llms.txt`](llms.txt); the rustdoc is under
[`api/guitar_tabs/`](api/guitar_tabs/index.html).

## Rules that prevent most mistakes

- **Indices.** The Rust API counts from 0: tracks, master bars, voices, beats,
  and strings (string 0 is the lowest). Bar ranges are inclusive
  (`start..=end`). The `tabs` CLI counts tracks and bars from **1**.
- **Determinism.** The same document, request and seed always give the same
  result. Pick a seed, keep it, and re-run to reproduce a result.
- **Errors, not panics.** Every fallible function returns `Result`; its rustdoc
  has an `# Errors` section listing the variants and when they occur. An index
  outside the document is an error, never a panic.
- **No style is built in.** Generation takes profiles and reference values from
  the caller. Nothing about a genre or band is compiled into the crate.
- **Rhythm is exact.** Durations are fractions of a whole note, never floats.
- **Browser.** Everything except the HTTP AI connectors builds for
  `wasm32-unknown-unknown`; use the byte-oriented APIs there.
- **Features.** Defaults cover GP, ASCII/HTML/PDF rendering, generation and
  assessment. Add `midi`, `musicxml`, `wav`, or an AI connector feature when you
  need it; see [Installation](installation.md).
- **Drum tracks and drum notes.** `Track::is_percussion` says whether a track is
  a drum staff (an empty or all-zero tuning). A note's `articulation` names a
  slot of its track's kit, not a General MIDI key: `Track::drum_key(&note)`
  resolves it through `Track::percussion_articulations`, then the note's own
  pitch, and treats the index as a General MIDI key only on a track with no
  kit table. An index the kit does not map resolves to `None`.
- **Guitar Pro output.** A document read from `.gp` is written into that file,
  so keep its nodes' `origin`; a document built in code is generated from Guitar
  Pro track templates, and settings it leaves open come back as Guitar Pro
  defaults. See [Guitar Pro compatibility](formats.md#guitar-pro-compatibility).

## Task map

| task | Rust API | `tabs` CLI |
| --- | --- | --- |
| read any supported file | `guitar_tabs::load(&bytes)` | — |
| read / write GP | `format::gp::Gp::read` / `Gp::write` | — |
| score overview | `inspect::summary`, `inspect::statistics` | `tabs info song.gp` |
| key and mode, with confidence | `inspect::determine_key` | — |
| chords per bar | `inspect::analyze_bar_chords` | — |
| find over-/under-full bars | `inspect::bar_integrity` | — |
| show tablature as text | `format::ascii::render_track(&doc, track, start, end)` | `tabs tab song.gp --start 3 --end 6` |
| transpose | `pitch::transpose`, `pitch::transpose_track`; `pitch::transpose_with` with `OffFretboard::Retune` retunes a track whose frets cannot follow | `tabs transpose in.gp out.gp -2 [--retune]` |
| retune | `pitch::retune_preserve_pitch`, `pitch::retune_preserve_fingering`; `pitch::restring` for another string count | `tabs retune …`; `tabs restring in.gp out.gp 35,40,45,50,55,59,64 [--adapt]`; `facade::file::restring` |
| slice / splice / append bars | `edits::slice`, `edits::splice`, `edits::append` | `tabs slice`, `tabs append` |
| section markers | `edits::set_section`, `edits::rename_section` | `tabs section` |
| techniques over a selection | `selection::set_technique`, `selection::clear_technique` | — |
| compare two versions | `diff::diff(&left, &right)` → `ScoreDiff` | `tabs diff a.gp b.gp` |
| export MIDI | `format::midi` (feature `midi`) | `tabs midi in.gp out.mid` |
| MIDI for a DAW: the score and one file per track, pitch shifted | `facade::export_midi`, `edits::remove_track` | `tabs export-midi in.gp out_dir --transpose -2 --json` |
| tab a MIDI transcription | `format::midi_import::import` (feature `midi`) | `tabs from-midi in.mid out.gp --track …` |
| tempo map for a DAW (reaper-mcp-rs `set_tempo_map`) | `Document::tempo_map`, `inspect::playback_order` | `tabs tempo-map song.gp --json` |
| add drums / bass / harmony | `facade::generation::{generate_drums, generate_bass, generate_harmony}` | `tabs harmonize in.gp out.gp 1 --steps 2` (harmony only) |
| write a riff from a spec | `facade::generation::write_riff` | — |
| arrange motifs into a song | `facade::generation::arrange` | — |
| assess a result | `facade::generation::assess_document`, `calibrate_document` | — |
| compare a result with a reference | `facade::generation::compare_documents` | — |
| GP bytes in, GP bytes out | `facade::file::*` (`transpose`, `generate_drums`, `assemble`, …) | — |
| serialize the model | `Document::to_json`, `Document::from_json` (feature `json`) | — |

Run `tabs` with no arguments for the full CLI usage. Add `--json` to any
command for one compact JSON document instead of text; `tabs diff --json` reports
the full `ScoreDiff` with one-based numbers. The fields are listed in the
[`tabs` README](https://github.com/CursedWay-Audio/guitar-tabs-rs/blob/main/extras/README.md#machine-readable-output).

## A minimal round trip

```rust,ignore
use guitar_tabs::{format::{ascii, gp::Gp}, pitch, ReadFormat, WriteFormat};

let mut doc = guitar_tabs::load(&std::fs::read("song.gp")?)?;
pitch::transpose(&mut doc, 2)?;
println!("{}", ascii::render_track(&doc, 0, 0, 3)?); // first track, bars 1–4
std::fs::write("out.gp", Gp::write(&doc)?)?;
```

Read the rendered tablature before calling a generated or edited result good:
metrics can pass while the music is wrong.

## Where to look next

- [Application API](api.md) — request and result types, diagnostics.
- [Generation](generation.md) — what each generator does and needs.
- [Formats](formats.md) — what each adapter reads and writes.
- [Architecture](architecture.md) — model invariants and design decisions.
