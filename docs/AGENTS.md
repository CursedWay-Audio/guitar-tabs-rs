# docs

Общие правила и команды находятся в [руководстве](../.agents/guide.md).

- `extras/` — supplementary crates; `docs/` — the mdBook; `examples/` — runnable examples.

- The `gp` writer must produce files Guitar Pro 8 opens. Before changing `src/format/gp/write.rs`, `instrument.rs` or the track templates, read [Guitar Pro compatibility](src/formats.md#guitar-pro-compatibility), and open a regenerated file in Guitar Pro after the change.

Для проверки используй команды из разделов Gate и Testing руководства.
