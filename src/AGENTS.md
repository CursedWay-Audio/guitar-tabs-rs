# src

Общие правила и команды находятся в [руководстве](../.agents/guide.md).

- `src/model.rs`, `src/edits.rs`, `src/selection.rs` — the immutable document model and deterministic edits.
- `src/format/` — one adapter per format, each behind a Cargo feature; the core builds with `thiserror` only.
- `src/generation/`, `src/inspect/`, `src/evaluation.rs` — generation, analysis and assessment; AI connectors are optional features and off by default.

- The `gp` writer must produce files Guitar Pro 8 opens. Before changing `src/format/gp/write.rs`, `instrument.rs` or the track templates, read [Guitar Pro compatibility](../docs/src/formats.md#guitar-pro-compatibility), and open a regenerated file in Guitar Pro after the change.

Для проверки используй команды из разделов Gate и Testing руководства.
