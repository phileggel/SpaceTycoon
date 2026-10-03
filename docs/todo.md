# TODO

What is worth doing, and in what order (`docs/workflow.md` § 2). The owner sets the
`## Next` queue — `/whats-next` proposes it, the owner validates it. The agent works the
queue in order and removes an entry in the pull request that ships it.

## V0 — the loop runs and you can save it

2D interplanetary transport tycoon — _"Transport Tycoon light, in space"_. V0 proves one
ship moving one resource between two bodies on a closed economic loop. Anything beyond
V0 is out of scope until V0 ships and is judged.

**Setting**: near-future. Chemical shuttles handle the gravity well (surface ↔ low
orbit). High-thrust ferries handle deep-space legs (orbit ↔ Moon ↔ planets …). The
**Earth Space Station** is the transfer node between the two regimes — atmospheric craft
can't reach the Moon, vacuum-only ferries can't land on Earth. Ship **classes** are
tiered: `ferry < lunar < planetar < system < intergalactic`; progression = unlocking the
next tier.

| In V0                               | Out (after V0)                    |
| ----------------------------------- | --------------------------------- |
| Earth ↔ Moon, two bodies            | Solar / interstellar              |
| One ship                            | Fleet, ship classes               |
| One resource                        | Multiple resources                |
| One route, manual assign            | Automation, contracts             |
| Closed economic loop (price ↔ flow) | Markets, supply/demand simulation |
| Raw UI (functional, ugly OK)        | Polish, art passes, animations    |
| Save / load                         | Multi-slot UX, cloud sync         |
| Pause / play                        | Variable speed                    |

Already past the table: ships are built and scrapped, run cyclic lines, and the clock has
four speeds. The entries below are what V0 still lacks.

The Out column is not a list of entries: the owner turns one into an entry once V0 has
shipped and been judged. Also waiting until then: worker offload for heavy mutations
(ENG-050), which lands with the first mutation that needs it.

## Next

<!-- The queue: TODO-NNN / DEBT-NNN references in the order to work them, written as a -->
<!-- numbered list (`1. TODO-001`). The agent takes the first ready one, removes a -->
<!-- reference only in the pull request that ships its entry, and stops when the list -->
<!-- is empty. It adds or reorders only what the owner validated in /whats-next. -->

1. DEBT-006
2. DEBT-018
3. DEBT-019
4. TODO-003
5. DEBT-020
6. DEBT-021
7. TODO-005
8. DEBT-022
9. DEBT-002
10. DEBT-005
11. TODO-001
12. TODO-002

---

<!-- Entries: `## TODO-NNN — (domain) — title`. Ids are permanent, never renumbered, never -->
<!-- reused; next free: TODO-006. Every entry ends with **User value:**, **Done when:**, -->
<!-- **Design:** (`none`, `proposed (screenshots/design/…)` or `validated`) and -->
<!-- **Open questions:** (`none` or a `- [ ]` list). An entry is ready when queued, both -->
<!-- texts are written, Design is `none` or `validated`, and no question is open. -->

## TODO-001 — (fullstack) — Save and load a game

V0 is "the loop runs and you can save it", and nothing persists today:
`use_cases/save_game` and `use_cases/load_game` are empty modules. The persistence
decision is locked (`ARCHITECTURE.md` § Locked decisions): a `serde_json` snapshot of
`World` plus a `version: u32`, written atomically (tempfile + rename) to Tauri's
`app_data_dir()`, one file per slot. Saving is manual and V0 has one slot: nothing is
written on quit. The intent log (ENG-024) is not part of this entry; a snapshot save does
not need it.

**User value:** the player quits and later finds the world — ships, credits, clock —
where they left it.

**Done when:** the player saves by hand, to a single slot: a save writes the world
snapshot and its version atomically to the app data folder, and nothing is saved
automatically; a load restores it and the scheduler resumes from the saved tick, paused; a
snapshot with an unknown version, or an unreadable one, is refused with a typed error
and the running world is untouched; the rules are in a spec with its trigram
registered; Rust tests cover the round trip, the refusals and the atomic write; the UI
offers save and load.

**Design:** none

**Open questions:** none

---

## TODO-002 — (fullstack) — One resource trades on a closed loop between two bodies

The `economy` context holds `Credits` and nothing else; a ship earns a size-scaled fare
whatever it carries. V0's point is a closed loop where price answers flow: one resource,
a stockpile and a price at each end, a naive equilibrium. The resource is **water ice**.
A freight payload earns from the price difference between where it loaded and where it
delivered; a passenger payload keeps today's fare.

**User value:** carrying water ice moves its price at both ends, so the player sees the
market answer their freighter and has a reason to choose a route.

**Done when:** each body holds a stockpile and a price for water ice; a freight delivery
moves stock from one body to the other and both prices respond; a freight ship earns the
price difference of what it delivered, and a passenger ship still earns its size-scaled
fare; the rules are in a spec with its trigram
registered and every rule is covered by Rust tests; the ledger shows stock and price per
body.

**Design:** none

**Open questions:** none

---

## TODO-003 — (fullstack) — Choose which ship runs a line

The player can build several ships, but assigning to a line always takes the first one.
The rules already allow several ships on one line, each at its own position (LIN-017).

**User value:** with more than one ship, the player decides which ship runs which line.

**Done when:** assigning names the ship; two ships run the same line at once, each
keeping its own position and earning its own fares; a ship that cannot run the line is
refused with the reason shown; Rust and Vitest tests cover each clause.

**Design:** none

**Open questions:** none

---

## TODO-004 — (fullstack) — Engine marks beyond Mk I and a higher tier to unlock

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

---

## TODO-005 — (frontend) — Ships glide at constant speed between ticks

On the space view a ship eases toward its next position every frame, so it surges and
slows with each 1–4 Hz tick. The engine spec (ENG-025) names interpolation across the
known tick interval as the refinement.

**User value:** ship movement looks continuous at every speed, instead of pulsing with
the clock.

**Done when:** a ship marker moves linearly across the measured interval between two
ticks; a long pause or a first departure neither makes it jump nor crawl; the
interpolation is a pure function with unit tests; `docs/spec/engine.md` describes the
shipped behaviour.

**Design:** none

**Open questions:** none
