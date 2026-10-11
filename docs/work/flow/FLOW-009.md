# FLOW-009 — The release ships on tests and still images

- Kind: quality
- Observed: nobody ran the game during the batch. Ships gliding, a save and a load, a
  freighter delivering: each is proven by unit tests, a mocked canvas and screenshots
  of a mocked view. The agent may not start `just dev`; there is no E2E suite and none
  is wanted yet for a game at this stage.
- Proposal: a five-line smoke list in `docs/workflow.md`, run by the owner before
  `just release` — start, pick a speed and watch a ship move, build a freighter and
  see a delivery, save, quit, load. The agent prints it with the release ping.
- Costs: five minutes of the owner's per release. Protects: a release that starts.
