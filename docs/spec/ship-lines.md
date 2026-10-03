# Business Rules — Ship Lines (LIN)

## Context

A **Line** is a fixed, cyclic itinerary of stops joined by routes — the
unit a player assigns a ship to. Once assigned, a ship shuttles the
Line's loop automatically (stop → leg → stop → leg → …), earning a
reward at each arrival, until the player removes it. This replaces the
prototype's one-shot per-route assignment with a continuous transport
service, and populates the `logistics` bounded context.

`Body` (a stop) and `Route` (a directed leg, with `duration_ticks` and
`min_tier`) are owned by `cartography` and reused unchanged. A Line is a
new `logistics` aggregate that sequences existing routes into a loop.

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

> A Line's **stops** are the origin bodies of its legs; its **required
> tier** is the highest `min_tier` among its legs. Both are derived from
> `route_ids`, not stored.

---

## Business Rules

### Eligibility and Initiation (010–019)

**LIN-010 — Assign a ship to a line (frontend + backend)**: A player assigns a ship to a Line with a single action; the ship then shuttles the Line's cycle automatically, with no further assignment needed per leg.

**LIN-011 — Assignment requires an idle ship located at a line stop (backend)**: Assignment is accepted only when the ship is idle and currently at one of the Line's stops; the ship joins the cycle starting from that stop's outgoing leg. A ship parked idle by unassignment is immediately eligible for re-assignment (no waiting tick).

**LIN-012 — Tier eligibility spans every leg (backend)**: Assignment is rejected with a specific error when the ship's class tier rank is below the Line's required tier (the highest `min_tier` among its legs) — a ship must be able to fly every leg of the Line.

**LIN-013 — Reject assigning a ship already in motion (backend)**: Assignment is rejected with a specific error when the ship is not idle (already loading or in transit).

**LIN-014 — Reject assignment away from the line (backend)**: Assignment is rejected with a specific error when the ship's current body is not one of the Line's stops.

**LIN-015 — Lines are the only way to set a ship in motion (frontend + backend)**: A ship can be put into motion only by assigning it to a Line; single-leg route assignment is no longer offered.

**LIN-016 — Per-line eligibility is presented to the player (frontend + backend)**: For the player's ship, each Line is presented as eligible or ineligible.

**LIN-017 — A line places no limit on concurrent ships (backend)**: Any number of eligible ships may run the same Line at once, each tracking its own position in the cycle independently; there is no per-line capacity limit. (V0 has a single ship, so this is not yet exercised.)

**LIN-018 — Ineligible lines show the reason (frontend)**: An ineligible Line shows the specific reason — wrong location, insufficient tier, or ship busy — consistent with the rejection rules above.

### Auto-shuttle progression (020–029)

**LIN-020 — Embarkation dwell at each departure (backend)**: Before transit on any leg begins, the ship spends a fixed dwell loading at the departure stop (embarkation / turnaround / refuel). This is the only dwell. <!-- Amended by SHB-051: the dwell lasts `turnaround_ticks` (configured in `balance.json`, currently 4), not a single tick. -->

**LIN-021 — Transit along the current leg (backend)**: After the embarkation dwell, the ship is in transit along the current leg. <!-- Amended by SHB-021: transit duration is `ceil(leg base_travel × payload size ÷ engine power)` — speed shortens transit; it is no longer simply the leg's `duration_ticks`. -->

**LIN-022 — Automatic continuation at each arrival (backend)**: On arriving at a stop, an assigned ship immediately begins the next leg of the Line — entering the embarkation dwell at the arrival stop — with no player action.

**LIN-023 — Cyclic traversal (backend)**: After the Line's final leg, the ship continues from the Line's first leg, looping indefinitely while it remains assigned.

**LIN-024 — One step per tick on continuation (backend)**: When a ship arrives and begins its next leg's embarkation dwell within the same tick, its new leg's transit does not also advance on that tick (a freshly continued ship advances exactly one state-step per tick).

### Reward (030–039)

