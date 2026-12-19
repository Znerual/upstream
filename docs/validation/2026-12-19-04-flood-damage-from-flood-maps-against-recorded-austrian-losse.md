# 2026-12-19: Flood damage from flood maps against recorded Austrian losses

Task: replace the power law of the flood damage (`docs/modules/society.md`, Mandatory costs) by damage from flood maps per
unit and return period with asset values by land use (`docs/modules/flood-maps.md`), and compare both with the recorded
Austrian losses of 2002, 2005 and 2013. Branch `game/flood-damage-1` off main e66ef53. No parameter was fitted to these
years; the comparison was made once with the game's parameters and twice with protection values taken from FLOPROS.

### Method

`cargo run --release -p upstream-godot --example flood_record_damage -- <country package with flood/exposure.csv>
[record years] [regions]`: the 74 annual maxima of the flood record (1950-2023, `Game::simulated_annual_maxima`, the run
the flood statistics are fitted on) of every Austrian unit become the flood sites of a passive player (no levees) and are
valued with both models at the real GDP of the year (`mandatory::flood_damage`). One flood per unit and year; the game
counts every season. Package: `data/export/austria` of main (frozen 2026-12-19) with the table of the flood step
(909 units, 2,966 rows). Exposure check: people in the mapped HQ100 zone of the Austrian units 913,000 (Rechnungshof
2025/35: 957,000 in the HQ100 zone).

Recorded losses, converted to 2020 prices with the AMECO GDP deflator of Austria (2002: 72.13, 2005: 76.19, 2013: 87.95;
2020 = 100):

| Event | Nominal | 2020 prices | Source |
|---|---|---|---|
| August 2002 | about 2.9 bn EUR | about 4.0 bn | WIFO estimate (secondary); EUSF aid 134 MEUR at the 2.5 %/6 % rule consistent with about 3 bn |
| August 2005 (Vorarlberg, Tyrol, Styria) | 592 MEUR (derived) | 777 MEUR | EUSF aid 14.8 MEUR at 2.5 % of the direct damage |
| June 2013 | 866.5 MEUR | 985 MEUR | EUSF case study Austria 2013 (direct damage) |
| mean | 240 to 285 MEUR a year | | Rechnungshof 2025/35 |

### Result (million EUR at 2020 prices; error against the recorded loss)

| Model | 2002 | 2005 | 2013 | Mean 1950-2023 |
|---|---|---|---|---|
| before: power law, protection 30 years | 2,472 (-39 %) | 139 (-82 %) | 1,259 (+28 %) | 175 |
| after: flood maps, protection 30 years (the game's value) | 20,392 (+407 %) | 1,077 (+39 %) | 21,983 (+2,132 %) | 1,099 |
| flood maps, protection 80 years (FLOPROS model layer, area mean of the states) | 1,556 (-61 %) | 502 (-35 %) | 12,516 (+1,171 %) | 393 |
| flood maps, protection 100 years (FLOPROS design layer and urban policy) | 1,466 (-64 %) | 499 (-36 %) | 1 (-100 %) | 177 |

The flood-map rows value the units off the maps (no rows in the table, streams below about 150 km2) with the power
law, as the game does. Before that fallback the maps alone gave 19,058, 1,028 and 21,903 MEUR and a mean of 1,027.
The power-law mean of 175 MEUR differs from the 248 MEUR of the 2026-11-24 entry because that entry counted every
season of a campaign and this replay counts one flood per unit and year. People flooded in 2002: maps 355,000, power law
236,000; 2013: 350,000 and 228,000 (protection 30 years).

Largest units of the maps (protection 30 years): 2002 and 2013 the Danube units 432, 417 and 343 (2 to 3.6 bn EUR each,
mapped HQ100 depths of 2.3 to 3.3 m over 37 to 116 km2), 2006 the March unit 392 (3.9 bn; the March flood of 2006 broke
the dike at Duernkrut). Years with mapped damage above 1 bn: 1954, 1965, 1966, 1972, 1975, 1981, 1999, 2002, 2005, 2006,
2007, 2009, 2010, 2013; most of them are known Austrian flood years.

### Assessment

Negative result for the game's parameters: with 30 years of protection everywhere, every overtopped unit floods its
whole undefended footprint, and the mean is four times, the large events five to twenty times the recorded losses. The
timing is right (the large mapped years are the known flood years) and the exposure agrees with the Rechnungshof, so
the error lies in the protection: the Danube (100 to 1,000 years and more, FLOPROS), Vienna and the larger towns are far
better protected than 30 years. A single higher value does not fix the events either: 2013 drops to zero at 100 years
while 2002 stays at a third. The power law (whose value per person was fitted to the mean in the 2026-11-24 entry) stays
closer to the events. Open: a protection level per unit (FLOPROS per state, or HORA/BWV protection data where the
licence allows), the unmapped small streams.
