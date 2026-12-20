# Contract — Save Game

> Domain: save_game (the save slot)
> Last updated by: save-game (SAV)

## Commands

| Command         | Args | Return     | Errors (wire `code`)                                                  |
| --------------- | ---- | ---------- | --------------------------------------------------------------------- |
| `save_game`     | —    | `SaveSlot` | `SaveFailed`, `UnknownError`                                          |
| `get_save_slot` | —    | `SaveSlot` | —                                                                     |
| `load_game`     | —    | `Cadence`  | `NoSavedGame`, `SaveUnreadable`, `SaveVersionUnknown`, `UnknownError` |

> The three commands fail with `SaveGameError`: `SaveError` plus the engine's
> `TickWorldTask`, which carries `UnknownError` (engine contract). Every variant reaches the wire as `{ "code": ... }`.
>
> `save_game` (SAV-010 to SAV-015) writes the running game to the slot and
> answers what the slot now holds (SAV-030). `SaveFailed` means the saved game
> could not be written; the slot keeps what it held (SAV-012).
>
> `get_save_slot` (SAV-030, SAV-031) never returns an error: a slot that cannot
> be read is itself an answer (`unreadable`). Its signature carries
> `SaveGameError` only because an asynchronous command must.
>
> `load_game` (SAV-020 to SAV-027) replaces the running world with the saved
> one, paused, and answers the cadence it runs at. `SaveUnreadable` covers a
> file that is not a saved game (SAV-022) and one that does not hold a valid
> world (SAV-023).

## Shared Types

```rust
// `Cadence` — the speed the world runs at and its tick period — is defined by
// the engine contract.

// What the slot holds (SAV-030). Tagged by `kind` in kebab-case (`empty`,
// `saved`, `unreadable`).
enum SaveSlotState {
    Empty,
    Saved { tick: Tick },   // the tick the game was saved at, whatever its version
    Unreadable,
}

struct SaveSlot {
    state: SaveSlotState,
    can_load: bool,         // a load may be asked for: the slot is not empty (SAV-031)
}

// The save file's own refusals.
enum SaveError {
    NoSavedGame,
    SaveUnreadable,
    SaveVersionUnknown { version: u32 },
    SaveFailed,
}
```

## Events

| Event       | Payload                                                                                                    |
| ----------- | ---------------------------------------------------------------------------------------------------------- |
| _none here_ | An accepted load publishes the loaded world on the engine's `world-updated` stream (ENG-014), like a tick. |

## Changelog

- 2026-10-04 — Added by `save-game` (SAV): `save_game`, `get_save_slot`, `load_game`; `SaveSlot`, `SaveSlotState`, `SaveError`.
- 2026-12-20 — `Cadence` and `UnknownError` are defined by the engine contract. No wire change.
