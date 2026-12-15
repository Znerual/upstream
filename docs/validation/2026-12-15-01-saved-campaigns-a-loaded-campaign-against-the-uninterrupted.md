# 2026-12-15: Saved campaigns: a loaded campaign against the uninterrupted one

Branch `feature/save-load`, format 1 (`docs/modules/save.md`). `save_check compare PACKAGE BEFORE AFTER` plays a campaign
with orders, laws, research and stations, saves it with an open plan, plays on, and lets a new process load the file and
play the same seasons. Per season it compares checksums over every bit of the daily outflow of all units, the country
state, the score, the derived facts and the whole state of campaign, game and basin.

| Package | Path | Seasons before + after | Open orders | Result | File, MB |
|---|---|---|---:|---|---:|
| Opponitz | CPU | 12 + 8 | 2 | identical | 0.26 |
| Opponitz | CPU | 300 + 20 and 301 + 20 (generated weather) | 0 and 1 | identical | 0.62 and 0.60 |
| Opponitz | GPU | 12 + 8 | 2 | identical | 0.25 |
| Opponitz | GPU | 302 + 20 (generated weather) | 1 | identical | 0.61 |
| Greimpersdorf | CPU | 40 + 12 | 2 | identical | 0.46 |
| Greimpersdorf | CPU | 303 + 12 (generated weather) | 1 | identical | 0.96 |
| Greimpersdorf | GPU | 300 + 12 (generated weather) | 0 | identical | 0.95 |
| Austria (package of 2026-12-15 17:59) | CPU | 8 + 4 | 2 | identical | 17.5 |
| Austria | GPU | 20 + 4 | 1 | identical | 18.0 |

Austria: the state is taken in 0.08 to 0.6 s and written in 0.5 to 2.1 s on another thread; the load takes 4.8 s (CPU) and
14.8 s (GPU), against 131 s and 373 s for a new campaign, which computes the flood record when the cache lacks it. Times
under heavy load of the machine.

**Faults found on the way.** The test that the fields listed as static data do not change while playing found two that do:
the hazard record of the units and the surface elevation of the glacier bands. Without it a save would have lost both.
The second led to a third: the bands of two glaciers in one unit change places when one sinks below the other, so their
static terrain factor is now found by its content and not by its position.

**Not covered:** the country after the record (300 seasons take too long for this check) and saves made by one computing
path and continued on the other, which load but follow the small differences between the paths.