**LIN-030 — Reward on each stop arrival (backend)**: Each time an assigned ship arrives at a stop (completes a leg), the player is credited the journey reward. The initial assignment and each departure do not award; only arrivals do. <!-- Amended by SHB-023: the reward is `payload size × base_fare` (config), not a single flat `JOURNEY_REWARD`. The per-tick maintenance (SHB-030/032) and per-leg fuel (SHB-033) debits net against it. -->

### Unassignment (040–049)

**LIN-040 — Unassign a ship (frontend + backend)**: A player removes a ship from its Line with a single action; the ship stops shuttling.

**LIN-041 — Unassign in transit finishes the current leg (backend)**: A ship unassigned while in transit completes its current leg, arrives (earning the arrival reward per LIN-030, as amended by SHB-023), and then parks idle at the arrival stop instead of continuing to the next leg.

**LIN-042 — Unassign while dwelling parks immediately (backend)**: A ship unassigned while in its embarkation dwell (loading, not yet departed) parks idle at that stop without departing.

**LIN-043 — Reject unassigning a free ship (backend)**: Unassigning a ship that is not currently assigned to any Line is rejected with a specific error.

**LIN-044 — Each ship reports its Line and whether it can be unassigned (backend)**: Each ship reports the Line it runs, if any, and whether it can be unassigned right now: exactly while it runs a Line, by the same rule that rejects unassigning a free ship (LIN-043). A ship unassigned in transit (LIN-041) stays assigned to its Line until it arrives and parks: until then it still reports that Line and can be unassigned.

**LIN-045 — Unassign is offered only for a ship that can be unassigned (frontend)**: A ship reported as able to be unassigned (LIN-044) offers the unassign control; any other ship does not. The frontend shows that verdict and does not judge it from the ship's activity.

**LIN-046 — Unassigning a ship already finishing its leg changes nothing (backend)**: Unassigning again a ship that was unassigned in transit and has not yet arrived (LIN-041) is accepted and has no further effect.

### Line definition and integrity (050–059)

**LIN-050 — A line must form a closed cycle (backend)**: A Line is valid only when each leg's destination is the next leg's origin and the final leg's destination is the first leg's origin; a Line that does not close into a loop is rejected as invalid when the world is loaded.

**LIN-051 — A line must have at least two legs (backend)**: A valid Line has two or more legs (a single-leg loop is not a meaningful itinerary and is rejected at load).

**LIN-052 — Lines are fixed reference data in V0 (backend)**: The set of Lines is fixed world data; V0 offers no player action to create, edit, or delete a Line. Authoring is deferred.

**LIN-053 — A line's routes must exist (backend)**: A Line whose `route_ids` references a route not present in the world is rejected as invalid when the world is loaded.

---

## Workflow

```
            assign  (idle ship at a stop, tier satisfies every leg)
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

The existing main view. For the player's ship, each Line is shown with
an assign control; the ship's current Line shows an unassign control.

### Main Component

The main panel, extended with a per-Line list. Each Line row shows its
name, its stops, and an assign button (or a disabled button with a
reason when ineligible). When the ship is running a Line, that Line
shows its live status (current leg, dwell vs transit) and an unassign
button.

### States

- **Empty**: ship idle and unassigned — every eligible Line offers an enabled assign button; ineligible Lines are disabled with a reason.
- **Loading / running**: ship assigned — the active Line shows the ship's current position in the cycle; other Lines' assign buttons are disabled (ship busy).
- **Error**: a rejected assign or unassign surfaces the specific reason (wrong location, insufficient tier, ship busy, or not assigned).
- **Success**: assignment starts the shuttle visibly; each arrival ticks the credits up by the journey reward.

### User Flow

1. Player sees the ship idle at a stop and the available Lines.
2. Player clicks assign on an eligible Line.
3. The ship begins shuttling automatically; credits rise on each arrival.
4. Player clicks unassign; the ship finishes its current leg and parks.

---

## Open Questions

- [x] LIN-042 — unassigning during the embarkation dwell parks the ship immediately at that stop (it has not committed to the leg).
- [x] Multiple ships per Line — allowed concurrently, each tracking its own position; no per-line capacity limit (LIN-017).
- [x] Assignment scope — keyed per ship; V0 has one ship (`ship1`) but the rules carry no single-ship special-casing.

None — all questions have been resolved.
