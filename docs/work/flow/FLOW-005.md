# FLOW-005 — The patch-coverage gate found what the coverage rule exempts

- Kind: quality
- Observed: gh#22 changed four lines of Tauri command wrappers; `codecov/patch` refused
  it at 25 %, then at 70 %, against a target of 82 %: two extra CI rounds. The
  wrappers are "pass-through", which the owner's coverage rule exempts — and there is
  no `codecov.yml`, so the gate knows no exemption. The way out was better than an
  exemption: `tauri::test::mock_app()` hands a command its `State`, so the wrappers
  got real tests, and every command added since was tested the same way.
- Verdict: **keep the gate as it is.** One line in `docs/backend-rules.md`: a command is
  tested through `tauri::test::mock_app()`; a wrapper is not exempt.
