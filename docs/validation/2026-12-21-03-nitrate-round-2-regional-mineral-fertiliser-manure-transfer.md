# 2026-12-21: Nitrate round 2: regional mineral fertiliser, manure transfer and groundwater body polygons

Question: can the data blocker of entry 2026-12-21-02 be closed with real regional fertiliser or manure-transfer data,
and do groundwater body polygons (or a multi-compartment cell) resolve the remaining errors? All variants are mixed or
negative; main behaviour stays unchanged.

## Data found

- **Regional mineral fertiliser (new):** Eurostat `aei_fm_usefert` (Consumption of inorganic fertilizers, CC BY 4.0)
  has N and P in tonnes by NUTS 2 region. For Austria the values cover 2001-2014 (the API has years to 2024, but no
  Austrian values after 2014). Mean 2010-2014 N consumption: Niederösterreich 42,280 t, Oberösterreich 28,686 t,
  Steiermark 25,700 t, Burgenland 7,549 t, Kärnten 3,300 t, Salzburg 755 t, Vorarlberg 196 t, Tirol 135 t; Wien has no
  value (6,275 ha UAA). Sum 108,601 t N. Per ha UAA (Statistik Austria 2023, ODS) the factor relative to the national
  mean is Niederösterreich 1.25, Oberösterreich 1.49, Steiermark 1.92, Burgenland 1.10, Kärnten 0.42, Salzburg 0.12,
  Vorarlberg 0.07, Tirol 0.02 (normalised over the model's farmland). Raw copy:
  `data/raw/eurostat/aei_fm_usefert-nuts2-AT.json`; script `data/logs/nitrate2/regional_mineral.py`.
- **Manure transfer:** Statistik Austria Agrarstrukturerhebung 2020, section 2.7.2 (PDF `SB_1-17_AS2020.pdf`):
  5,534 farms gave 1.51 Mm3 of manure to other farms and 6,552 farms took 1.76 Mm3; by farm type Marktfrucht farms
  received +1.02 Mm3 net, Veredelung and Futterbau gave -0.52 and -0.49 Mm3. No regional table is open; the transfer
  was tested as 20 % and 40 % of the manure above the national mean moved from high-manure to cropland-weighted
  low-manure units (`nitrogen-units-transfer-20/40.csv`).
- **Groundwater body polygons and attributes:** 133 bodies (`OberflGWK_NGP21`), median area 193 km2, 8 units per body
  (mean 14.5); 25 % of the unit-body pairs have a body share of the unit below 0.03. Attributes `GWK_ART` (einzel-GWK
  median ratio 0.72, GWK-Gruppe 1.08) and `GWK_LEITER` (PGWL 0.72, vPGWL 0.84, vKGWL 1.04, vKLGWL 1.24) exist but no
  redox/chemistry. The Wasser-Isotopenkarte (CC BY 4.0, 2,188 sites, tritium and stable isotopes) was found; it has no
  chemistry either and was not used.

## Results (10 km country package, `river_quality PACKAGE 2013 2015 2019`; GZUEV bodies cover >= 0.25, 38 / 36 bodies;
main `efec74b`: groundwater 0.49 / 0.50, x2 0.76 / 0.72; rivers 0.34 / 0.29, all 0.32, x2 0.95, median ratio 1.12)

The regional mineral factor was tested by adding an optional `mineral_factor` column to `nitrogen-units.csv`; the
factor multiplies only the mineral (even) share of the cropland surplus (and the even share of grass, which is 0 with
`grass_livestock_share = 1`), so the livestock part keeps following the real manure. The code change was not kept.

