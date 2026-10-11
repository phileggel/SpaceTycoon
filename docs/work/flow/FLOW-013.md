# FLOW-013 — Bulk edits break on text a formatter has rewrapped

- Kind: speed
- Observed: the agent applies a round of review fixes as one script of exact-text
  replacements. About eight times in the batch a replacement no longer matched because
  `cargo fmt`, Biome or Prettier had rewrapped the line since it was last read, and the
  script stopped part-way — once silently leaving later edits unapplied.
- Verdict: **keep the practice, with its two safeguards as now**: every replacement
  asserts it matched exactly once, and text is re-read after a formatter has run.
