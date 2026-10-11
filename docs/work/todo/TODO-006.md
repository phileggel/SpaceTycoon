# TODO-006 — (frontend) — Each ship shows its state as a badge

Dictated by the owner on 2026-10-11, looking at the DEBT-027 proposal: whether a ship is
in transit, idle or loading deserves more emphasis than a line of text in the card — a
badge, for example next to the tier badge (`FERRY`).

**User value:** the player sees at a glance, down the fleet list, which ships are under
way, which are loading and which are idle.

**Done when:** each ship card carries a state badge beside its tier badge, worded from
the activity the backend reports (LIN-027) — in transit, loading, idle; the badge changes
with the ship's activity; the rule extends the ship-lines spec (LIN) and is covered by
tests. Drafted by the agent from the owner's words: to validate in `/plan-queue`.

**Design:** needed

**Open questions:** does a ship that is to park on arrival (DEBT-027) get a badge of its
own, or keep the text that replaces its Unassign control? Does the status text under
`AGE` stay as it is beside the badge?
