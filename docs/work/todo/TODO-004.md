# TODO-004 — (fullstack) — The Moon, a stronger engine and a deep-space engine

The shipyard offers three engines (Chemical, NTR, Plasma), all Mk I, and the world has
one line: there is nothing to progress to. Settled with the owner on 2026-10-11, on top
of TODO-007 (capabilities): a **mark** is a stronger generation of the same engine with
the same capabilities; a ship for the Moon is a different ship, which never climbs out of
Earth's gravity.

**User value:** the player has something to save credits for: a stronger engine for the
Earth shuttle, or a deep-space ship that opens the Moon and carries the station's water
ice on to it.

**Done when:** `assets/data/balance.json` holds the Plasma Mk II (Ad Astra AX-3 Helios
Mk II: power 4, atmospheric, 1 100 000) and a deep-space engine (Selene Drive SD-1 Tide
Mk I: power 2, deep space, 900 000); the world holds the Moon, 12 ticks from the station
each way, using 2 water ice a tick from a stock of 40, and the line "Station <-> Moon
Run", which needs deep space; a ship built with an engine that is not atmospheric is
delivered at the station, any other at Earth as now; the builder offers both engines and
previews the resulting ship; a deep-space ship takes the Moon run and is refused the
Earth shuttle, an atmospheric ship the reverse; a freighter on the Moon run earns the
price difference like any other; the rules extend the ship-builder spec (SHB) and are
covered by tests, the game session included.

**Design:** none

**Open questions:** none
