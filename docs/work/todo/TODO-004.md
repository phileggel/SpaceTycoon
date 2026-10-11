# TODO-004 — (fullstack) — Engine marks beyond Mk I and a higher tier to unlock

The shipyard offers three engines (Chemical, NTR, Plasma), all Mk I and all ferry tier:
there is nothing to progress to. This is for after V0 — the V0 table above leaves ship
classes out.

**User value:** the player has something to save credits for: a better mark of an engine,
or an engine of the next tier that opens lines a ferry cannot run.

**Done when:** `assets/data/balance.json` holds at least one engine beyond Mk I and one
above ferry tier, each with its cost and power; the builder offers them and previews the
resulting ship; a line that requires the higher tier accepts a ship fitted with it; the rules extend the
ship-builder spec (SHB) and are covered by tests.

**Design:** none

**Open questions:** none
