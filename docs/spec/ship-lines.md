# Business Rules — Ship Lines (LIN)

## Context

A **Line** is a fixed, cyclic itinerary of stops joined by routes — the
unit a player assigns a ship to. Once assigned, a ship shuttles the
Line's loop automatically (stop → leg → stop → leg → …), earning a
reward at each arrival, until the player removes it. This replaces the
prototype's one-shot per-route assignment with a continuous transport
service, and populates the `logistics` bounded context.

`Body` (a stop) and `Route` (a directed leg, with `duration_ticks` and the
capabilities it needs) are owned by `cartography`; this spec states what a route needs
(LIN-057) and changes nothing else of either. A Line is a
new `logistics` aggregate that sequences existing routes into a loop.

Each body has a fixed place in the world, in world units
(`docs/codex/conventions.md` § World units), loaded with the rest of the
reference data. LIN-025 and LIN-062 read it; the rules for those places
belong to the cartography spec, which does not exist yet.

---

## Entity Definition

### Line

A fixed, ordered, cyclic sequence of routes that a ship traverses
repeatedly. Reference data in V0 — players assign ships to Lines but do
not author Lines.

| Field       | Business meaning                                                                                                                            |
| ----------- | ------------------------------------------------------------------------------------------------------------------------------------------- |
| `id`        | Stable identifier for the Line.                                                                                                             |
| `name`      | Display name shown to the player.                                                                                                           |
| `route_ids` | Ordered list of the routes (legs) the Line traverses; the legs chain end-to-start and the last returns to the first, forming a closed loop. |

> A Line's **stops** are the origin bodies of its legs; the **capabilities
> it needs** are those any of its legs needs (LIN-055). Both are derived
> from `route_ids`, not stored.
>
> A route's own persisted fields are cartography's; the one this spec gives a
> meaning to is `requires`, the capabilities the route needs (LIN-057).

---

## Business Rules

### Eligibility and Initiation (010–019)

**LIN-010 — Assign a ship to a line (frontend + backend)**: A player assigns a ship to a Line with a single action; the ship then shuttles the Line's cycle automatically, with no further assignment needed per leg.

**LIN-011 — Assignment requires an idle ship located at a line stop (backend)**: Assignment is accepted only when the ship is idle and currently at one of the Line's stops; the ship joins the cycle starting from that stop's outgoing leg. A ship parked idle by unassignment is immediately eligible for re-assignment (no waiting tick).

**LIN-012 — A ship takes a Line only with every capability it needs (backend)**: Assignment is rejected with a specific error when the ship (SHB-013) does not have every capability the Line needs (LIN-055). The error names the capabilities the ship lacks, in the order of the Capability table (ship-builder spec). A Line that needs none is refused to no ship on this ground.

**LIN-013 — Reject assigning a ship already in motion (backend)**: Assignment is rejected with a specific error when the ship is not idle (already loading or in transit).

**LIN-014 — Reject assignment away from the line (backend)**: Assignment is rejected with a specific error when the ship's current body is not one of the Line's stops.

**LIN-015 — Lines are the only way to set a ship in motion (frontend + backend)**: A ship can be put into motion only by assigning it to a Line; single-leg route assignment is no longer offered.

**LIN-016 — Each idle ship reports its eligibility for every Line (backend)**: Each idle ship reports, for every Line, whether it may be assigned to it and, if not, the reason — by the rules that reject the assignment (LIN-012, LIN-014). When both apply, the missing capabilities are reported, as LIN-012 names them. A ship that is not idle reports no Line: it must be unassigned and come to rest first (LIN-013).

**LIN-017 — A line places no limit on concurrent ships (backend)**: Any number of eligible ships may run the same Line at once, each tracking its own position in the cycle independently; there is no per-line capacity limit.

**LIN-018 — A ship offers each Line it reports, with the reason when it cannot take it (frontend)**: Each ship offers every Line it reports (LIN-016) as an assign control named after the Line; using it assigns that ship. The control of a Line the ship may not take is disabled and shows the reason — wrong location, or the capabilities the ship lacks, by their display names. The frontend shows that verdict and judges neither eligibility nor the ship's activity. An assignment the view allowed can still be rejected when it is applied (LIN-012, LIN-013, LIN-014); the rejection reason is then shown to the player. The Line's name on the control and the body named in the wrong-location reason are the display names reported (LIN-028); the frontend looks up none. A capability is the exception: it is reported by its identifier and named from the interface's translations (ship-builder spec, Capability).

**LIN-019 — Each Line reports the ships running it (backend)**: Each Line reports the names of the ships that run it, in the order the ships joined the fleet.

### Auto-shuttle progression (020–029)

