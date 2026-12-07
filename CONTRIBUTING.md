# Contributing

## Quick start

```sh
git clone https://github.com/CursedWay-Audio/guitar-tabs-rs
cd guitar-tabs-rs
just check          # fmt, clippy, tests, docs — runs in seconds
```

Without `just`, the same gate is `cargo fmt --all -- --check`,
`cargo clippy --all-targets --all-features -- -D warnings`,
`cargo test --all-features` and `cargo doc --no-deps --all-features`.

## The short version

- `main` is protected. Every change lands through a pull request that passes
  the full gate.
- Commit messages follow Conventional Commits; releases are cut from them.
- Tests are co-located in sibling `_test.rs` files and read no files from disk;
  `guitar_tabs::fixtures` generates what they need.
- Every test must assert something that *changes* when the feature under test is
  silently dropped. A note count does not.
- Public items are documented; `cargo doc` runs with warnings denied.

## Fuzzing

The GP, legacy GP3/4/5, GPX, MusicXML and MIDI readers have [cargo-fuzz](https://rust-fuzz.github.io/book/cargo-fuzz.html)
targets in `fuzz/` (`gp_read`, `legacy_read`, `gpx_read`, `musicxml_read`, `midi_read`). They need a nightly toolchain:

```sh
cargo install cargo-fuzz --locked
cd fuzz
cargo +nightly fuzz run midi_read corpus/midi -- -max_total_time=60 -rss_limit_mb=2048
```

`fuzz/corpus/<format>` holds the small seed files; libFuzzer adds new inputs to the first
corpus directory, so fuzz from a scratch copy and do not commit what it generates. A panic, a
hang or running out of memory is a bug: open an issue, add a regression test with the minimised
input (`cargo fuzz tmin`) and fix the reader. A returned `Err` is fine. CI runs each target
for 60 seconds on pull requests that touch `src/format/` or `fuzz/`, and for 10 minutes every
week (`fuzz.yml`, not a required check).

## What belongs here

Model, codecs, deterministic edits, and style-neutral generation and
assessment. Ask:

> Can this be specified without naming a genre, a band, or a statistic measured
> over a collection of music?

If not, it belongs in the calling application. See [ROADMAP.md](https://github.com/CursedWay-Audio/guitar-tabs-rs/blob/main/ROADMAP.md).

Read [CONTENT-POLICY.md](https://github.com/CursedWay-Audio/guitar-tabs-rs/blob/main/CONTENT-POLICY.md) before adding any file: no
third-party musical content and no copyrighted reference texts, ever.

## License of contributions

The project is dual-licensed under [MIT](https://github.com/CursedWay-Audio/guitar-tabs-rs/blob/main/LICENSE-MIT) or
[Apache-2.0](https://github.com/CursedWay-Audio/guitar-tabs-rs/blob/main/LICENSE-APACHE), at your option. Unless you explicitly state
otherwise, any contribution you submit for inclusion is dual-licensed the same
way, without additional terms or conditions.