| Variant | Groundwater half 0 / half 1 (|log|, x2) | Rivers half 0 / half 1 (all |log|, x2) | Verdict |
|---|---|---|---|
| Regional mineral factor (NUTS 2, 2010-2014) | 0.47 / 0.49, 0.76 / 0.72 | 0.35 / 0.29 (0.32, 0.95) | mixed; not adopted |
| Manure transfer 20 % of excess | 0.47 / 0.50, 0.76 / 0.72 | not scored | mixed |
| Manure transfer 40 % of excess | 0.45 / 0.51, 0.76 / 0.75 | 0.33 / 0.31 (0.32, 0.94) | mixed |
| Mineral + transfer 20 % | 0.45 / 0.49, 0.76 / 0.75 | 0.35 / 0.29 (0.33, 0.94) | modest groundwater gain, rivers slightly worse |
| Mineral + transfer 40 % | 0.44 / 0.50, 0.76 / 0.75 | 0.35 / 0.30 (0.33, 0.94) | modest groundwater gain, rivers slightly worse |
| Manure N x 0.70 | 0.49 / 0.51, 0.79 / 0.78 | 0.31 / 0.29 (0.30, 0.93, ratio 1.01) | mixed |
| Manure N x 0.85 | 0.49 / 0.51, 0.76 / 0.75 | 0.32 / 0.28 (0.31, 0.95) | mixed |
| Manure x 0.85 + mineral + transfer 20 % | 0.45 / 0.50, 0.76 / 0.75 | 0.34 / 0.29 (0.32, 0.94) | mixed; not adopted |

The mineral factor improves Niederösterreich (bias -0.139 to -0.067) and Oberösterreich (-0.456 to -0.368), but the
NUTS 2 pattern has the wrong sign in Steiermark (bias +0.203 to +0.283, factor 1.92) and Kärnten (-0.238 to -0.321,
factor 0.42); Tirol has only 4 bodies and is already too low (bias -0.50). NUTS 2 is too coarse for the arable east
versus the Molasse hills. Manure transfer lowers the Molasse hills only slightly (Hügelland zwischen Mur und Raab
2.57 to 2.34 at 40 %, Hügelland Raab West 3.40 to 3.17) while raising the arable east (Marchfeld 0.58 to 0.74,
Weinviertel MAR 0.52 to 0.63); the real 1.5 Mm3 transfer is only about 5 % of the manure volume, so the tested 20-40 %
of the excess is already generous. The hills stay at 2.3 to 3.2 times the measurement; the remaining error is not a
regional fertiliser factor.

## Polygons (idea 4)

- Errors fall with body cover in the 10 km map: |log| 0.567 (cover 0.25-0.50, n = 24), 0.514 (0.50-0.75, n = 36),
  0.322 (>= 0.75, n = 14, x2 = 1.00); the 5 km map has no such trend (0.401, 0.434, 0.482). Body cover is not a
  strong explanation overall (correlation -0.09 at 10 km, -0.08 at 5 km).
- Offline body-resolved models: scaling unit concentration by the body farmland share relative to the unit gave 0.485
  overall (half 0 0.496 worse, half 1 0.475 better; base 0.492); a direct body box `L_b / D_b` using the unit's
  effective output+decay per area gave 0.542; splitting unit leaching into crop and grass compartments gave 0.556.
  All are worse than the unit model; body polygons are not closed aquifers (median 8 units per body) and lateral
  groundwater flow, not polygon land use, sets the body concentration.
- A multi-compartment cell with the same recharge, volume and denitrification per area is algebraically the same as
  one mixed box (`mean(L_i/A_i)/(q + k v) = L/A/(q + k v)`); it only matters if `k`, volume or water paths differ by
  compartment. Without those differences it cannot fix the body errors.

## Outcome

The data blocker is narrowed, not closed: NUTS 2 mineral fertiliser and the aggregate manure transfer are real but too
coarse; there is still no open sub-Bundesland mineral fertiliser or manure-transfer table and no open GZÜV groundwater
chemistry/redox. The Molasse hills need a process (spatial denitrification/redox, interflow on slopes, or recharge),
and the arable east/gravel bodies need a sub-regional source term; the polygons are not the lever. Scripts and outputs
in `data/logs/nitrate2/` (`regional_mineral.py`, `body_polygon_test2/3/4.py`, `vmin*`, `tr20/40`, `m70/85`).