**LIN-020 — Embarkation dwell at each departure (backend)**: Before transit on any leg begins, the ship spends a fixed dwell loading at the departure stop (embarkation / turnaround / refuel). This is the only dwell. <!-- Amended by SHB-051: the dwell lasts `turnaround_ticks` (configured in `balance.json`, currently 4), not a single tick. -->

**LIN-021 — Transit along the current leg (backend)**: After the embarkation dwell, the ship is in transit along the current leg. <!-- Amended by SHB-021: transit duration is `ceil(leg base_travel × payload size ÷ engine power)` — speed shortens transit; it is no longer simply the leg's `duration_ticks`. -->

**LIN-022 — Automatic continuation at each arrival (backend)**: On arriving at a stop, an assigned ship immediately begins the next leg of the Line — entering the embarkation dwell at the arrival stop — with no player action.

**LIN-023 — Cyclic traversal (backend)**: After the Line's final leg, the ship continues from the Line's first leg, looping indefinitely while it remains assigned.

**LIN-024 — One step per tick on continuation (backend)**: When a ship arrives and begins its next leg's embarkation dwell within the same tick, its new leg's transit does not also advance on that tick (a freshly continued ship advances exactly one state-step per tick).

**LIN-025 — Each ship reports where it is (backend)**: A ship that is idle or loading is at the place of the body it is at. A ship in transit is on the straight line between the two bodies of its leg, measured from the body it left: as far along it as the ticks already travelled are to the ship's transit duration on that leg (SHB-021). The place uses that exact ratio, not the whole percent of LIN-026.

**LIN-026 — Each ship reports how much of its current leg it has travelled (backend)**: For a ship in transit, the figure is the ticks already travelled over the ship's transit duration on that leg (SHB-021), in whole percent, rounded down. A ship that is not in transit reports 0.

**LIN-027 — Each ship reports what it is doing, by display name (backend)**: A ship reports its activity with the display names to show: idle at a body; loading at a body before a leg, the leg given by its route's display name; or in transit from one body to another.

**LIN-028 — Line options carry the display names of their Line and body (backend)**: Each entry a ship reports for a Line (LIN-016) carries that Line's display name. The wrong-location reason (LIN-014) carries the display name of the body the ship is at.

**LIN-029 — A ship in transit reports its tick counts (backend)**: A ship in transit reports the ticks already travelled and its transit duration on that leg (SHB-021) — the pair its place (LIN-025) and its share (LIN-026) derive from.

### Reward (030–039)

**LIN-030 — Reward on each stop arrival (backend)**: Each time an assigned ship arrives at a stop (completes a leg), the player is credited the journey reward. The initial assignment and each departure do not award; only arrivals do. <!-- Amended by SHB-023: the reward is `payload size × base_fare` (config), not a single flat `JOURNEY_REWARD`. The per-tick maintenance (SHB-030/032) and per-leg fuel (SHB-033) debits net against it. -->

### Unassignment (040–049)

**LIN-040 — Unassign a ship (frontend + backend)**: A player removes a ship from its Line with a single action; the ship stops shuttling.

**LIN-041 — Unassign in transit finishes the current leg (backend)**: A ship unassigned while in transit completes its current leg, arrives (earning the arrival reward per LIN-030, as amended by SHB-023), and then parks idle at the arrival stop instead of continuing to the next leg. Until it parks it stays assigned to its Line.

**LIN-042 — Unassign while dwelling parks immediately (backend)**: A ship unassigned while in its embarkation dwell (loading, not yet departed) parks idle at that stop without departing.

**LIN-043 — Reject unassigning a free ship (backend)**: Unassigning a ship that is not currently assigned to any Line is rejected with a specific error.

**LIN-044 — Each ship reports the Line it runs (backend)**: Each ship reports the Line it runs, if any, with its display name. A ship that is to park on arrival still runs its Line (LIN-041) and reports it.

**LIN-045 — Unassign is offered only for a ship that can be unassigned (frontend)**: A ship reported as able to be unassigned (LIN-048) offers the unassign control; any other ship does not. The frontend shows that verdict and does not judge it from the ship's activity. An unassign the view allowed can still be rejected when it is applied (LIN-043); the rejection reason is then shown to the player.

**LIN-046 — Unassigning a ship that is already to park on arrival changes nothing (backend)**: Unassigning again a ship that was unassigned in transit and has not yet arrived (LIN-041) is accepted and has no further effect.

**LIN-047 — A ship unassigned in transit reports that it is to park on arrival (backend)**: A ship in transit whose unassign was accepted (LIN-041) reports that it is to park on arrival, from that moment until it parks. A ship that is not in transit reports that it is not.

**LIN-048 — Each ship reports whether it can be unassigned (backend)**: A ship reports that it can be unassigned exactly while it runs a Line and is not to park on arrival (LIN-047). The report is narrower than what is accepted: unassigning a ship that is to park on arrival is still accepted (LIN-046).

