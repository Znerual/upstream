# 2026-12-27: Works on transport sections, third try: effect by kind holds, the place fails again

Roadmap item 28, phase 3, third try after entry 2026-12-27-21. Protocol, freeze, result and diagnosis: `docs/research/transport.md`, section 24. The protocol was committed before any fit (3c8bcaae), the numbers were frozen before the test (8ce2de21), each part ran once. No limit was changed.

- **Records.** Norwegian road data bank (NLOD 2.0): protection structures and slides. DriveBC messages 2006 to 2025 (Open Government Licence British Columbia). Avalanche outlines of South Tyrol since 2007/08 (CC0). Weather from ERA5-Land, terrain from Copernicus GLO-30, forest from ESA WorldCover.
- **Halves.** British Columbia by cells of one degree. South Tyrol and the Norwegian sites are test only.

| Rule | Limit | Result | |
|---|---|---|---|
| A1 power (Norway, 51 new sites with a closure before) | at least 10 | 106.4 closures expected without the works | passed |
| A2 effect exists | 5 % | 14 closures after the works, 202 before; chance below 0.0001 | passed |
| A3 size, all kinds | in the 90 % range | 17.3 expected with the frozen `e`, range 10 to 26; 14 seen | passed |
| A3 tunnel or moved road, 27 sites | in the 90 % range | 8.2 expected, range 3 to 14; 3 seen (88.3 without the works) | passed |
| A3 dam or basin, 16 sites | in the 90 % range | 3.0 expected, range 0 to 6; 3 seen (10.4 without) | passed |
| A4 nothing built (British Columbia, test half) | 0.8 to 1.25 | 1.40 | **failed** |
| A5 worst tenth of the stretches | 0.67 to 1.5 | 634 closures, model 387, ratio 1.64 | **failed** |
| A6 closed days a stretch and year | 0.5 to 2 | 1.07 (record 0.152 days) | passed |
| B1 total, 1,658 closures in 20 years | 0.67 to 1.5 | 0.95 | passed |
| B2 by section, British Columbia, 332 stretches | at least 0.5 | 0.23 | **failed** |
| B2 by section, South Tyrol, 299 stretches | at least 0.5 | 0.20 | **failed** |
| B3 false places | at most 0.33 | 0.36 | **failed** |
| B4 power | at least 5 | 141 stretches; 55 in South Tyrol | passed |
| B5 no work | as on main | no library code is changed | passed |
| C1 a real work pays | 63 to 100 % | 12 % of 84 secured sections | **failed** |
| C2 more often than where nothing was built | more | 12 against 5 % (917 sections) | passed |

**Verdict: failed. No work enters the build menu; no game code.**

- The effect of a work by its kind holds on unseen sites: tunnel or moved road 0.91, dam or basin 0.71. Galleries and snow bridges have too few closures for a verdict; at the snow bridges there were more closures after than expected without them (8 against 4.4).
- The terrain does not find the stretch that closes. The record of earlier years does (0.75 to 0.83), seen after the test, so no evidence for a rule.
- A work that protects a road alone pays on 12 % of the secured sections by the Austrian guideline. The Austrian share of 83 % is from projects that protect houses as well, so C1 compared two different things.
- Closures for control in British Columbia rose after 2015; the messages changed their form in 2019, and the two were not separated.
- Not tested: Austria, railways, torrents, slides and rockfall.

Needed before another try: a record of closures by place in Austria (road departments of Vorarlberg or Tyrol) or avalanche outlines, which only the owner can ask for.
