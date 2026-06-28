# Repo layout — V0

> Backend follows the **gold layout** from claude-kit issues
> [`#16`](https://github.com/phileggel/claude-kit/issues/16),
> [`#17`](https://github.com/phileggel/claude-kit/issues/17),
> [`#18`](https://github.com/phileggel/claude-kit/issues/18),
> [`#19`](https://github.com/phileggel/claude-kit/issues/19) — landed
> upstream in `backend-rules.md` / `ddd-reference.md` as of kit v4.4.
> This doc remains canonical for project-specific tightening (pure
> domain crate, no SQLite, etc).
>
> Frontend follows kit F1 plus the top-level `src/` layout from
> [`#23`](https://github.com/phileggel/claude-kit/issues/23) — `lib/`
> renamed to `infra/` with sharpened mandates per bucket. Landed
> upstream in `frontend-rules.md` (F28) on the React stream.

---

## Top-level tree

```
SpaceTycoon/
├── src-tauri/             # Rust + Tauri shell
├── src/                   # React 19 + Tailwind v4 + PixiJS frontend
├── assets/                # static art + data (loaded at boot)
│   ├── icons/
│   ├── sprites/
│   ├── shaders/
│   ├── data/              # JSON reference data (Godot-native)
│   └── CREDITS.md
├── docs/                  # project docs (roadmap, asset-pipeline, repo-layout, codex, kit conventions)
│   └── codex/             # cross-linked entity reference — see docs/codex/README.md
├── scripts/               # kit-managed
├── .claude/               # kit-managed
├── .githooks/             # kit-managed
├── tests-e2e/             # WebDriverIO E2E (deferred past V0)
├── CLAUDE.md
├── common.just            # kit-managed
├── justfile               # imports common.just
├── package.json
├── tsconfig.json
└── vite.config.ts
```

---

## Backend — `src-tauri/src/`

```
src-tauri/src/
├── shared/                                # cross-cutting (kit issue #18 — was: core/)
│   ├── application/
│   │   └── error.rs                       # shared InfrastructureError catch-all
│   ├── domain/                            # Shared Kernel (kit issue #19) — empty in V0
│   └── infrastructure/
│       ├── event_bus/
│       │   ├── bus.rs
│       │   ├── event.rs
│       │   └── mod.rs
│       ├── logger.rs                      # tracing facade + BACKEND const
│       ├── specta_types.rs
│       ├── specta_builder.rs              # ONLY place commands are registered (kit B3)
│       ├── persistence.rs                 # serde_json file primitives (used by save/load use cases)
│       └── scheduler.rs                   # the ticker — interval that enqueues tick_world::WorldCommand::AdvanceTick
├── context/
│   ├── cartography/
│   │   ├── api.rs                         # Tauri commands for this BC (kit B16)
│   │   ├── application/
│   │   │   ├── error.rs                   # CartographyApplicationError + ServiceError composite
│   │   │   ├── service.rs                 # CartographyApplicationService
│   │   │   └── mod.rs
│   │   ├── domain/
│   │   │   ├── body.rs                    # CelestialBody aggregate root + rules
│   │   │   ├── repository.rs              # CelestialBodyRepository trait
│   │   │   ├── error.rs                   # BodyDomainError
│   │   │   └── mod.rs
│   │   ├── infrastructure/
│   │   │   ├── body.rs                    # InMemoryBodyRepository (impl)
│   │   │   └── mod.rs
│   │   └── mod.rs                         # BC public surface (kit B14)
│   ├── fleet/                             # same shape — ship aggregate
│   ├── logistics/                         # same shape — route aggregate
│   └── economy/                           # same shape — market aggregate
├── use_cases/
│   ├── save_game/
│   │   ├── api.rs
│   │   ├── orchestrator.rs
│   │   ├── error.rs
│   │   └── mod.rs
│   ├── load_game/                         # same shape
│   └── tick_world/                        # same shape
├── lib.rs                                 # app wiring
└── main.rs                                # Tauri entry point
```

### Conventions (per kit issue #18)

1. **Three layer folders** (`application/`, `domain/`, `infrastructure/`)
   appear everywhere DDD layering applies — inside each BC and inside
   `shared/`. Symmetric.
2. **`api.rs` is a single file** at each boundary (BC root, use-case
   root). No `presentation/` folder.
3. **`infrastructure/` not `repository/`** — repository is _one kind_
   of infra. Renaming reserves the folder for future cache/HTTP/MQ
   adapters as siblings.
4. **Flat first** inside `infrastructure/` — files named after the
   aggregate they back. Nest only if count grows enough to warrant it.
5. **`shared/` not `core/`** — `core` overpromises; `shared` is direct.
6. **Layer folders kept even when empty/small** — `shared/domain/` is
   empty in V0; the folder documents the layering and reserves the spot
   for Shared Kernel content (kit issue #19).

### Project-specific tightenings

**T1 — Domain purity (Godot portability rule).**
The entire `context/{ctx}/domain/` subtree, plus `shared/domain/`, MUST
NOT import:

- `tauri`, `tokio`, `sqlx`, `serde_json`, anything I/O.
- `serde` derives are allowed (declarative, no runtime).
- `anyhow` is allowed for error returns.

This keeps the `domain/` folders mechanically extractable into a future
`crates/domain/` workspace if a Godot/GDExtension migration lands. No
crate split today — discipline first.

**T2 — Aggregates own their state-dependent invariants** (kit issue #17).
Service-layer state-dependent pre-checks are an anemic-domain
anti-pattern.

- State-mutating: `aggregate.action_from(self, …) -> Result<Self, *DomainError>`
  consumes `self`, enforces invariants, returns the new state for the
  caller to persist.
- Pre-conditions for non-state-producing actions (e.g. delete):
  `aggregate.ensure_<predicate>(&self) -> Result<(), *DomainError>`.

Service-layer checks are reserved for cross-aggregate invariants
(uniqueness across the BC) and application concerns (NotFound,
cross-BC preconditions).

**T3 — Rejection-layer rule for errors** (kit issue #16).

- `*DomainError` (in `domain/error.rs`) — IFF raised by an aggregate
  method or value-object constructor enforcing an invariant on its own
  state or input.
- `*ApplicationError` (in `application/error.rs`) — service / use-case
  rejections: `NotFound`, uniqueness, cross-BC preconditions, translated
  infra failures.
- `*ServiceError` composite (in `application/error.rs`) — the variant
  enum the BC's `api.rs` returns to Tauri; wraps `*DomainError` and
  `*ApplicationError`.
- Use-case-specific errors live in `use_cases/{flow}/error.rs`.
- Shared opaque infra catch-all lives in `shared/application/error.rs`.

**T4 — Repositories are in-memory for V0.**
`infrastructure/{aggregate}.rs` implements the trait declared in
`domain/repository.rs`, backed by `HashMap<Id, Aggregate>` held by the
application layer. Kit rule **B27** (sqlx macros) does not apply — no
DB exists. New impls (SQLite, etc.) drop in alongside if/when justified.

**T5 — Save / load are use cases.**
`use_cases/save_game/` and `use_cases/load_game/` orchestrate the World
snapshot. The `serde_json` + tempfile-rename machinery lives in
`shared/infrastructure/persistence.rs`. Aggregates do not own save/load
logic.

**T6 — `shared/infrastructure/scheduler.rs` drives ticks.**
Owns the real-time timer and the player-chosen cadence (`SimSpeed` →
Hz from `balance.json`). It does **not** touch `World` or call the
orchestrator directly — that would split ownership. Instead it enqueues
`tick_world::WorldCommand::AdvanceTick` onto the world actor's queue, so
the looper stays the single owner and applies the tick FIFO alongside
player intents (see `docs/spec/engine.md`, ENG-010/021).

### Multi-aggregate scaling (no V0 case)

Per kit issue #18, when a BC has multiple aggregates, files in each
layer gain aggregate prefixes; structure stays flat:

```
context/fleet/
├── api.rs
├── application/
│   ├── error.rs
│   ├── ship_service.rs
│   ├── crew_service.rs
│   └── mod.rs
├── domain/
│   ├── ship.rs
│   ├── crew.rs
│   ├── ship_repository.rs                 # or repository/{ship,crew}.rs if it grows
│   ├── crew_repository.rs
│   ├── error.rs
│   └── mod.rs
├── infrastructure/
│   ├── ship.rs
│   ├── crew.rs
│   └── mod.rs
└── mod.rs
```

### What's skipped for V0

- `shared/infrastructure/db.rs`, `shared/infrastructure/uow.rs` (kit B0) — no DB.
- `migrations/` — no DB.
- `sqlx prepare` — no DB.
- `reviewer-sql` agent — has nothing to review.

---

## Frontend — `src/`

Per kit F1, one folder per V0 feature. Features map to UI surfaces, not
1:1 to backend bounded contexts.

```
src/
├── features/
│   ├── space_view/             # PixiJS canvas: bodies, ship, route line
│   │   ├── canvas/
│   │   ├── shared/             # presenter, view-model types
│   │   ├── gateway.ts          # listens to backend tick events
│   │   ├── store.ts            # Zustand render-state cache
│   │   └── index.ts
│   ├── simulation/             # top bar: pause/play, save/load
│   │   ├── controls/
│   │   ├── shared/
│   │   ├── gateway.ts          # invoke pause / save_game / load_game
│   │   └── index.ts
│   ├── routes/                 # sidebar: pick body→body, assign ship
│   │   ├── route_picker/
│   │   ├── shared/
│   │   ├── gateway.ts
│   │   └── index.ts
│   └── ledger/                 # credits + cargo readout
│       ├── readout/
│       ├── shared/
│       ├── gateway.ts
│       └── index.ts
├── shell/
│   └── AppShell.tsx            # layout chrome (header/sidebar/content slot)
├── ui/
│   ├── components/             # generic widgets (button, panel, …)
│   ├── format/                 # cross-feature formatters (currency, time, …)
│   ├── hooks/                  # generic React hooks (useFuzzySearch, …)
│   ├── icons/                  # facade re-exporting from assets/icons/ui
│   └── theme.ts                # palette mirror — keep in sync with styles/index.css
├── infra/                      # platform adapters ONLY
│   ├── logger.ts               # F15 — replaces console.*
│   └── i18n/                   # planned — F16 i18n runtime adapter
├── styles/
│   └── index.css               # Tailwind v4 entry + @theme palette tokens
├── App.tsx                     # provider tree / app entry (F0 root singleton)
├── router.tsx                  # planned — cross-feature navigation (F23)
├── bindings.ts                 # generated by specta — DO NOT EDIT
└── main.tsx                    # createRoot(root).render(<App />) — React 19 entry
```

### Bucket mandates (kit F28)

Each top-level `src/` bucket MUST reject what belongs in the others —
the negative half is what does the diagnostic work.

- **`infra/`** — talks to a platform/runtime outside our control
  (logger sink, browser storage, i18n library, Tauri plugins). Pure
  helpers, formatters, and stateful UI runtime do **not** belong here.
- **`ui/`** — reusable UI primitives. No domain terms, no Tauri calls.
  Widget runtime state colocates with the widget (e.g. a future
  `ui/components/snackbar/snackbarStore.ts` next to `Snackbar.tsx`).
- **`features/`** — user-facing surfaces. May own a gateway. A feature
  folder anywhere else in the tree (inside `infra/`, inside `ui/`) is
  a misclassification.
- **`shell/`** — global layout chrome (header/sidebar/content slot). One
  instance, not reusable. `App.tsx` / `router.tsx` are root singletons.

The framework-resource exception (`styles/`, `assets/`, `public/`) sits
outside the 4-bucket discipline because Vite tooling expects those
paths. They hold resources, not code.

### Notes

- **One feature = one gateway.** V0 keeps gateways thin.
- **PixiJS lives only in `space_view/canvas/`** — keeps the renderer
  swap (D4) contained.
- **Tailwind v4** loads via `@tailwindcss/vite` in `vite.config.ts`.
  Palette tokens live in `src/styles/index.css` under `@theme`
  (`--color-deep`, `--color-accent`); `src/ui/theme.ts` mirrors the
  same hex values for PixiJS shaders that can't read CSS vars.
- **Component logic** lives in colocated hooks (`useX.ts`, kit F10).
  App-wide state lives in Zustand stores under `infra/` (F28); feature-
  scoped state in a feature's `store.ts`.
- **`ui/format/` and `ui/hooks/`** are reserved for cross-feature
  formatters and generic React hooks; create on first use, do not
  pre-stub.

---

## Tests layout

```
src-tauri/
├── src/.../{module}.rs    # inline #[cfg(test)] for unit tests (kit B34)
└── tests/
    ├── tick_world.rs      # integration: full tick cycle
    └── save_load.rs       # integration: roundtrip a World

src/features/{feat}/{subfeat}/{subfeat}.test.tsx  # vitest + testing-library/react
```

E2E (`tests-e2e/`) deferred past V0.

---

## Static reference data

```
assets/data/
├── bodies.json            # Earth, Moon definitions
├── ships.json             # ship class catalog (V0 has one entry)
└── resources.json         # resource catalog (V0 has one entry)
```

Loaded once at app boot via `shared/infrastructure/persistence.rs` (or
a sibling `shared/infrastructure/reference_data.rs` if it grows).

**Format = JSON.** Godot reads JSON natively (`JSON.parse()`); same
`serde_json` crate handles save state.

---

## Build artifacts (gitignored)

```
src-tauri/target/
src-tauri/.local/         # reserved for future, empty in V0
node_modules/
dist/
```

---

## Open sub-decisions before scaffolding

- **Workspace or single crate?** Single crate (`src-tauri/`) for V0;
  revisit only if T1 discipline becomes hard to enforce.
- **Repository trait location** — `domain/repository.rs` (BC-level) for
  V0 single-aggregate contexts; switch to per-aggregate
  `domain/{aggregate}_repository.rs` when a BC adds a second aggregate.
- **Specta builder location** — `shared/infrastructure/specta_builder.rs`,
  no project-specific divergence (kit B3 still applies).
- **Zustand vs other state** — assumed per kit F1; switching costs
  nothing now.