### Line definition and integrity (050–059)

**LIN-050 — A line must form a closed cycle (backend)**: A Line is valid only when each leg's destination is the next leg's origin and the final leg's destination is the first leg's origin; a Line that does not close into a loop is rejected as invalid when the world is loaded.

**LIN-051 — A line must have at least two legs (backend)**: A valid Line has two or more legs (a single-leg loop is not a meaningful itinerary and is rejected at load).

**LIN-052 — Lines are fixed reference data in V0 (backend)**: The set of Lines is fixed world data; V0 offers no player action to create, edit, or delete a Line. Authoring is deferred.

**LIN-053 — A line's routes must exist (backend)**: A Line whose `route_ids` references a route not present in the world is rejected as invalid when the world is loaded.

**LIN-054 — Each Line reports how many legs it has (backend)**: Each Line reports the number of legs in its cycle.

**LIN-055 — A Line needs what its legs need (backend)**: A Line needs every capability that any of its legs needs: a ship must be able to fly them all.

**LIN-056 — Each Line reports the capabilities it needs (backend)**: Each Line reports the capabilities it needs (LIN-055), in the order of the Capability table (ship-builder spec).

**LIN-057 — A route says the capabilities it needs (backend)**: Each route declares the capabilities a ship needs to fly it — any of them, or none. The routes between Earth and the Earth Space Station need `atmospheric`; those between the station and the Moon need `deep-space`.

**LIN-058 — A game does not start on a capability outside the set (backend)**: A game does not start when a route needs, or a catalog engine gives, a capability that is not in the Capability table (ship-builder spec). A saved game is covered by SAV-023.

---

### UX behavior (060–079)

**LIN-060 — Each Line shows its legs and the ships running it (frontend)**: A Line is presented with its display name, the number of legs it reports (LIN-054) and the ships running it (LIN-019), or a note that no ship runs it. A Line carries no assign control: assignment starts from a ship (LIN-018).

**LIN-061 — A ship running a Line shows its step in the cycle (frontend)**: A ship that runs a Line shows that Line and what it is doing — loading at a body before a leg, or in transit between two bodies with its progress along the leg. The progress bar is as long as the figure the ship reports (LIN-026); the frontend does not compute it. The Line and the activity are shown with the display names the ship reports (LIN-044, LIN-027); the frontend looks up none. The two tick counts beside the bar are the ones the ship reports (LIN-029).

**LIN-062 — The map draws each body and each ship where the backend reports it (frontend)**: The map places every body at its place, and brings every ship's marker, idle or not, to rest at the place the ship reports (LIN-025), one step after it is reported (ENG-026), all framed to fit the canvas. Apart from that glide, it works out no place of its own.

**LIN-063 — An idle ship shows where it is (frontend)**: An idle ship shows the display name of the body it reports being at (LIN-027).

**LIN-064 — A ship that is to park on arrival says so (frontend)**: A ship reported as to park on arrival (LIN-047) shows that notice where its unassign control was. The frontend shows that report and does not work it out from the ship's activity.

**LIN-065 — A Line shows what it needs (frontend)**: A Line shows the capabilities it reports needing (LIN-056), named from the interface's translations; a Line that needs none shows none. The frontend shows that report and works out none of it from the Line's legs.

**LIN-066 — The main view fits the window (frontend)**: The window cannot be made smaller than 1200 by 640. From that size up, the main view is a bar across the top, the map under it and a side panel at the right of the map, which fill the window exactly: the page never scrolls. The map takes all the room the bar and the panel leave. What is too long for the panel scrolls inside it, and nothing in it scrolls sideways. Before the first world is reported, a loading note stands in place of the map — or the rejection (LIN-069) when the world could not be asked for — and the panel is not shown.

**LIN-067 — The side panel shows the fleet, the market or the lines (frontend)**: The side panel has three tabs — the fleet, the market, the lines — and shows the one selected, from the mouse or the keyboard. The fleet is selected when the game opens; only the player changes the tab after that.

**LIN-068 — A ship's action keeps its place (frontend)**: The control that unassigns a ship, the notice that takes its place (LIN-064), the control that scraps it (SHB-063) and the confirmation it asks for are at the top right of the ship's row, whatever the length of what the row says.

**LIN-069 — A rejection is shown over the map (frontend)**: The main view's alert (LIN-018, LIN-045, SAV-062) is shown at the top of the map, under every tab, and moves nothing.

**LIN-070 — Changing tab keeps what was begun (frontend)**: A scrap waiting for its confirmation still waits for it when the player comes back to the fleet, and a tab is found scrolled where it was left.

**LIN-071 — The build control stays in sight (frontend)**: The control that opens the build view (SHB-060) is at the foot of the side panel under every tab, and hides nothing of the panel.

