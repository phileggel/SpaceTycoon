# Business Rules — Ship Builder (SHB)

## Context

A **Ship** is assembled from exactly one **Engine** block and one
**Payload** block. The engine provides drive power (which determines
speed) and the capabilities that say which lines the ship may take; the payload carries
passengers or freight (which determines capacity, mass, and per-transit
revenue). Building a ship debits credits up front, and once built a ship
incurs an ongoing operating economy — per-tick maintenance that rises as
its blocks age, plus per-leg fuel that scales with engine power. This is
the first feature to populate the `fleet` bounded context (ship
composition + the capabilities its engine gives) and it extends the `economy`
context with operating costs alongside the existing journey reward.

This feature **amends rules of the `logistics`, `engine` and `save-game` specs** to absorb the richer
time and performance model — see the Cross-spec amendments note under
Business Rules. All tunable values live in boot-loaded world
configuration so the economy can be balanced without code changes.

---

## Entity Definition

### Ship

A vessel assembled from one engine and one payload, operated by the
player across lines. Extends the existing prototype ship.

| Field     | Business meaning                                                            |
| --------- | --------------------------------------------------------------------------- |
| `engine`  | The engine block fitted to the ship; sets its power and capabilities.       |
| `payload` | The payload block fitted to the ship; sets its capacity, mass, and revenue. |

> The ship's **capabilities** (which lines it may take) are those of its
> engine, not stored separately. Existing fields (`id`, `name`, `state`) are unchanged.

### Engine

A propulsion block chosen from a fixed catalog. A **mark** is a generation of
an engine: a later mark of the same engine has more power and the same
capabilities. The catalog holds atmospheric engines and one deep-space engine.

| Field          | Business meaning                                                                   |
| -------------- | ---------------------------------------------------------------------------------- |
| `brand`        | Manufacturer name shown to the player (flavor).                                    |
| `model`        | Model designation shown to the player (flavor).                                    |
| `mark`         | Generation of the engine (`Mk I`, `Mk II`); a later mark has more power.           |
| `power`        | Drive rating; higher power moves the ship faster and burns more fuel.              |
| `capabilities` | What the engine lets a ship do: any of the capabilities, or none (see Capability). |
| `build_cost`   | Credits charged to fit this engine when a ship is built.                           |
| `age`          | Time in service since the ship was built; drives rising maintenance.               |

### Capability

What a ship can do. The set is closed and ordered as listed here; that order
is the one every report of capabilities follows.

| Capability    | Shown as    | Meaning                                            |
| ------------- | ----------- | -------------------------------------------------- |
| `atmospheric` | Atmospheric | Flies between a body's surface and its orbit.      |
| `deep-space`  | Deep space  | Flies between bodies, beyond the orbit of the one. |

> A capability is reported by its identifier; the interface names it from its
> own translations (the "Shown as" column), as it does a payload's type.

### Payload

A cargo block chosen from a fixed catalog, carrying either passengers or
freight.

| Field          | Business meaning                                                       |
| -------------- | ---------------------------------------------------------------------- |
| `payload_type` | Whether the bay carries passengers or freight.                         |
| `size`         | Capacity/mass step (1–3); larger carries more but is heavier (slower). |
| `capacity`     | How much the bay can carry: a freighter's hold, in units (MKT-031).    |
| `mass`         | The bay's contribution to ship mass (equals `size`); slows the ship.   |
| `build_cost`   | Credits charged to fit this payload when a ship is built.              |
| `age`          | Time in service since the ship was built; drives rising maintenance.   |

> Engine and payload form a fixed reference catalog in V1 — the player
> selects among them but does not author new blocks. A passenger payload
> earns a fare (SHB-023); a freight payload earns the price difference of
> what it delivers (MKT-034).
>
> A ship's fitted engine and payload are identified by their catalog
> entry; their static attributes (power, capabilities, size, capacity, mass,
> build cost…) are resolved from that catalog, while each fitted block
> carries its own `age` as in-service state. The catalog remains the
> single source of truth for static attributes — a fitted block is a
> catalog reference plus age, not an independent copy.

---

