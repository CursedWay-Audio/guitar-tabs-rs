# Changelog

All notable changes are recorded here. Releases are cut from Conventional
Commits with `git-cliff`; see [releases](docs/src/releases.md).

## v0.17.0 - 2026-12-31

### Breaking Changes
- From-midi chord shapes, keyswitch palm mutes and dropping unplayable notes (#218) (3b7c90e)

## v0.16.0 - 2026-12-26

### Breaking Changes
- Keep the written accidental count, import MIDI velocities, faster .gp load (#209) (5d28941)


### Features
- Write only the edits between a baseline and a current document (#211) (e91ada0)

## v0.15.0 - 2026-12-25

### Breaking Changes
- Per-bar key signatures; keep heavy accents from GP3-5 (#206) (082f9b5)

## v0.14.0 - 2026-12-24

### Breaking Changes
- Keep what the model does not hold when saving an edited file (#195) (b2d728d)


### Bug Fixes
- Old spellings, moved chords and an empty master track when writing into the source (#196) (0327550)


### Performance
- Parse only the rows a save looks into (#198) (d0abad5)

## v0.13.0 - 2026-12-22

### Features
- Read and write chord diagrams (#187) (a31e108)
- Restring command and file facade (#188) (86bd71d)
- Report automations and stylesheets the .gp reader drops (#189) (dcb4ee4)
- Report elements the reader drops (#190) (6857df7)
- Read and write automations, stylesheets and extended properties (#192) (01a2018)

## v0.12.0 - 2026-12-21

### Bug Fixes
- One rule for percussion tracks and drum kit indexes (#166) (30e41f8)
- Grace beats take no bar time in integrity, edits, layout and arrangement (#168) (0b19d61)
- Report the effect spellings real files use; write the Harmonic enable property (#172) (45677dc)
- Read and write alternate endings as GP7/8 spell them (#173) (8c45f03)
- Map master-bar bars to staves, not tracks; count the staves left out (#174) (f6d2a95)
- Read let-ring set on a GPIF beat (#175) (7bfad77)
- Handle grace notes in format exports (#176) (f3fed09)
- Preserve grace timing across rests (#177) (ec9969f)


### Features
- Tabs tempo-map --json for DAW import (#165) (19d9e6f)
- Retuning and the GPX reader count the track capo (#170) (6795bb8)
- Read and write the pick-stroke direction of a beat (#171) (f6d5a9c)
- Export-midi and harmonize subcommands (#179) (a0cc6b7)
- Write linear tempo changes as ramps (#178) (23b0bad)
- Retune a track whose frets cannot follow a transposition (#181) (3c0b5a0)
- Caller-supplied percussion map for export (#180) (20803f6)
- Restring a track to another string count (#183) (5fa46a9)
- Report dropped MIDI metadata (#184) (da49a29)

## v0.11.0 - 2026-12-20

### Breaking Changes
- Record a missed API break with a breaking follow-up commit (#164) (9f88476)


### Bug Fixes
- Preserve heavy accents and tremolo picking (#160) (95caf9b)
- Saturate <alter> so a huge value cannot overflow (#161) (44f5cec)

## v0.10.1 - 2026-12-16

### Bug Fixes
- Write the entries Guitar Pro 8 needs for scores built from scratch (#140) (dd31f42)

## v0.10.0 - 2026-12-15

### Bug Fixes
- Preserve note accents and ghost marks in GPIF (#130) (54d0ac2)
- Report unsupported GPIF techniques (#133) (4c45e14)


### Features
- Tabs from-midi builds a Guitar Pro score from a MIDI transcription (#136) (534694f)

## v0.9.0 - 2026-12-12

### Features
- Write and read the score key in GPIF (#121) (312db1a)
- Track.capo, written and read as CapoFret in GPIF (#122) (4038d5f)
- Read and write grace notes in GPIF (#124) (5245967)

## v0.8.0 - 2026-12-07

### Features
- Track lyrics with beat-level query; GP, MusicXML, MIDI and ASCII support (#117) (7f853ed)

## v0.7.0 - 2026-12-07

### Features
- MusicalMode::diatonic_step and a public roman_numeral (#113) (0302c0e)
- Motif_for_range fingerprints a caller-chosen riff range (#114) (f0a119e)

## v0.6.0 - 2026-12-07

### Bug Fixes
- Default regenerated scores to 150% zoom (#102) (7d48b2b)
- Reconcile part configuration after track edits (#100) (61dcf64)
- Spell harmonic kinds in an <HType> child (#104) (cd0b4f0)
- Do not panic on a bar reference past the last track (#106) (db452eb)
- Serde_json 1.0.157 for RUSTSEC-2026-0649 and -0650 (#111) (1f36ea9)


### Features
- Read GP3, GP4, GP5 and GPX files (#108) (6aa5f66)

## v0.5.2 - 2026-12-06

### Bug Fixes
- Point crate metadata and docs at CursedWay-Audio/guitar-tabs-rs (#99) (f8f0f81)

## v0.5.1 - 2026-12-06

### Bug Fixes
- Write regenerated files that Guitar Pro 8 opens (#91) (235353a)

## v0.5.0 - 2026-12-06

### Breaking Changes
- Rename the crate to guitar-tabs (#82) (b369053)


### Bug Fixes
- Bump minor for breaking changes in 0.x and refuse 1.0 without STABLE (#86) (62714f1)

## v0.4.0 - 2026-12-04

### Features
- Tempo map, voices, velocity and DAW import examples (#63) (7ce066f)

## v0.3.0 - 2026-11-30

### Bug Fixes
- Keep the checkout clean so cargo publish runs (#60) (ce91baa)


### Features
- Diff API for two versions of a score; tabs diff shows the differences (#56) (a5547f3)
- Compare a result with a reference in one call (#59) (798ae10)
- WebAssembly build checked in CI (#58) (971a731)

## v0.2.1 - 2026-11-30

### Bug Fixes
- Every feature compiles on its own (#39) (ee3226a)

## v0.2.0 - 2026-11-30

### Bug Fixes
- Retune returns InvalidSelection for a track outside the document (#19) (901de7d)
- An assert pattern needs a word boundary (#21) (b61ecf3)


### Features
- Machine-readable --json output (#29) (1b1f17c)

## 0.1.1 - 2026-11-22

### Bug fixes

- Build against `zip` 2.6, which a dependent resolves without the lockfile;
  0.1.0 failed to compile there. CI now also tests with the newest compatible
  dependencies.

### Changes

- Minimum supported Rust version is 1.88 for every feature (was 1.85 for all
  but the AI connectors); the newest compatible dependencies need it.

## 0.1.0 - 2026-11-22

### Features

- Initial public release: GP7/8, MIDI and MusicXML codecs; ASCII, HTML, PDF and
  WAV renderers; inspection; deterministic edits; style-neutral generation,
  arrangement and assessment; optional AI connectors for Anthropic,
  OpenAI-compatible services, Gemini and Ollama, configured through `AiConfig`.

### Bug fixes

- `EditError`, `PitchError` and `SelectionError` implement `std::error::Error`,
  so they propagate with `?` (#4).
- Index-free iteration in five loops flagged by clippy on Rust 1.100 (#1).

### Documentation

- Every public item is documented and `missing_docs` is enforced (#4).
- The tabslib book and API reference on GitHub Pages (#5).

### Licensing

- Dual-licensed under MIT OR Apache-2.0 (#3).
