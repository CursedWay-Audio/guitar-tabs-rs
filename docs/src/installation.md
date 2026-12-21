# Installation

guitar-tabs needs Rust 1.89 or newer and is published on
[crates.io](https://crates.io/crates/guitar-tabs).

## As a library

```sh
cargo add guitar-tabs
```

or in `Cargo.toml`:

```toml
[dependencies]
guitar-tabs = "0.3"
```

To follow unreleased changes, depend on Git instead:
`guitar-tabs = { git = "https://github.com/CursedWay-Audio/guitar-tabs-rs" }`.

## Choosing features

The defaults cover the GP codec, the ASCII, HTML and PDF renderers, and the
generation and assessment modules. Everything else is opt-in:

| feature | adds | default |
| --- | --- | :-: |
| `gp` | GP7/8 read and write | yes |
| `gp3`, `gp4`, `gp5` | legacy Guitar Pro files, read only | yes |
| `gpx` | Guitar Pro 6 files, read only (needs `gp`) | yes |
| `ascii`, `html`, `pdf` | renderers | yes |
| `json` | versioned native JSON document format | yes |
| `drums`, `rhythm`, `harmony`, `riffs`, `arrangement`, `assessment` | generation and assessment | yes |
| `midi` | MIDI read and write | no |
| `musicxml` | MusicXML read and write | no |
| `wav` | PCM rendering through a SoundFont | no |
| `ai` | prompt construction and response validation, no network | no |
| `ai-anthropic`, `ai-openai-compatible`, `ai-gemini`, `ai-ollama` | HTTP connectors | no |

The smallest build is the model, inspection and edits alone, with `thiserror`
as the only dependency:

```toml
guitar-tabs = { version = "0.3", default-features = false }
```

Add features by name:

```sh
cargo add guitar-tabs --features midi,musicxml
```

## WebAssembly

The crate builds for `wasm32-unknown-unknown` with every feature except the HTTP
AI connectors (`ai-anthropic`, `ai-openai-compatible`, `ai-gemini`,
`ai-ollama`), which need a blocking HTTP client that the browser does not have;
enabling one there stops the build with a message saying so. CI builds both the
bare core and every other feature for wasm32.

Use the byte-oriented APIs in the browser: `guitar_tabs::load(&bytes)`,
`Gp::write(&doc)`, and `facade::file`, which takes and returns bytes. Three things
open paths and so compile but return an I/O error there, because the browser has
no file system: WAV rendering, which reads the SoundFont from a path
(`facade::render_wav`, `facade::file::render_wav`), and `FileDecisionStore` in the
AI decision workflow (use `MemoryDecisionStore` instead). With `ai`, supply your
own `RationaleProvider`, for example one that calls a model through `fetch` in
JavaScript.

```sh
rustup target add wasm32-unknown-unknown
cargo build --lib --release --target wasm32-unknown-unknown --features midi,musicxml
```

## The `tabs` command-line tool

The repository also ships `tabs`, a small CLI for everyday score chores
(`info`, `tab`, `diff`, `transpose`, `retune`, `slice`, `append`, `section`, `silence`, `drop-track`, `midi`, `export-midi`, `harmonize`, `from-midi`, `tempo-map`):

```sh
cargo install --git https://github.com/CursedWay-Audio/guitar-tabs-rs tabs
tabs info song.gp
tabs tab song.gp --start 3 --end 6
tabs info song.gp --json      # one compact JSON document, for scripts and agents
```
