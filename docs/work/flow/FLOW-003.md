# FLOW-003 — The preview harness is rewritten for every visible change

- Kind: speed + quality
- Observed: `preview.html` and `src/__preview__/main.tsx` — about 90 lines of fixtures
  and IPC mocks — were written by hand eight times and deleted each time, as the
  skills ask; the capture script ran 20 times. Each wire-shape change (positions,
  activity, market, save slot) meant re-deriving the fixture from memory. The fixture
  once showed a passenger ship carrying cargo: nothing checks it against the types
  until it runs.
- Proposal: commit the harness — `preview.html` and `src/__preview__/` with one typed
  fixture per state, excluded from the production build — and add `just visual-proof
[states]`, which starts Vite, captures and stops it. A design proposal then adds a
  state or an overlay to a file that already type-checks.
- Costs: one small pull request; a fixture to keep in step with the wire types, which
  `tsc` will enforce. Protects: the rewrite, and proofs that drift from the real types.
