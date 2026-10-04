# Trigram Registry

Single source of truth for spec trigrams across the project. Every
`docs/spec/{feature}.md` registers its 3-letter trigram here to prevent
collisions. Rules are referenced by `{TRIGRAM}-NNN` (e.g. `LIN-010`).

| Trigram | Spec Name    | Description                                                                               | Status   |
| ------- | ------------ | ----------------------------------------------------------------------------------------- | -------- |
| LIN     | Ship Lines   | Cyclic ship itineraries with auto-shuttle + assignment                                    | active   |
| SHB     | Ship Builder | Engine + payload ship assembly and operating economy                                      | planning |
| ENG     | Engine       | Simulation core: looper-owned World, intent messages, fixed tick, publish resulting world | active   |
| SAV     | Save Game    | Manual save to a single slot and load back, with what is rejected                         | active   |
| MKT     | Market       | One resource, a stock and a price at each body, freight earning the price difference      | active   |
