# FLOW-017 — Nothing plays a whole game session against the real backend

- Kind: quality
- Observed: every rule has its unit test, and no test plays the game: start, pick a
  speed, see a ship move, build a freighter, see a delivery pay, save, load and go on.
  Each step is proven alone, on a world built for it; what a player does in a row, with
  the real scheduler ticking between the commands, is run by nothing. The owner does not
  test (decision of 2026-10-11): proving that the game runs is the agent's.
- Proposal: one scripted session in the backend's tests, driving the real commands
  through `tauri::test::mock_app()` with the real scheduler and the real save file, in
  the order a player would, asserting what the snapshot shows after each step. It runs
  with `just check-full` and in CI, so every change is checked against a whole
  play-through.
- Costs: one test file and the seconds its ticks take. Protects: a change that breaks
  the game between two commands and passes every unit test.
