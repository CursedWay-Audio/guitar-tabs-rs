# src/format

See shared rules and commands in the [project guide](../../.agents/guide.md).

- `src/format/` — one adapter per format, each behind a Cargo feature; the core builds with `thiserror` only.

- The core must not depend on a format adapter (`just core-only` checks it).
- The `gp` writer must produce files Guitar Pro 8 opens. Before changing `src/format/gp/write.rs`, `instrument.rs` or the track templates, read [Guitar Pro compatibility](../../docs/src/formats.md#guitar-pro-compatibility), and open a regenerated file in Guitar Pro after the change.

Use the verification commands in the linked guide.
