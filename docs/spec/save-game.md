# Business Rules — Save Game (SAV)

## Context

The player saves the game by hand and finds it again later: ships, credits,
clock. There is one slot. A saved game is a snapshot of the engine's world
(`ENG`); the intent log (ENG-024) is not part of it.

The format is the locked one (`ARCHITECTURE.md` § Locked decisions): JSON, one
file per slot in the application's data folder, with a format version.

Loading a saved game is not the "world load" of SHB-016, SHB-054, LIN-050,
LIN-051 and LIN-053: those describe the start of a new game. A load grants no
baseline ship and no starting credits; what it checks is stated here (SAV-023).

A load is the one message that carries a world to the looper (ENG-011 says a
message never does): the world is not computed by the sender but read from the
slot and checked before it is sent (SAV-023). The intent log (ENG-024), when it
is built, will have to start anew at a load; that is its entry's concern.

Terms: the **slot** is where the game is saved, and holds at most one **file**;
a **saved game** is a file written by a save, of whatever version — only one this build reads can be loaded (SAV-021); the **running game** is
the world being played and the speed it runs at; **to save** and **to load**
are the two actions.

---

## Entity Definition

### Saved game

What the slot's file holds.

| Field     | Business meaning                                                                                      |
| --------- | ----------------------------------------------------------------------------------------------------- |
| `version` | The format the file was written in. This build writes and reads version 2.                            |
| `world`   | The world as it was: tick, credits, bodies, routes, ships, lines, and what SAV-011 lists beside them. |

The catalogs and the balance are not saved: they are the build's.

### Save slot

What the view is told about the slot.

| Field      | Business meaning                                                                       |
| ---------- | -------------------------------------------------------------------------------------- |
| `state`    | Empty; a saved game with the tick it was saved at; or a file that is not a saved game. |
| `can_load` | Whether a load may be asked for.                                                       |

---

## Business Rules

### Saving (010–019)

**SAV-010 — A save writes the running game to the slot (backend)**: Saving writes the running game, as it stands between two messages of the looper (ENG-012), to the single slot in the application's data folder, replacing the file the slot held.

**SAV-011 — A saved game holds everything the game needs to go on (backend)**: Beside its ships, credits and clock, a saved game holds the ships unassigned mid-leg that still have to finish it before parking (LIN-041), the number the next ship built will take, each market with the stock its tick began with (MKT-010, MKT-023), each freighter's hold (MKT-032) and the latest delivery (MKT-041). The next-ship number only grows, so a ship built after a load never takes the id of a ship built before the save, even one scrapped since.

**SAV-012 — The slot is replaced whole or not at all (backend)**: The slot is replaced in one step once the new saved game is completely written. A save that cannot be written is rejected, and the slot keeps the saved game it held.

**SAV-013 — Saving changes nothing in the running game (backend)**: A save does not change the world, publishes no world (ENG-014) and leaves the speed as it is.

**SAV-014 — Only a save changes the slot (backend)**: Nothing but a save writes the slot: advancing the world, changing its speed, building, scrapping or assigning a ship, loading, and closing the game all leave it as it was.

**SAV-015 — A loaded game goes on as the saved one would have (backend)**: With the same catalogs and balance and the same player actions, a game loaded from a saved game progresses tick for tick as the running game it was saved from (ENG-023).

### Loading (020–029)

**SAV-020 — A load replaces the running game with the saved one (backend)** _(Amends ENG-011)_: Loading replaces the world with the saved one, at the tick it was saved at, and publishes it (ENG-014).

**SAV-021 — A saved game from another format version is rejected (backend)**: A load is rejected when the file's version is not the one this build reads. No other version is converted. This reason is given before any other about the file.

**SAV-022 — A file that is not a saved game is rejected (backend)**: A load is rejected when the file has no readable version, or, though of this build's version (SAV-021), cannot be read as a saved game.

**SAV-023 — A saved game that does not hold a valid world is rejected (backend)**: A load is rejected, with the one reason SAV-022 gives, when the saved world has two bodies, routes, lines or ships with the same id; a route whose duration is zero, that needs an unknown capability or that names an unknown body; a line that breaks LIN-050, LIN-051 or LIN-053; a ship whose engine or payload is not in the catalog, that names an unknown body, route or line, or whose progress on a leg exceeds the leg; a ship still to park that is not in the world; a next-ship number that is not above the number of every ship in the world, or that has no successor; a market or a hold that MKT-013 rejects; or a world without a body ships are delivered at (SHB-053). Nothing else about the saved world is checked.

**SAV-024 — With nothing saved, a load is rejected (backend)**: A load is rejected when the slot is empty.

**SAV-025 — A rejected load leaves the running game untouched (backend)**: When a load is rejected (SAV-021 to SAV-024), the world, its tick and its speed stay as they were, and no world is published.

**SAV-026 — A loaded game starts paused (backend)** _(Amends SHB-064)_: After a load the world is paused: pause becomes the selected speed, and any composing of a ship is ended, so a speed selected afterwards applies at once and ending the composing later restores nothing (SHB-067). No tick is applied to the loaded world until the player selects a speed: a tick already issued when the load is asked is applied to the running game if it comes before the replacement, and dropped otherwise.

