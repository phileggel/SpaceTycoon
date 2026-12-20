# Business Rules — Market (MKT)

## Context

V0's point is a closed loop where price answers flow. One resource, **water
ice**, is made at one body and used at others; each holds a stock and a unit
price that follows it; a freighter that carries the resource from the cheap end
to the dear end moves both prices against itself. The market belongs to the
`economy` context; freighters and their lines are the fleet's and logistics'
(`SHB`, `LIN`).

Decided by the owner: Earth makes water ice, the Earth Space Station and the
Moon use it; the price is inverse to the stock; a freighter travels empty on a leg that
does not pay.

Terms: a **market** is the resource at one body — its stock and its flow; the
**price** is the unit price there now; a **freighter** is a ship fitted with a
freight payload; its **hold** takes as many units as the payload's capacity.

---

## Entity Definition

### Market

| Field           | Business meaning                                                            |
| --------------- | --------------------------------------------------------------------------- |
| `body_id`       | The body that trades the resource.                                          |
| `stock`         | How many units the body holds.                                              |
| `flow_per_tick` | What the body makes (positive) or uses (negative) each tick; zero for none. |

### Market figures (balance)

| Field           | Business meaning                              |
| --------------- | --------------------------------------------- |
| `resource_name` | The resource's display name.                  |
| `base_price`    | The unit price at the target stock.           |
| `target_stock`  | The stock at which the price is the base one. |
| `min_price`     | The lowest unit price.                        |
| `max_price`     | The highest unit price.                       |
| `max_stock`     | The most a body can hold.                     |

### Hold

What a freighter carries on a leg.

| Field       | Business meaning                       |
| ----------- | -------------------------------------- |
| `units`     | How many units are in the hold.        |
| `unit_cost` | The unit price where they were loaded. |

### Latest delivery

| Field       | Business meaning                           |
| ----------- | ------------------------------------------ |
| `ship_name` | The freighter that delivered.              |
| `body_name` | The body it delivered at, by display name. |
| `units`     | The units it carried.                      |
| `bought_at` | The unit price loaded at.                  |
| `sold_at`   | The unit price sold at.                    |
| `earned`    | The credits credited.                      |

---

## Business Rules

### Stock (010–019)

**MKT-010 — A body trades the resource through one market (backend)**: A body that trades the resource holds one market: a stock and a flow.

**MKT-011 — Each tick a body makes or uses its flow (backend)**: At the start of every tick, before any ship arrives or leaves, each market's stock grows or shrinks by its flow.

**MKT-012 — A stock stays within what a body can hold (backend)**: A stock never goes below zero nor above the most a body can hold; what a flow or a delivery would add beyond that is lost.

**MKT-013 — A world with an invalid market or hold is rejected (backend)** _(Amends SAV-023)_: A world is rejected, when a game starts and when a saved game is loaded, if a market is at an unknown body, two markets are at one body, a stock exceeds the most a body can hold, units are held by a ship that is not a freighter in transit toward a body that trades the resource, or a hold has more units than its payload's capacity. On a load the reason is the one SAV-022 gives.

**MKT-014 — A game does not start on incoherent market figures (backend)**: A game does not start when the market figures of the build have a target stock or a maximum stock of zero, or a lowest price below zero or above the highest.

### Price (020–029)

**MKT-020 — The price is inverse to the stock (backend)**: The unit price at a body is always that of its current stock: the base price times the target stock, divided by the stock, in whole credits rounded down, before MKT-021 applies.

**MKT-021 — The price stays between a floor and a ceiling (backend)**: The unit price is never below the lowest price nor above the highest.

**MKT-022 — An empty stock is priced at the highest (backend)**: A body with no stock prices the unit at the highest price.

**MKT-023 — The price's movement over the current tick is reported (backend)** _(Amends SAV-011)_: Each market reports its price as higher than, lower than or the same as the price of the stock it held when the current tick began, before its flow. Before the first tick of a new game it reports "the same". The stock a tick began with is part of a saved game, so a loaded game reports what the saved one did.

### Freight (030–039)

**MKT-030 — A freighter loads only where it pays (backend)**: When a freighter leaves a body for the next stop of its line, it loads only if both bodies trade the resource and the unit price is then higher at the destination than at the body it leaves. Otherwise it leaves empty.

**MKT-031 — A freighter loads what its hold takes (backend)** _(Amends SHB-024)_: A freighter that loads takes as many units as its payload's capacity, or as many as the body holds if fewer, out of that body's stock.

**MKT-032 — A hold keeps the price it was loaded at (backend)**: A hold keeps the unit price at the body it was loaded at, taken before the units leave that body's stock.

**MKT-033 — A freighter unloads on arrival (backend)**: A freighter that arrives with units in its hold adds them to the stock of the body it arrives at (MKT-012), and its hold is empty. A hold never outlives its leg.

