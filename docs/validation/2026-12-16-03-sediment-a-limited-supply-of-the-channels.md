# 2026-12-16: Sediment: a limited supply of the channels

Question: the Steyr carries 6 times and the Drau at Lavamuend 3.4 times the observed suspended load. Both loads are mostly
channel erosion, which takes a share of the unused transport capacity as if the bed held any amount of fines (SWAT 2009,
section 7:2.2.1). Does a store that floods empty and the years refill correct them?

**Model** (`sim/upstream-sim/src/sediment/channel.rs`). Banks and side slopes hand every km of stream a yearly amount of
fines times the lithology factor of the unit. It fills a store of two years of supply; channel erosion takes no more than
the store holds. One new constant, t per km and year.

**Method.** `country run` on the 10 km network, 30 eHYD gauges, 2008-2023, the split into sets A and B of the entry 2026-11-25-02.
Score: mean absolute logarithm of simulated over observed mean annual load. Decided on set A; set B reports. The other
constants (`c_sp` 0.0015, channel erodibility 0.15, glacial flour 2000 mg/L) stay.

| Supply, t/km/yr | Set A | median | within x2 | Set B | median | within x2 |
|---|---:|---:|---:|---:|---:|---:|
| unlimited (before) | 0.367 | 1.05 | 13 of 15 | 0.590 | 1.01 | 10 of 15 |
| 100 | 0.468 | 0.82 | 11 | 0.642 | 0.74 | 8 |
| 200 | 0.347 | 0.88 | 13 | 0.576 | 0.82 | 10 |
| 300 | 0.321 | 0.93 | 14 | 0.554 | 0.87 | 11 |
| **450 (adopted)** | **0.317** | 0.98 | 14 | **0.548** | 0.92 | 10 |
| 600 | 0.328 | 1.01 | 14 | 0.554 | 0.96 | 10 |

The best value on A is also the best on B. All gauges: 23 of 30 within a factor 2 before, 24 now; quartiles of the ratio 0.75 /
1.61 before, 0.67 / 1.37 now. (The "before" of this entry differs from the 22 of 30 of 2026-12-15 because the hydrology changed
with the hourly step.)

| River, gauge | Set | Observed t/km2/yr | Ratio before | Ratio now |
|---|---|---:|---:|---:|
| Steyr, Pergern | B | 25 | 5.98 | 4.80 |
| Drau, Lavamuend | B | 24 | 3.37 | 2.01 |
| Drau, Amlach | A | 137 | 2.27 | 1.87 |
| Drau, Dellach | B | 237 | 1.98 | 1.53 |
| Isel, Lienz | A | 361 | 1.88 | 1.37 |
| Traun, Wels | A | 30 | 1.80 | 1.43 |
| Ziller, Hart | B | 255 | 1.61 | 1.36 |
| Salzach, Golling | B | 192 | 1.52 | 1.32 |
| Lech, Lechaschau | B | 418 | 0.40 | 0.35 |
| Brixentaler Ache, Bruckhaeusl | B | 511 | 0.34 | 0.32 |
| Grossache, Koessen | A | 362 | 0.36 | 0.36 |

**Drau.** The excess at Lavamuend was inherited from the rivers above the chain; with their supply limited the trapping of
the chain is about right.

**Steyr.** Still 4.8 times too high. A supply of 100 t/km/yr would bring it to 2.3 but takes the Lech to 0.15 and the Brixentaler
Ache to 0.16. The Lech lies in carbonate rock as the Steyr does and carries 17 times its yield. No layer we hold separates the two. Looked at again unit by unit: of the 107,000 t a
year at Pergern 104,000 come from the channels and 3,000 from the hillslopes. The Klaus reservoir passes 60,000 t; the channels of
the 330 km2 below it add 47,000 t, twice the whole observed load (22,500 t). A better trapping at Klaus could therefore not close the
gap. The other pools of the NGP survey on the Steyr (5 km in all) hold about 0.2 million m3 and trap nothing. What is left
is the supply of the channels of this one valley, and the open data give no reason to set it lower than on the Lech. No
change was made.

**Reservoirs: not improved.** Surveyed filling of Habersack 1996 (table 1), simulated over surveyed:

| Reservoir | Before | Now |
|---|---:|---:|
| Schlegeis | 3.83 | 3.28 |
| Gepatsch | 1.96 | 1.26 |
| Mooserboden | 0.86 | 0.78 |
| Durlassboden | 0.35 | 0.31 |
| Tauernmoos | 0.32 | 0.28 |

The spread stays at a factor of about 12. The surveys measure the whole deposit with the bed load, of other decades; the
model has suspended load only. The four reservoirs of the middle Drau keep 1.10 Mt a year (1.25 before).

**Tested, not adopted** (set A / set B): supply growing with the square root of the channel gradient 0.326 / 0.562 and a fifth of the
supply in karst 0.362 / 0.599, against 0.321 / 0.554 at the same 300 t; channel erodibility 0.30 with 200, 300 and 450 t 0.345,
0.327 and 0.332 on A, 0.60 with 200 and 300 t 0.384 and 0.406; with erodibility 0.30 and 300 t, `c_sp` 0.001 and 0.002 0.334
and 0.367. Store of one or five years instead of two: 0.321 and 0.319 on A, so its size is not identified.

Reproduce: `upstream-cli country run ... --sediment DIR --sediment-gauges CSV --sediment-params TOML` with `[channel_supply]
t_per_km_year` changed.
