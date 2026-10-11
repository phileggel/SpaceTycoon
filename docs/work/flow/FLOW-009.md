# FLOW-009 — The release ships on tests and still images

- Kind: quality
- Observed: nobody ran the game during the batch. Ships gliding, a save and a load, a
  freighter delivering: each is proven by unit tests, a mocked canvas and screenshots
  of a mocked view. The agent may not start `just dev`; there is no E2E suite and none
  is wanted yet for a game at this stage.
- Decision (owner, 2026-10-11): no smoke list run by the owner — the owner does not
  test; development and testing are the agent's.
- Proposal: the built game is launched and driven through its window by WebDriver
  (`/setup-e2e`, `docs/e2e-rules.md`): the session of FLOW-017, played on the real
  interface, failing on any error the window or the backend reports. It runs in CI.
- Costs: the WebDriver dev dependencies, a CI job of a few minutes, a suite to keep in
  step with the interface. Protects: a release that starts, and a window that shows what
  the backend sends.
