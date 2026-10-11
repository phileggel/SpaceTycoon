# TODO-007 — (fullstack) — Capabilities replace tiers

Dictated by the owner on 2026-10-11, while settling TODO-004. Today a ship has one class
on a ladder (`ferry < lunar < planetar < …`) and may fly any line at or below it — which
would let a Moon ship land on Earth. The owner's model instead: a ship has **capabilities**
— atmospheric, deep space, later interstellar and others — "all or not"; the engine
matters but is not the only thing that can give one. A ship that climbs out of Earth's
gravity and a ship that goes to the Moon are different ships.

**User value:** the player reads on a ship what it can do and on a line what it needs,
and understands at once why a ship can or cannot take a line.

**Done when:** a ship has the capabilities its blocks give it — today, its engine; a
route says the capabilities it needs, and a line needs those of all its legs; a ship may
take a line only if it has every capability the line needs, and is told which is missing
when it does not; the tier and its ladder are gone from the rules, the data, the wire and
the screens; every existing engine gives `atmospheric` and both existing routes need it,
so the game plays exactly as before; the ship card shows what the ship can do and each
line what it needs; the rules amend the ship-builder and ship-lines specs (SHB-013,
LIN-012) and are covered by tests, the game session and the real-window run included.
Drafted by the agent from the owner's words.

**Design:** needed

**Open questions:** the names shown to the player — `atmospheric` and `deep space`
proposed, the owner also said `interstellar` for later. A game saved by 0.3.0 holds
tiers: is it refused with the existing "saved by another version" message, or converted
on load?