**SAV-027 — A load is answered with the cadence (backend)** _(Amends ENG-032)_: An accepted load is answered with the speed the world now runs at and its tick period (ENG-032).

### What the slot holds (030–039)

**SAV-030 — The slot is reported (backend)**: When asked, and in answer to each save, the slot is reported as empty; as a saved game with the tick it was saved at, whenever that tick can be read — whatever the file's format version, and whether or not it would pass SAV-023; or, for any other file, as a file that is not a saved game.

**SAV-031 — A load may be asked for whenever the slot is not empty (backend)**: The report says whether a load may be asked for: whenever the slot is not empty. A load of a file that will be rejected is still offered, so the player is told why (SAV-021 to SAV-023).

### UX behavior (060–069)

**SAV-060 — The main view offers save and load (frontend)**: The main view carries a save control and a load control, and a line that says what the slot holds as reported (SAV-030). They are in the bar of the main view (LIN-066), where asking for a confirmation (SAV-061) moves nothing else in the bar: the confirmation takes the place of the load control, and the line, however long, the free room at its left, on two lines at most.

**SAV-061 — A load is confirmed before it is asked for (frontend)**: The load control first asks for confirmation, and the line says what the load replaces the running game with: the game saved at the reported tick, or the saved game when no tick is reported. The load is asked for only on confirmation; cancelling asks for nothing.

**SAV-062 — A rejected save or load says why (frontend)**: A rejection is shown as a sentence in the main view's alert; a load rejected for what the slot holds (SAV-021 to SAV-024) says the running game is unchanged.

**SAV-063 — The slot is asked for when the view appears (frontend)**: The main view asks what the slot holds when it appears. Until the answer, neither the controls nor the line are shown.

**SAV-064 — Load is offered on the reported verdict (frontend)**: The load control is enabled exactly when the report says a load may be asked for (SAV-031); the frontend does not judge the slot itself.

**SAV-065 — Keyboard focus follows the confirmation (frontend)**: Focus moves to the confirm control when the confirmation opens, and back to the load control when it is cancelled or once the load has finished.

**SAV-066 — The slot is asked for again after a rejected load (frontend)**: After a rejected load the view asks what the slot holds again, so the line shows what the slot holds now.

**SAV-067 — One save or load at a time (frontend)**: While a save or a load is in flight, the save and load controls are disabled.

---

> **Cross-spec amendments.** This spec deliberately amends rules of the
> `engine` and `ship-builder` specs; those specs are updated in lockstep:
>
> - **ENG-011** (messages are intents) → **SAV-020** (a load carries a world,
>   read from the slot and checked).
> - **ENG-032** (a change of cadence answers the effective speed) →
>   **SAV-027** (so does a load).
> - **SHB-064** (composing holds the world paused until composing ends) →
>   **SAV-026** (a load ends composing).

---

## Workflow

```
Save:  player → save → the game is read between two messages of the looper → the slot is replaced whole → the slot is reported
Load:  player → load → confirm → version checked → saved game read → world checked
            ├─ rejected → running game untouched, reason shown, slot reported again
            └─ accepted → world paused → world replaced and published → cadence answered
```

---

## UX Draft

### Entry Point

The bar of the main view, beside the speed control.

### Main Component

A group of two buttons, Save and Load, and one line beside them that says
what the slot holds.

### States

- **Not yet reported** — neither the controls nor the line are shown.
- **Empty slot** — "No saved game"; Load is disabled.
- **Saved game** — "Game saved at tick N"; Load is enabled.
- **Unreadable slot** — "The saved game cannot be read"; Load is enabled.
- **Confirming a load** — Load becomes Confirm load and Cancel; the line reads
  "Loading replaces the current game with the one saved at tick N", or "…with
  the saved one" when no tick is reported.
- **Working** — the controls are disabled while a save or a load is in flight.
- **Saved** — the line shows the new tick.
- **Loaded** — the saved world appears, paused.
- **Rejected** — the alert shows the reason.

### User Flow

Save → the line shows the new tick. Load → Confirm load → the saved world
appears, paused.

---

## Open Questions

- [x] Is a load offered when the slot is known to be unreadable? Yes (SAV-031): the load is offered and rejected with its reason.
- [x] Is a saved game from an older or newer build converted? No (SAV-021): it is rejected.
- [x] Can the game be saved while a ship is composed? The save control sits on the main view, which the build view covers; a save asked by any other means is accepted and changes nothing (SAV-013).
- [x] Does saving ask for confirmation? No: a save overwrites the slot at once; only a load is confirmed (SAV-061).
- [x] What do ship markers do on a load? They glide from where they were shown to their saved places like after any published world (ENG-026).
- [x] What becomes of a tick already issued when a load is asked? Applied to the running game if it comes before the replacement, dropped otherwise (SAV-026).
- [x] Is the saved world checked for more than SAV-023 lists (a ship on a route outside its line, a ship still to park that is not in transit)? No: the list is closed.
- [x] Is a game saved in format 2 before the Moon existed handled apart? No: format 2 was never released without the Moon, and a saved game carries its own world, so one made by a build in between loads as it was saved.
- [x] Does the player learn which version a rejected saved game has? No: the two reasons (SAV-021, SAV-022) share one sentence.
