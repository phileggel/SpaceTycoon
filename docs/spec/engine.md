# Simulation Engine (ENG)

## Context

The engine is SpaceTycoon's authoritative simulation core: it owns the game
`World`, advances it in fixed ticks, applies player and system actions, and
publishes the resulting world to the renderer. This spec defines the engine's
structure and the invariants every part of it must uphold. It generalises the
prototype's `tick_world` actor (PR1) into "the real engine", so it is written
to outlast the current feature set (save/load, a closed-loop economy, AI
competitors, and possibly multiplayer all sit downstream of it).

This is an **architecture spec**: unlike the business specs (`LIN`, `SHB`) it
describes engine _structure and invariants_, not player-facing rules. The
`ENG-NNN` invariants below are testable and traceable like any other rule.

---

## The model

- **World = state.** A single owner — the **looper** (one simulation task) —
  holds the only authoritative copy.
- **Messages = intents.** Player actions, system events, and the tick all reach
  the looper as messages on one queue. A message names _an action + its params_
  (`build(engine, payload)`, `assign(ship, line)`, `Tick`). It is **not** a
  precomputed delta and **not** a world.
- **The looper derives, applies, publishes.** It drains the queue one message
  at a time; for each, it runs the matching domain rule **against live state**
  to derive the concrete mutation (cost, validation, new ids, cascades), applies
  it, then **publishes the full resulting world**.
- **Tick is just another message** whose rule is `World::advance()`. Advancing
  derives the world's automatic progression — arrivals + fares, per-tick
  maintenance + fuel, block aging, dwell → departure — from current state. The
  tick is the world's **only clock**.
- **The ticker** is an independent task that emits `Tick` at the chosen speed
  (pause / slow / medium / fast), decoupled from rendering.
- **The renderer is a pure consumer.** It receives published worlds and draws
  them; it holds no authoritative state, so it can never drift from the looper.

```
 player action ─intent──►┐
 system event  ─intent──►│  ┌─────────── looper (owns World) ───────────┐
 ticker        ─Tick────►│  │ drain queue sequentially:                 │
                         └─►│   message → derive mutation vs live state │
                            │           → apply → publish resulting     │
                            │             World                         │
                            └──────────────────┬────────────────────────┘
                                               ▼  (full World)
                                          renderer (pure)
```

---

## Prior art (why this shape)

The model is not novel — it is the convergent design of shipped simulation
games. Each choice below is load-bearing and has precedent:

- **Single-threaded authoritative sim.** Factorio runs one deterministic
  simulation thread at a fixed 60 UPS and _slows the whole game down_ when it
  can't keep up rather than skipping state; OpenTTD is likewise tick-based and
  single-threaded with per-subsystem tick processing. → ENG-010, ENG-012,
  ENG-031.
- **Fixed timestep, decoupled from render.** Glenn Fiedler's "Fix Your
  Timestep!" is the canonical pattern: advance the simulation in fixed `dt`
  steps via an accumulator while the renderer runs at its own rate. → ENG-020,
  ENG-021.
- **Deferred, sequentially-applied commands.** Bevy's ECS command buffer lets
  systems _queue_ structural changes that are applied later, in order, under
  exclusive `World` access (`ApplyDeferred`) — guaranteeing deterministic
  outcomes. This is exactly "messages in, looper applies sequentially". →
  ENG-011, ENG-012, ENG-013.
- **Sync intents, not state.** RTS deterministic lockstep (Age of Empires,
  StarCraft) networks _player inputs_, never world state: identical inputs
  replayed on identical initial state yield identical worlds. That property is
  what later unlocks save/load, replay, and multiplayer. → ENG-011, ENG-023.

