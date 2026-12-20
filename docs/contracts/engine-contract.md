# Contract — Engine

> Domain: engine (`crates/runtime`, over `crates/engine`)
> Specs: engine (ENG), ship-builder (SHB-064 to SHB-068)
> Last updated by: the Godot bridge (#158)

What the engine gives an interface: the world, the speeds and the build. The commands of
a domain are in its own contract ([fleet](fleet-contract.md),
[logistics](logistics-contract.md), [save game](save-game-contract.md)) and cross as
this one says.

## Crossing

Two interfaces call the same commands, by the same names.

|                   | Tauri (`src-tauri/`)          | Godot (`crates/godot-bridge/`, the `Game` node)               |
| ----------------- | ----------------------------- | ------------------------------------------------------------- |
| An argument       | by name, camel case           | by position                                                   |
| An accepted value | `{ status: "ok", data }`      | `{ "value": <it>, "refusal": null }`; `null` when it has none |
| A refusal         | `{ status: "error", error }`  | `{ "value": null, "refusal": <it> }`                          |
| The stream        | the event `world-updated`     | the signal `world_updated(world)`, at most once a frame       |
| A type            | generated (`src/bindings.ts`) | `Dictionary`, `Array`, `String`, `int`, `float`, `bool`       |

The Tauri forms are those of the generated `commands` (`src/bindings.ts`). The `Game`
node answers an empty `{}`, and logs an error, when asked before it is in the scene.

A refusal is always `{ "code": ..., ... }`, with the fields of its variant beside the
code, whichever command refused: a missing ship is
`{ "code": "ShipNotFound", "ship_id": ... }` for a ship to assign, unassign or scrap.

## Commands

| Command              | Args              | Return          | Errors (wire `code`) |
| -------------------- | ----------------- | --------------- | -------------------- |
| `get_world_snapshot` | —                 | `WorldSnapshot` | `UnknownError`       |
| `set_sim_speed`      | `speed: SimSpeed` | `Cadence`       | `UnknownError`       |
| `begin_build`        | —                 | `Cadence`       | `UnknownError`       |
| `end_build`          | —                 | `Cadence`       | `UnknownError`       |

> `get_world_snapshot` (ENG-040) is a read, for an interface that starts; from then on
> the world comes on the stream.
>
> `set_sim_speed` (ENG-030) selects a speed, one of those the last `Cadence` listed
> (ENG-034). `begin_build` (SHB-064) and `end_build` (SHB-065) say that a ship is being
> composed, or no longer is. Each answers the cadence the world now runs at (ENG-032):
> pause while composing, the selected speed afterwards. `begin_build` and `end_build` are
> idempotent (SHB-067); an interface that starts calls `end_build`, so that the world is
> never left paused for a build nobody sees (SHB-068), and learns the speeds from its
> answer.
>
> None of the four has a refusal of the game's (ENG-032, SHB-067): `UnknownError` only.
>
> `UnknownError`, for every command of every contract, means a fault of the game's, not
> the player's: the engine has stopped (nothing recovers from that), it did not answer
> within five seconds, a value did not cross the bridge, or Godot sent a speed that is
> none of those listed. An argument of the wrong type is refused by Tauri or Godot
> themselves, before any command runs.

## Shared Types

```rust
// A speed the world can run at. Wire: lowercase (`pause`, `slow`, `medium`,
// `fast`).
enum SimSpeed { Pause, Slow, Medium, Fast }

// The speed the world runs at and the time between two of its ticks, null
// when it emits none (ENG-032).
struct Cadence {
    speed: SimSpeed,
    tick_period_ms: Option<u32>,
    speeds: Vec<SimSpeed>,   // every selectable speed, by rising cadence (ENG-034)
}

// The world as an interface shows it, whole on every message: each
// ship with the lines it may take, each line with its ships, and the two build
// catalogs (fleet contract). `Body`, `FleetShip`, `LineCard` and `MarketView` are
// declared in the logistics contract; `Route` in none yet (#79).
struct WorldSnapshot {
    tick: Tick,
    credits: Credits,
    in_debt: bool,                         // SHB-036
    bodies: Vec<Body>,
    routes: Vec<Route>,
    ships: Vec<FleetShip>,
    lines: Vec<LineCard>,
    engine_catalog: Vec<EngineSpec>,       // SHB-060 (fleet contract)
    payload_catalog: Vec<PayloadSpec>,     // SHB-060 (fleet contract)
    market: MarketView,                    // MKT-040, MKT-041
}
```

## Events

| Event           | Payload         | When                                                         |
| --------------- | --------------- | ------------------------------------------------------------ |
| `world-updated` | `WorldSnapshot` | After each tick, accepted intent and load (ENG-014, SAV-020) |

> A refused intent publishes nothing (ENG-015). A reader slower than the game gets the
> latest world, not each one.

## Changelog

- 2026-12-20 — Added with the Godot bridge: `get_world_snapshot`, `set_sim_speed`, `begin_build` and `end_build`, as they already were; the two last, `SimSpeed` and `Cadence` come from the fleet contract, `WorldSnapshot` from the logistics contract. How commands cross to each interface is written once, here.