## Business Rules

### Building (010–019)

**SHB-010 — Build a ship from one engine and one payload (frontend + backend)**: The player assembles a new ship by choosing exactly one engine and one payload from the catalog; the assembled ship is created idle and unassigned.

**SHB-011 — Build cost is the sum of the chosen blocks, debited up front (backend)**: On building, credits are reduced by the engine's build cost plus the payload's build cost.

**SHB-012 — A build is rejected when credits are insufficient (backend)**: When current credits are below the combined build cost, the build is rejected with a specific error and no ship is created. (The preview reports the same condition before the build is attempted — SHB-017; showing it to the player is SHB-061.)

**SHB-013 — A ship has the capabilities its engine gives (backend)**: A ship has exactly the capabilities of its engine — any of them, or none — and they govern the lines it may take (LIN-012).

**SHB-014 — The block catalog is fixed reference data in V1 (backend)**: The set of available engines and payloads is fixed world reference data; the player chooses among them but cannot create, edit, or remove catalog entries.

**SHB-015 — A new ship is delivered where its engine can be (backend)**: A freshly built ship is placed idle and unassigned at the body whose id is `earth` when its engine gives `atmospheric`, and at the body whose id is `earth-station` otherwise: a ship that cannot climb out of Earth's gravity is built in orbit.

**SHB-016 — The player starts with a pre-built baseline ship (backend)**: At world load the player owns one ship pre-assembled from the baseline engine (the power-1 Chemical Mk I) and a passenger payload of size 1; its blocks begin at age zero. It is granted directly at world load — not built via SHB-010 — and is therefore exempt from the up-front build debit (SHB-011).

**SHB-017 — Preview a candidate build (backend)**: Given a candidate engine and payload, the system reports the resulting ship's derived speed, payload capacity, combined build cost, and operating costs (per-tick maintenance and per-leg fuel) without creating a ship or charging credits, together with whether the candidate can be built right now and, if not, why. In V1 the only reason is insufficient credits, by the same rule that rejects the build (SHB-012): current credits are below the combined build cost. The builder preview (SHB-060) consumes this; the frontend mirrors no derivation of its own.

**SHB-018 — Each ship reports its capabilities (backend)**: Each ship reports the capabilities it has (SHB-013), in the order of the Capability table.

**SHB-019 — Each catalog engine reports the capabilities it gives (backend)**: Each catalog engine reports the capabilities it gives, in the order of the Capability table.

### Composition and performance (020–029)

**SHB-020 — Ship speed is engine power divided by payload size (backend)**: A ship's speed equals its engine's `power` divided by its payload's `size`. The baseline ship (power 1, size 1) has speed 1, matching current behavior.