Sources: [Factorio FFF-421](https://www.factorio.com/blog/post/fff-421),
[Factorio desync wiki](https://wiki.factorio.com/Desynchronization),
[Fix Your Timestep!](https://gafferongames.com/post/fix_your_timestep/),
[OpenTTD timekeeping](https://www.openttd.org/news/2024/03/23/timekeeping),
[Bevy Commands](https://docs.rs/bevy/latest/bevy/ecs/system/struct.Commands.html),
[Deterministic Lockstep](https://gafferongames.com/post/deterministic_lockstep/).

---

## Invariants

### Ownership & flow (010–019)

**ENG-010 — Single source of truth (backend)**: the authoritative `World` lives
only inside the looper task. No other component (renderer, gateway, worker)
holds authoritative game state; they hold at most a read-only published copy.

**ENG-011 — Messages are intents (backend)**: a message carries an action and
its parameters, never a precomputed world or delta. Senders express _what they
want_, not _what the result is_.

**ENG-012 — Sequential application (backend)**: the looper applies messages one
at a time, in arrival order. No two mutations are ever in flight against the
world concurrently.

**ENG-013 — Derivation against live state (backend)**: the concrete mutation
(amounts, validation, new ids, cascades) is computed by domain rules against the
world's _current_ state at apply time — not by the sender, and not against a
stale copy. Affordability, eligibility, and id assignment are looper-side.

**ENG-014 — Publish the resulting world (frontend + backend)**: after each
applied mutation the looper publishes the full resulting `WorldSnapshot`. The
renderer renders the latest published world and derives no state of its own. A
rejected intent (ENG-015) changes nothing and publishes nothing.

**ENG-015 — Intents are fallible (backend)**: an intent is validated against
live state at apply time and may be _rejected_ — insufficient credits, a ship
that is no longer idle/scrappable, an unknown id. A rejected intent mutates
nothing, publishes nothing, and returns a typed error to its sender. Rejection
is deterministic: the same state + same intent always yields the same
accept/reject, so it does not break replay (ENG-023/024).

### Time & ticks (020–029)

**ENG-020 — The tick is the only clock (backend)**: domain code reads no
wall-clock time. All in-world time is a function of the tick counter. Real time
exists only in the ticker, outside the world.

**ENG-021 — Fixed tick (backend)**: every tick advances the world by the same
game-time quantum. Changing speed changes the _real-time cadence_ between ticks,
never the size of a tick.

**ENG-022 — Tick derives automatic effects (backend)**: arrivals + fares,
per-tick maintenance + fuel, block aging, and dwell → departure are all derived
by `World::advance()` from current state. No automatic effect is supplied from
outside the world.

**ENG-023 — Deterministic progression (backend)**: given an identical initial
`World` and an identical ordered message log, replaying produces an identical
`World`. Requires stable iteration order, no unseeded randomness, and
**integer-only** persisted/replayed state — `f32` is allowed only in read-only
projections (e.g. `BuildPreview.speed`, never in `World` or in a replayed
mutation; `transit_ticks` already uses integer `div_ceil`). This invariant is
what makes save/load, replay, and future lockstep multiplayer possible.

**ENG-024 — Intent log enables replay (backend)**: the looper records the
ordered log of _intents_ it applies (inputs, not outcomes — the lockstep
principle), tagged with the tick at which each lands. Replaying the log against
the same initial `World` re-derives every accept/reject (ENG-015) and reproduces
the final state (ENG-023). The log is the seed for save-debugging and a future
replay / multiplayer path.

**ENG-025 — Render is decoupled and may interpolate (frontend)**: the renderer
runs at its own rate (target 60 fps), independent of the sim tick (1–4 Hz). To
keep motion smooth it may _interpolate_ presentation — e.g. a ship's position —
between the last two published worlds. Interpolated values are presentation-only:
never authoritative, never fed back into the world (consistent with
ENG-010/014). This realises the locked "render-decoupled" decision.

### Speed & scheduling (030–039)

**ENG-030 — The selected speed sets the cadence (backend)**: `pause` emits no
ticks; `slow` / `medium` / `fast` set the sim tick rate in whole Hz. Initial
values (tunable in `assets/data/balance.json`): `pause` 0 Hz, `slow` 1 Hz,
`medium` 2 Hz, `fast` 4 Hz (×1 / ×2 / ×4). Each divides 1000, so the tick period
is a whole number of milliseconds (1000 / 500 / 250 ms) — no float in the
scheduler. The speed the world actually runs at is the _effective_ speed: the
selected one, unless another rule holds the world paused (SHB-064).

**ENG-031 — Backpressure, not compression (backend)**: if the looper cannot keep
pace with the ticker, ticks wait in the queue (the sim slows in real time) — it
never compresses or skips game-time to catch up. (No effect at current
per-tick cost; stated so the property is preserved as the world grows.)

**ENG-032 — A change of cadence answers the effective speed (backend)**:
selecting a speed, and beginning or ending the composing of a ship (SHB-064,
SHB-065), are each answered with the speed the world now runs at. A change of
cadence is not a world mutation and is not part of the intent log (ENG-024).

**ENG-033 — The speed control shows the effective speed (frontend)**: the speed
control shows the answer (ENG-032) to the player's latest action — pause,
therefore, while a ship is composed — whatever order the answers arrive in, and
no speed before the first answer. The frontend assumes no speed of its own.

### Reads & extension (040–059)

**ENG-040 — Reads are side-effect-free (backend)**: snapshot and preview
messages never mutate the world. They may be served from the queue like any
message but produce no state change.

**ENG-050 — Worker offload keeps commit in the looper (backend)**: heavy,
state-independent precomputation may run off the looper (a worker producing a
_candidate_), but validation and commit always happen in the looper against live
state (ENG-013). Deferred until a mutation's computation is actually expensive.

---

## Concurrency model

Tasks on the tokio runtime, **not** hand-managed OS threads:

- **Looper** — one task, owns `World`, drains the command queue (`mpsc`),
  replies on per-message `oneshot` channels, publishes via a Tauri event.
- **Ticker** — one task, owns a `tokio::time::interval`, sends `Tick` into the
  same queue at the configured cadence; a control channel handles speed changes.
- **Workers** (future, ENG-050) — a `spawn_blocking` pool for CPU-bound pure
  precomputation. Not present today.

The queue is the **only** ingress to the world. This is the Factorio/OpenTTD
single-threaded-sim discipline expressed in async tasks.

---

## Non-goals

- **Not event sourcing.** The `World` snapshot is the source of truth, not a
  replayed event log (locked decision). `World::advance()` may return an
  internal `Vec<Event>` for future animation/sound hooks, but that is never the
  renderer's state feed — the renderer always gets the resulting world (ENG-014).
- **Not multiplayer yet.** ENG-023 keeps the door open (deterministic +
  intent-logged), but no networking is in scope.
- **Not a worker pool yet** (ENG-050).

---

## Decisions

- **Integer-only state (resolved 2026-06-28).** Persisted/replayed state is
  integer (ENG-023). `f32` is permitted only in read-only projections sent to
  the renderer (`BuildPreview.speed`); it never enters `World` or a replayed
  mutation. Money is already `i64`; `transit_ticks` already integer.
- **Replay log (resolved 2026-06-28).** The looper records the ordered intent
  log now (ENG-024) — it is cheap and unlocks replay, save-debugging, and a
  future MP path.
- **Two clocks, not one (resolved 2026-06-28).** Factorio _welds_ game-time to
  real-time at a fixed 60 UPS — one clock; its tick is a real-time physics
  heartbeat and one tick carries a sub-perceptible change. SpaceTycoon runs
  **two decoupled clocks**: a fixed **60 fps render** (so every event is
  smoothly observable — ENG-025) over a **player-controlled sim tick** at
  1 / 2 / 4 Hz (ENG-030). One of our ticks is a big, discrete economic event, so
  a low tick rate is correct — perceived speed = tick rate × change-per-tick,
  and our change-per-tick is large. "10 Hz logical" is a responsiveness _ceiling_
  the engine may process up to, never a gameplay target. We keep Factorio's
  _discipline_ (single-threaded deterministic integer sim, backpressure not
  compression) without its single-clock real-time coupling.
- **Game-time per tick (open).** A tick currently has no defined game-calendar
  worth (`duration_ticks` is bound to nothing). If we ever want a date
  (days/years), define "1 tick = N game-hours"; that ratio — not the Hz —
  becomes the time-compression dial. Not needed until a calendar is.

---

## Relationship to the code

- **PR1 (done)** — built the looper: `use_cases/tick_world/actor.rs` owns
  `World`, drains an `mpsc` queue, serves commands via `oneshot` replies.
- **PR2 (done)** — added the **ticker** (`shared/infrastructure/scheduler.rs`
  enqueuing `AdvanceTick` at the chosen cadence), `set_sim_speed`, and the
  looper **publishing the resulting world** on a `watch` channel bridged to the
  `world-updated` event in `lib.rs`; the FE renders that stream and dropped its
  local tick loop. Speeds 0/1/2/4 Hz from `balance.json`.
- **Render canvas (done, ENG-025)** — `features/space_view` draws the world on a
  PixiJS canvas (`@pixi/react`); ship markers ease toward their reported position (LIN-025)
  each frame, smoothing the 1–4 Hz ticks. A more faithful interpolation across
  the _known_ tick interval (rather than frame-rate easing) is a refinement.
- **Deferred** — the intent log (ENG-024) and worker offload (ENG-050) are
  specified but not yet built; they land with save/load and the first expensive
  mutation respectively.

This spec is the contract the actor + scheduler implement; `ENG-NNN` are the
invariants to hold the engine to as it grows.