**MKT-034 — A delivery earns the price difference (backend)** _(Amends SHB-023)_: A freighter that unloads is credited, on every unit it carried, the unit price at the body it arrives at — taken before the units are added — minus the unit price the hold was loaded at.

**MKT-035 — A delivery never costs the player (backend)**: When the price difference of MKT-034 is not positive, the delivery is credited nothing.

**MKT-036 — A freighter unassigned mid-leg still delivers (backend)**: A freighter unassigned while in transit (LIN-041) unloads and is credited on arrival like any other, then parks.

**MKT-037 — Within a tick, flows come first, then arrivals, then departures (backend)**: Every market flows (MKT-011); then each ship that arrives unloads, in the order the ships joined the fleet; then each ship that leaves loads, in the same order. Each sees the stocks and prices as the previous one left them.

### What is reported (040–049)

**MKT-040 — The market is reported (backend)**: The world reports the resource's display name and, for each market, in the order the markets are listed in the world's reference data, the body's id and display name, what the body makes or uses each tick, its stock, its unit price and the price's movement (MKT-023).

**MKT-041 — The latest delivery is reported (backend)**: The world reports the latest delivery (the last one of the latest tick that had any): the ship's name, the display name of the body it delivered at, the units, the unit price loaded at, the unit price sold at and the credits earned. It reports none until a freighter has unloaded.

**MKT-042 — A ship reports what it holds (backend)**: Each ship reports the number of units in its hold, and nothing when the hold is empty.

### UX behavior (060–069)

**MKT-060 — The main view shows the market (frontend)**: The market tab of the side panel (LIN-067) names the resource and lists each reported market, in the reported order: the body, what it makes or uses each tick, its stock and its unit price, as reported (MKT-040). The frontend computes none of them.

**MKT-061 — A price that moved shows which way (frontend)**: A price reported higher or lower (MKT-023) shows a rising or falling mark, named for assistive technology; a price reported the same shows none.

**MKT-062 — The latest delivery is shown as a sentence (frontend)**: When a delivery is reported (MKT-041), the market tab says which ship sold how many units where, the price bought at, the price sold at and what it earned; when none is reported it says nothing.

**MKT-063 — A ship's row says what it carries (frontend)**: A ship that reports units in its hold (MKT-042) shows how many, with the resource's name; a ship that reports none shows nothing.

> **Cross-spec amendments.** This spec deliberately amends rules of the
> `ship-builder` and `save-game` specs; those specs are updated in lockstep:
>
> - **SHB-023** (every payload earns size × the base fare on arrival) →
>   **MKT-034** (a freight payload earns the price difference instead).
> - **SHB-024** (capacity is display only) → **MKT-031** (a freight payload's
>   capacity is its hold).
> - **SAV-011** (what a saved game holds) → **MKT-023** (the markets with
>   the stock a tick began with, the holds and the latest delivery are saved).
> - **SAV-023** (what a load checks) → **MKT-013** (its checks are added).

---

## Workflow

```
Each tick:   every market flows (MKT-011)
             → ships in transit advance; one that arrives unloads and is credited (MKT-033, MKT-034)
             → ships ready to leave load where it pays (MKT-030 to MKT-032) and depart
```

---

## UX Draft

### Entry Point

The main view, the market tab of the side panel (LIN-067).

### Main Component

A tab titled with the resource, a table with one row per body — Body, Flow,
Stock, Price / unit — and one line for the latest delivery.

### States

- **No market** — the table is empty.
- **Price moved** — ▲ or ▼ beside the price.
- **No delivery yet** — no line under the table.
- **Carrying** — the ship's row reads "Carrying N water ice".

### User Flow

The player fits a freight payload, assigns the ship to a line between two
bodies that trade, and watches the stock and price at each end answer its trips.

---

## Open Questions

- [x] Which body makes the resource and which uses it? Earth makes, the Earth Space Station uses (owner, 2026-10-04); the Moon uses it too (owner, 2026-10-11).
- [x] How does the price answer the stock? Inversely, between a floor and a ceiling, with no smoothing (owner, 2026-10-04).
- [x] What does a freighter do on a leg that does not pay? It travels empty (owner, 2026-10-04).
- [x] Can a delivery lose money? No: the price can fall while the freighter is in transit, but the difference credited is never below zero (MKT-035).
- [x] What becomes of units a full body cannot take? They are lost (MKT-012); the delivery is still credited on every unit carried (MKT-034).
- [x] What does a freighter do at a stop that trades nothing? It neither loads there nor for there (MKT-030), so no hold ever arrives at such a body. Moot while every body trades.
- [x] Is the order of the rows a rule? Yes: the order of the world's reference data (MKT-040), shown as reported (MKT-060).
- [x] Beyond the entry's acceptance: the price's movement, the latest delivery, the cargo on the ship card and the most a body can hold come from the screen the owner validated.
- [x] Does the player pay for the units when loading? No: only the difference is credited, on delivery.