**SHB-021 — Speed shortens leg travel time (backend)**: A leg's transit duration is its base travel time divided by the ship's speed, rounded up to whole ticks. Speed shortens transit only; it does not change the turnaround dwell. _(Amends LIN-021, which used the leg's base travel time directly.)_

**SHB-022 — Payload size sets the ship's mass (backend)**: A payload's `mass` equals its `size`, and that mass is the divisor in the speed calculation (SHB-020); a larger payload therefore moves the ship more slowly.

**SHB-023 — Transit revenue scales with payload size (backend)**: The reward credited to a passenger ship on each stop arrival equals payload `size` × the base fare. A freight payload earns no fare: it earns the price difference of what it delivers (MKT-034). _(Amends LIN-030, which credited a flat journey reward.)_

**SHB-024 — Payload size sets carrying capacity (backend)**: A payload's `capacity` scales with its `size` from a configured per-size capacity. `capacity` is presented to the player (SHB-062). For a passenger payload it does not drive revenue, which scales with `size` (SHB-023); for a freight payload it is the hold: how many units the ship loads (MKT-031).

**SHB-025 — Ship composition is fixed after build (backend)**: A ship's engine and payload cannot be swapped, upgraded, or refitted after build in V1; changing a loadout means scrapping the ship (SHB-040) and building a new one.

### Operating economy (030–039)

**SHB-030 — Engine maintenance is charged every tick (backend)**: Each tick, credits are reduced by the engine's maintenance cost, charged whether the ship is idle, dwelling, or in transit.

**SHB-031 — Engine maintenance rises with engine age (backend)**: The engine's per-tick maintenance increases linearly with its `age`, doubling after a configured aging interval and continuing to rise without cap beyond it (≈ triple at twice the interval).

**SHB-032 — Payload maintenance is charged every tick and rises more slowly (backend)**: Each tick, credits are reduced by the payload's maintenance cost — smaller than the engine's at equal standing — increasing linearly with payload `age` and doubling after its own configured aging interval, which is longer than the engine's. Like the engine's, it continues to rise without cap beyond that interval.

**SHB-033 — Fuel is charged once per leg and scales with engine power (backend)**: On departing each leg, credits are reduced by the engine's fuel consumption, proportional to engine `power`. Fuel is charged per leg at departure, independent of how many ticks the leg takes.

**SHB-034 — Payload consumes no fuel (backend)**: A payload block incurs maintenance only; it never incurs fuel consumption.

**SHB-035 — Block age advances each tick (backend)**: Each tick, the `age` of a ship's engine and payload increases by one. Age starts at zero when the ship is built.

**SHB-036 — Credits may go negative (backend)**: Operating costs (maintenance and fuel) may reduce credits below zero, leaving the player in debt; there is no clamping and no bankruptcy state in V1. The world reports whether the player is in debt: the balance is below zero, and zero is not a debt. A build remains rejected when unaffordable (SHB-012) — the player may operate at a loss but may not purchase what they cannot afford.

### Scrapping (040–049)

**SHB-040 — Scrap a ship (frontend + backend)**: The player removes a ship from the fleet with a single action; its maintenance and fuel costs stop. No refund is given.

**SHB-041 — Scrapping requires an idle ship (backend)**: A ship may be scrapped only when it is idle and unassigned; a ship that is assigned or in motion must be unassigned and come to rest first, otherwise the scrap is rejected with a specific error. Each ship in the fleet reports whether it can be scrapped right now, by this same rule. _(Mirrors the idle precondition of LIN-011.)_

### Configuration (050–059)

**SHB-050 — Tunable values are loaded from configuration at boot (backend)**: Tick length, per-route base travel times, turnaround length, base fare, fuel and maintenance rates, aging intervals, and the engine/payload catalogs (with their costs) are read from world configuration data at startup; changing any of them requires no code change. The previously fixed journey reward becomes part of this configuration.

**SHB-051 — Turnaround dwell at each stop is the configured duration (backend)**: The dwell a ship spends at a stop before departing — covering loading, maintenance, refuelling, and scheduling — is the configured turnaround length. _(Amends LIN-020, which fixed this dwell at a single tick.)_

**SHB-052 — Route base travel time is the configured per-route value (backend)**: Each leg's base travel time (before the speed divisor of SHB-021) is taken from route configuration; the Earth↔Station legs are retuned accordingly.

**SHB-053 — A game does not start without the bodies ships are delivered at (backend)** _(Amends SAV-023)_: A world is rejected, when a game starts and when a saved game is loaded, if it holds no body whose id is `earth` or none whose id is `earth-station` (SHB-015).

**SHB-054 — A new game can pay for its first freighter (backend)**: A new game starts with credits equal to the build cost (SHB-011) of the cheapest ship with a freight payload that the catalogs allow, so that ship can be built before the first tick. The amount is a figure of the world's data: a catalog cost that changes must change it too. It leaves no margin: from the first tick, maintenance (SHB-030, SHB-032) counts against it like any credits.

### UX behavior (060–079)

**SHB-060 — A dedicated build view presents the ship with a live preview (frontend)**: A build action opens a dedicated build view showing the ship as two blocks — a payload block and an engine block — each empty until chosen. Choosing a block fills it in draft, and the resulting ship's derived speed, payload capacity, total build cost, and operating costs — as computed by the backend preview (SHB-017) — are shown before committing. The view offers a validate (build) action and a cancel action. Both ways out — cancelling, and a successful build — return to the main view.

**SHB-061 — The build control is disabled with a reason when unaffordable (frontend)**: When the preview reports the candidate as blocked (SHB-017), the build action is disabled and the player is shown the reason. The verdict shown always reflects the player's current credits. The frontend shows the backend's verdict and does not judge affordability itself. A build the preview allowed can still be rejected when it is applied (SHB-012); the rejection reason is then shown to the player.

**SHB-062 — Each ship shows its blocks and age (frontend)**: A ship is presented with its engine (brand, model, mark), its payload (type and size), and its current age.

**SHB-063 — Scrap is offered only for a scrappable ship (frontend)**: A ship the fleet reports as scrappable (SHB-041) offers a scrap control; any other ship does not. The frontend shows that verdict and does not judge it from the ship's activity.

**SHB-064 — Composing a ship holds the world paused (backend)** _(Amends ENG-030)_: Once the player has begun composing a ship, no further tick is issued, whatever speed is selected; ticks already issued are still applied, after which the world does not advance until composing ends — by the player (SHB-065) or by a load (SAV-026). A speed selected meanwhile is kept, not applied. (The speed control cannot be reached from the build view, so this covers a selection made by any other means.)

**SHB-065 — Ending the composing restores the selected speed (backend)**: When the player stops composing a ship, the world runs at the most recently selected speed — the one selected before composing, unless another was selected during it.

**SHB-066 — Opening the build view begins composing; leaving it ends it (frontend)**: Opening the build view begins composing a ship (SHB-064). Cancelling, or a successful build, ends it (SHB-065). A build rejected when it is applied (SHB-012) keeps the player composing.

**SHB-067 — Composing is a single state (backend)**: Beginning to compose while already composing, or ending it when nothing is being composed, changes nothing and is never rejected.

**SHB-068 — The world is never held paused by a build the player cannot see (frontend)**: When the main view appears with no build view open, the frontend ends any composing still in effect, so the selected speed resumes (SHB-065); with none in effect this changes nothing (SHB-067). This is also where the speed control gets its first value (ENG-033).

**SHB-069 — A ship shows what it can do (frontend)**: A ship shows each capability it reports (SHB-018), named from the interface's translations; a ship that reports none shows none.

**SHB-070 — The builder says what each engine gives (frontend)**: In the build view each engine is offered with the capabilities it reports giving (SHB-019), named from the interface's translations; an engine that gives none is offered without any.

**SHB-071 — A debt is marked (frontend)**: While the world reports the player in debt (SHB-036), the balance is shown in the colour of a loss (`docs/asset-pipeline.md` § Palette) in the main view and in the build view. The frontend shows that verdict and does not judge it from the amount.

---

> **Cross-spec amendments.** This spec deliberately amends rules of the
> `engine`, `logistics` and `save-game` specs; those specs are updated in lockstep:
>
> - **ENG-030** (the selected speed sets the cadence) → **SHB-064** (while a
>   ship is composed the world is held paused; the selection is kept and applies
>   when composing ends, SHB-065).
> - **LIN-020** (1-tick embarkation dwell) → **SHB-051** (configured turnaround).
> - **LIN-021** (transit = leg `duration_ticks`) → **SHB-021** (transit = base travel ÷ speed).
> - **LIN-030** (flat journey reward) → **SHB-023** (reward = size × base fare).
> - **LIN-022 / LIN-024** (continuation logic written around the single-tick
>   dwell) must be reconciled with the multi-tick turnaround of SHB-051 so the
>   per-tick state machine stays unambiguous.
> - **LIN-041** (parks after earning "the journey reward per LIN-030") must
>   repoint to the size-scaled reward of SHB-023.
> - **SAV-023** (the closed list of checks on a saved world) → **SHB-053** (a
>   world without a body ships are delivered at is rejected too).
>
> The LIN update must adopt a single term — **turnaround** — for the stop
> dwell, to avoid cross-spec drift with LIN's "embarkation dwell".
>
> **Trigram Registry**: Registered in `docs/spec-index.md` as `SHB`.

---

## Workflow

```
   build (choose 1 engine + 1 payload, credits ≥ build cost)
                    │  − engine.build_cost − payload.build_cost (SHB-011)
                    ▼
            new ship idle where delivered (SHB-015)
                    │
                    ▼
            assign to a line  ───────────────► (existing LIN flow)
                    │
        each tick while it exists:
          − engine maintenance (rises with age)     (SHB-030/031)
          − payload maintenance (rises slower)       (SHB-032)
          + age++ on both blocks                      (SHB-035)
          on each departure:  − fuel = power×factor   (SHB-033)
          on each arrival:    + size × base fare       (SHB-023, passengers; freight: MKT-034)
                    │
        eventually maintenance outweighs revenue (the "pain" point)
                    │
                    ▼
            unassign → idle → scrap (no refund, costs stop)  (SHB-040/041)
```

---

## UX Draft

### Entry Point

A **Build ship** action in the main view opens the builder. Each ship in
the fleet listing carries a scrap control when it is idle.

### Main Component

A builder panel. The player picks one engine (from the catalog) and one
payload (type + size); each engine says the capabilities it gives
(SHB-070). The panel shows a live preview: derived speed,
payload capacity, total build cost, per-tick maintenance, and per-leg
fuel. A **Build** button commits; it is disabled with a reason when the
player cannot afford the combined cost. The fleet listing shows each
ship's capabilities (SHB-069), engine (brand/model/mark), payload
(type/size), and age, with a scrap control on idle ships.

### States

- **Empty**: no blocks selected — the preview prompts the player to choose an engine and a payload; Build is disabled.
- **Preview**: both blocks chosen — derived speed, capacity, build cost, and operating costs are shown.
- **Composing**: while the build view is open the world is paused; it resumes at the selected speed when the view closes.
- **Working**: while a build or scrap is being applied, the action shows as in-progress and its control is disabled to prevent a double submit.
- **Error**: an unaffordable build is blocked with the insufficient-credits reason; scrapping a non-idle ship is rejected with its reason.
- **Success**: on build, the new ship appears idle where it is delivered (SHB-015) and credits drop by the build cost; on scrap, the ship disappears and its costs cease.

### User Flow

1. Player opens the builder and selects an engine and a payload.
2. The preview shows the resulting speed, capacity, build cost, and operating costs.
3. Player clicks Build; credits drop and the ship appears idle where it is delivered (SHB-015).
4. Player assigns the ship to a line (existing flow); it earns on arrivals and bleeds maintenance + fuel as it runs and ages.
5. When the ship is no longer worth its upkeep, the player unassigns it and scraps it to stop the drain.

---

## Open Questions

- [x] Build location & spawn — building is available anytime; a new ship is delivered idle at Earth, or at the station when its engine does not give `atmospheric` (SHB-015).
- [x] Negative credits — operating costs may push credits into debt; no clamp, no bankruptcy in V1 (SHB-036).
- [x] Removing aged ships — a scrap action removes an idle ship with no refund (SHB-040/041).
- [x] Starting fleet — the player begins with one pre-built baseline ship (Chemical Mk I + Passenger size 1), beside the credits for a first freighter (SHB-016, SHB-054).
- [x] Fuel timing — fuel is charged once per leg at departure, not per transit tick (SHB-033).
- [x] Payload capacity role — a passenger payload's revenue scales with `size` (SHB-023); a freight payload's `capacity` is its hold and it earns the price difference (MKT-031, MKT-034).
- [x] Scrapping a busy ship — disallowed; the ship must be unassigned and come to rest first (SHB-041), mirroring LIN-011.
- [x] Fitted-block modeling — a ship's engine/payload reference their catalog entry for static attributes and carry their own `age`; the catalog is the single source of truth (Entity Definition note, SHB-025).
- [x] Refit/upgrade — composition is immutable in V1; a loadout change means scrap + rebuild (SHB-025).
- [x] Build preview source — derived stats and costs for an un-built candidate, and whether it can be built, are computed backend-side (SHB-017); the frontend mirrors no derivation (SHB-060/061).
- [x] Maintenance beyond the aging interval — growth is uncapped linear for both engine and payload (SHB-031/032).

None — all questions have been resolved.
