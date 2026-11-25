# 2026-11-25: Groundwater denitrification by rock type against the GZUEV bodies

Branch `sim/subdaily-hydrology`. Tap water of the lowland units of the Ybbs at Greimpersdorf was about 1.5 times the
GZUEV groundwater means after the lateral-transport fix (entry 2026-11-25-04). Added: first-order denitrification of the
aquifer cells by the redox type of the unit's dominant rock, and the dry-cell rule (`docs/modules/quality.md`).

**Method.** `k = s ln 2 / t_half`, `t_half = 2.5` years, the middle of the 1.4 to 3.5 years of nitrate in reduced
groundwater in the WEKU model (Kunkel and Wendland, FZ Juelich, LBEG 2012, slide 13: first order after Boettcher et al.
1989; reduced: O2 < 2 mg/L, Fe(II) > 0.2 mg/L, Mn(II) > 0.05 mg/L; oxidised groundwater does not denitrify). `s` is the
reduced share of the rock type of the dominant geology class (`geology.json`, `unit_geology.csv`): Molasse (Tertiary
basin fills), Flysch (and Helvetic, Penninic), Quaternary gravels, carbonate (karst), other.

**Split.** The GZUEV bodies of the packages (2015-2019 mean and highest annual mean, BML Nitratbericht 2024, Zusatzband):
two tune (NOe Alpenvorland for the Molasse share, Flyschzone for the Flysch share), two are only checked (Ybbstal /
Ybbser Scheibe for the Quaternary units, Noerdliche Kalkalpen for the limestone units of both packages). Quaternary gravels
and limestone keep `s = 0` (oxic). Sweep of Molasse 0.005 to 0.04 and Flysch 0.02 to 1.0 with the calibration hook
`UPSTREAM_DENIT_SHARES` (16 plus 8 runs of both packages to 2019); objective the sum of squared relative errors of the
two tuning bodies; chosen Molasse 0.025, Flysch 0.45 (objective 0.0009).

| Rock type (units) | Groundwater, mg NO3/L | Tap water | GZUEV body | Mean (highest) | Use |
|---|---:|---:|---|---|---|
| Molasse (Greimpersdorf 0, 2, 3) | 27.4 (was 53.6) | 27.2 | NOe Alpenvorland [DUJ] | 27.0 (31.1) | tuning |
| Flysch (5 to 10) | 8.3 (was 31.0) | 7.6 | Flyschzone [DUJ] | 8.1 (9.9) | tuning |
| Quaternary (1, 4) | 16.6 (was 41.6) | 16.5 | Ybbstal / Ybbser Scheibe [DUJ] | 26.9 (35.5) | check: low by 38 % |
| Limestone, Greimpersdorf (26 units) | 2.8 | 2.7 | Noerdliche Kalkalpen [DUJ] | 4.5 (5.9) | check: low |
| Limestone, Opponitz (23 units) | 1.7 | 1.6 | Noerdliche Kalkalpen [DUJ] | 4.5 (5.9) | check: low |

Groundwater: area-weighted mean over the units of the type of the season-end concentrations 2015-2019 (karst store in
karst units, aquifer cell elsewhere, dry cells left out). Haag (unit 3) tap water 27.0 mg/L (was 53.3), the highest unit
28.9 (was 54.7). The outlet river falls from 6.2 to 4.4 mg NO3/L (Ybbs at Amstetten, 20 km below in the farmed foreland,
8.28). The held-out Quaternary units are low: the valley cells get much of their water laterally from the denitrified
Molasse and Flysch cells. The limestone units do not depend on the tuning (no denitrification there) and stay low.
Run: `cargo test --release -p upstream-godot measure_tap_water_nitrate -- --ignored --nocapture`.

**Leaching share (checked, not tuned).** The model leaches 0.30 of the N surplus. The Austrian inventory uses FracLEACH
0.15 of the N inputs since 2016 (Eder et al. 2015, Nutrient Cycling in Agroecosystems 101, 351-364: 22 Austrian
lysimeters, arable about 0.25, grassland about 0.02; values from search summaries, the paper was not read). At the
national inputs of 129 kg N/ha and the surplus of 40 kg N/ha (Eurostat aei_pr_gnb, Austria 2015-2019) that is about 0.45
of the surplus. 0.30 lies below it and within the 20 to 50 % of the table's source note, so the former excess did not come
from the leaching share.

**Country.** The country model has no quality chain, so no further groundwater bodies were checked.

**Dry cells.** A cell below 1e4 m3 of saturated volume keeps at most the concentration of the water entering it, and the rest waits
above it (test `a_dry_cell_holds_its_nitrate_above_it_until_it_fills`; mass conserved, released when the cell fills).
