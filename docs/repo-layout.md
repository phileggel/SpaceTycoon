# Repo layout — V0

> Backend follows the **gold layout** in `backend-rules.md` (B0,
> B37–B43) and `ddd-reference.md`. This doc remains canonical for
> project-specific tightening (pure domain crate, no SQLite, etc).
>
> Frontend follows F1 plus the top-level `src/` layout in
> `frontend-rules.md` (F28) — four buckets with sharpened mandates.

---

## Top-level tree

```
SpaceTycoon/
├── crates/engine/         # the rules and the world, without Tauri or tokio
├── src-tauri/             # Rust + Tauri shell, root of the Cargo workspace
├── src/                   # React 19 + Tailwind v4 + PixiJS frontend
├── assets/                # static art + data (loaded at boot)
│   ├── icons/
│   ├── sprites/
│   ├── shaders/
│   ├── data/              # JSON reference data (Godot-native)
│   └── CREDITS.md
├── docs/                  # project docs (workflow, repo-layout, codex, conventions)
│   └── codex/             # cross-linked entity reference — see docs/codex/README.md
├── scripts/               # quality, release and review helpers
├── .claude/               # agents + skills
├── .githooks/             # commit-msg, pre-commit, pre-push
├── e2e/                   # WebDriverIO E2E: the built game through its window
├── CLAUDE.md
├── justfile
├── package.json
├── tsconfig.json
└── vite.config.ts
```

---

## Backend — `crates/engine/src/` and `src-tauri/src/`

One tree over two crates. `context/`, `shared/domain/` and the world (with its thin
orchestrator) live in `crates/engine/src/`; what needs Tauri or tokio — `api.rs`, the actor,
the scheduler, the wiring — and, for now, the saves live in `src-tauri/src/`.

```
├── shared/                                # cross-cutting (B42)
│   ├── application/
│   │   └── error.rs                       # shared InfrastructureError catch-all
│   ├── domain/                            # Shared Kernel — `Capability`
│   └── infrastructure/
│       ├── event_bus/
│       │   ├── bus.rs
│       │   ├── event.rs
│       │   └── mod.rs
│       ├── logger.rs                      # tracing facade + BACKEND const
│       ├── specta_types.rs
│       ├── specta_builder.rs              # ONLY place commands are registered (B3)
│       ├── persistence.rs                 # serde_json file primitives (used by save/load use cases)
│       └── scheduler.rs                   # the ticker — interval that enqueues tick_world::WorldCommand::AdvanceTick
├── context/
│   ├── cartography/
│   │   ├── api.rs                         # Tauri commands for this BC (B16)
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
│   │   └── mod.rs                         # BC public surface (B14)
│   ├── fleet/                             # same shape — ship aggregate
│   ├── logistics/                         # same shape — route aggregate
│   └── economy/                           # same shape — market aggregate
├── use_cases/
│   ├── shared/                            # what several use cases share (B18)
│   │   ├── game_persistence.rs            # GamePersistence — the orchestrator behind save and load
│   │   └── save_error.rs
│   ├── save_game/
│   │   ├── api.rs                         # thin commands over GamePersistence
│   │   └── mod.rs
│   ├── load_game/                         # same shape
│   └── tick_world/                        # api.rs, orchestrator.rs, error.rs, mod.rs
├── lib.rs                                 # app wiring
└── main.rs                                # Tauri entry point
```

### Conventions (per `backend-rules.md` B0, B38–B43)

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
6. **Layer folders kept even when empty/small** — `shared/domain/` holds
   `Capability` and its sets; the folder documents the layering and is the spot
   for Shared Kernel content (`ddd-reference.md` § Shared Kernel).

### Project-specific tightenings

**T1 — Domain purity (Godot portability rule).**
The entire `context/{ctx}/domain/` subtree, plus `shared/domain/`, MUST
NOT import:

- `tauri`, `tokio`, `sqlx`, `serde_json`, anything I/O.
- `serde` derives are allowed (declarative, no runtime).
- `anyhow` is allowed for error returns.

The folders live in `crates/engine/`, so any shell can run them. Its dependency
tree holds neither Tauri nor tokio (`crates/engine/tests/dependencies.rs`); `serde_json`
and I/O inside `domain/` are for the reviewer to refuse, as the crate uses
`serde_json` elsewhere.

**T2 — Aggregates own their state-dependent invariants** (B37).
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

**T3 — Rejection-layer rule for errors** (`ddd-reference.md` § Errors).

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
application layer. Rule **B27** (sqlx macros) does not apply — no
DB exists. New impls (SQLite, etc.) drop in alongside if/when justified.

**T5 — Save / load are use cases.**
`use_cases/save_game/` and `use_cases/load_game/` each expose their
commands; one orchestrator, `GamePersistence` in `use_cases/shared/`, does
the work of both, so neither use case imports the other (B18). The
tempfile-rename and capped-read primitives live in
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

Per B41, when a BC has multiple aggregates, files in each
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

- `shared/infrastructure/db.rs`, `shared/infrastructure/uow.rs` (B0) — no DB.
- `migrations/` — no DB.
- `sqlx prepare` — no DB.

---

## Frontend — `src/`

Per F1, one folder per V0 feature. Features map to UI surfaces, not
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

### Bucket mandates (F28)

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
- **Component logic** lives in colocated hooks (`useX.ts`, F10).
  App-wide state lives in Zustand stores under `infra/` (F28); feature-
  scoped state in a feature's `store.ts`.
- **`ui/format/` and `ui/hooks/`** are reserved for cross-feature
  formatters and generic React hooks; create on first use, do not
  pre-stub.

---

## Tests layout

```
src-tauri/
├── src/.../{module}.rs    # inline #[cfg(test)] for unit tests (B34)
└── tests/
    ├── tick_world.rs      # integration: full tick cycle
    └── save_load.rs       # integration: roundtrip a World

src/features/{feat}/{subfeat}/{subfeat}.test.tsx  # vitest + testing-library/react
```

E2E lives in `e2e/` (`wdio.conf.ts`, `just e2e`): the built game driven through its real window.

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

- **Repository trait location** — `domain/repository.rs` (BC-level) for
  V0 single-aggregate contexts; switch to per-aggregate
  `domain/{aggregate}_repository.rs` when a BC adds a second aggregate.
- **Specta builder location** — `shared/infrastructure/specta_builder.rs`,
  no project-specific divergence (B3 still applies).
- **Zustand vs other state** — assumed per F1; switching costs
  nothing now.
