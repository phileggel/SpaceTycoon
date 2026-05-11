# Asset pipeline — V0

> Operating manual for V0 visuals. Strategy summary lives in
> `docs/roadmap.md`; this document is the how.

---

## V0 needs

- **UI icons** — buttons, status indicators (~20 icons).
- **Resource icon** — the single V0 resource.
- **Ship sprite** — one silhouette for the V0 ship.
- **Two celestial bodies** — Earth + Moon, both from one procedural
  shader with different uniforms.
- **Background** — solid gradient. No nebulae in V0.

Out of V0: portraits, station art, multi-zone backgrounds, animations,
particle effects.

---

## Sources

| Need          | Source                               | License   |
| ------------- | ------------------------------------ | --------- |
| UI icons      | Lucide                               | MIT/ISC   |
| Resource icon | game-icons.net                       | CC-BY 3.0 |
| Ship sprite   | game-icons.net (top-down silhouette) | CC-BY 3.0 |
| Earth + Moon  | Procedural GLSL shader (custom)      | n/a       |
| Background    | CSS / Pixi gradient (custom)         | n/a       |

CC-BY 3.0 attributions go in `assets/CREDITS.md`.

---

## Palette

Locked: **`deep = #0A1628`** (navy) + **`accent = #FF8C42`** (warm
orange). Sci-fi propaganda-poster vibe; warm-on-cold contrast pairs
cleanly with vector silhouettes. Both land in code as
`theme.palette.deep` / `theme.palette.accent`. Two colors only;
everything in V0 respects them:

- Icons recolor via CSS `currentColor` for React, or tinted Pixi
  sprites for the space view.
- Shader output quantizes to the two colors via uniforms.
- Background = `linear-gradient(deep → slightly-darker-deep)`.

---

## Folder layout

```
assets/
├── icons/
│   ├── ui/              # Lucide SVGs, kebab-case
│   └── resources/       # game-icons.net SVGs
├── sprites/
│   └── ships/           # SVG, 64×64 baseline
├── shaders/
│   └── planet.frag      # one shader, both bodies
└── CREDITS.md
```

`assets/data/` (JSON files for static reference data — Godot-native
format) lives alongside but is not an art surface — see
`docs/roadmap.md` → Persistence.

---

## Naming

- `kebab-case.ext`.
- Resource icons match the domain `ResourceId`:
  `assets/icons/resources/{resource-id}.svg`.
- Ship sprites match the ship class: `assets/sprites/ships/{class-id}.svg`.

---

## React + Pixi integration

- **UI icons (React):** import from a single facade
  (`src/ui/icons/index.ts`). Recolor via CSS `currentColor`.
- **Pixi sprites:** preload via Pixi's asset loader at app boot;
  `PIXI.Texture.from('/assets/sprites/...')`.
- **Shader:** one `PIXI.Filter` instance, reused for every body.
  Uniforms = `seed`, `palette[2]`, body-specific tuning.
- **Hot-reload:** Vite serves `assets/` as static; SVG / shader edits
  propagate without rebuild.

---

## Fallback (V0 only)

If the procedural shader doesn't land in time:

- Earth + Moon = solid colored circles (deep + accent), with a 1 px
  rim ring. Ships still over a gradient background. Game still ships.

The duotone floor is the fallback for everything: a screen of two
colors with a vector ship on it reads as intentional minimalism, not
broken.