**LIN-072 — A body or a ship is chosen on the map (frontend)**: A click on a body chooses it and opens the market tab; a click on a ship chooses it and opens the fleet tab. A click on what is already chosen leaves it chosen and opens its tab again. One thing at most is chosen: a new choice replaces the one before, and after a click where the map shows neither a body nor a ship, nothing is chosen any more. Where a ship stands on a body, the ship's marker chooses the ship and the rest of the body chooses the body; of several ships in one place, the one drawn on top is chosen. The main button of the pointer chooses, as soon as it is pressed: a ship under way is chosen where it was pressed, however far it goes before the release.

**LIN-073 — What is chosen is marked on the map and in the panel (frontend)**: The chosen body or ship has a ring around it on the map, in the colour of the selection (`docs/asset-pipeline.md` § Palette), and its row is marked in its tab: the body's in the market (MKT-060), the ship's in the fleet. The row says nothing more than before. It is scrolled into sight once, when it becomes the one chosen, even in a tab left elsewhere (LIN-070). A body with no market has the ring only.

**LIN-074 — The panel chooses too (frontend)**: The name of a ship in the fleet and of a body in the market is a control that chooses it, from the mouse or the keyboard, with the same marks (LIN-073). Used on what is already chosen, it leaves nothing chosen. Assistive technology is told whether it is chosen.

**LIN-075 — A choice changes nothing in the game (frontend)**: What is chosen is known to the main view alone: the game is not told, and no ship, tick or speed changes.

**LIN-076 — A choice ends with what it names (frontend)**: A chosen ship that is scrapped is no longer chosen. Once the player confirms a load (SAV-061), nothing is chosen any more, even when the load is then rejected.

---

## Workflow

```
            assign  (idle ship at a stop, with every capability the Line needs)
                         │
                         ▼
   ┌────────────►  loading  (1-tick embarkation dwell at current stop)
   │                     │  +1 tick
   │                     ▼
   │             in transit  (current leg, duration_ticks)
   │                     │  +duration_ticks
   │                     ▼
   │             arrive at next stop  ──►  +reward (LIN-030)
   │                     │
   │        assigned?  ──┴── unassigned (LIN-041) ──►  parked idle
   │            │ yes
   └────────────┘  next leg in cycle (LIN-022/023)

   unassign while loading (LIN-042) ──► parked idle at that stop (no departure)
```

---

## UX Draft

### Entry Point

The existing main view. Each idle ship offers every Line, those it cannot
take disabled with a reason; a ship running a Line shows an unassign
control, or a notice that it is to park on arrival.

### Main Component

A bar across the top of the window — the title, what the save slot holds, the credits,
the tick, the speeds, Save and Load —, the map under it, and at its right a side panel
with the tabs Fleet, Market and Lines (LIN-066, LIN-067). In the fleet tab each ship is a row, its
action at the top right (LIN-068). An idle ship's row carries
an "Assign to a line" row: one button per Line, named after the Line,
disabled with its reason underneath when the ship cannot take it. A ship
running a Line shows that Line, its live status (current leg, dwell vs
transit) and an unassign button; once unassigned in transit, a notice that
it is to park on arrival takes the button's place (LIN-064). The lines tab lists each Line with its
number of legs, the capabilities it needs (LIN-065) and the ships running it.

### States

- **Chosen**: a body or a ship — an orange ring on the map, its row marked in its tab (LIN-073).
- **Empty**: a ship idle and unassigned — every Line it may take offers an enabled assign button; the others are disabled with a reason.
- **Loading / running**: a ship assigned — its row shows its position in the cycle and offers no Line; the Line lists it among its ships.
- **To park**: a ship unassigned in transit — its row keeps its Line and its progress, and shows that it is to park on arrival where the unassign control was.
- **Error**: a rejected assign or unassign surfaces the specific reason (wrong location, missing capabilities, ship busy, or not assigned).
- **Success**: assignment starts the shuttle visibly; each arrival ticks the credits up by the journey reward.

### User Flow

1. Player sees the ships idle at their stops and, on each, every Line — enabled when the ship may take it.
2. Player clicks a Line on the ship that should run it.
3. That ship begins shuttling automatically; credits rise on each arrival.
4. Player clicks the ship on the map: its row is marked in the fleet, whatever tab was open (LIN-072).
5. Player clicks unassign on a ship; it finishes its current leg, showing meanwhile that it is to park on arrival, and parks.

---

## Open Questions

- [x] LIN-042 — unassigning during the embarkation dwell parks the ship immediately at that stop (it has not committed to the leg).
- [x] Multiple ships per Line — allowed concurrently, each tracking its own position; no per-line capacity limit (LIN-017).
- [x] Assignment scope — keyed per ship; the player chooses which ship takes a Line (LIN-018).

None — all questions have been resolved.
