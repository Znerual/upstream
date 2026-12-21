# 2026-12-21: Nitrate sources and spatial structure: real livestock, fertiliser data, soil, polygons and redox

Question: after the mixing volume stayed off (entry 2026-12-21-01), which other causes can lower the nitrate errors of
the GZUEV groundwater bodies and the Ybbs tap test? This entry records the data found and the four experiments of the
round; all four are negative or mixed, so main behaviour stays unchanged.

## Data found (no new dataset under a non-open licence)

- **Real livestock, municipality level (cattle):** Statistik Austria, "Rinderbestand am 1. Dezember 2025 nach Gemeinde"
  (ODS, `statistik.at/fileadmin/pages/166/Rinderbestand01122025Gemeinde.ods`; also Bezirk and Bundesland, and
  `Rinderbestand01062026Bundeslaender.ods`): 1,814,683 cattle in 1,888 municipalities with 5-digit GKZ. Statistik Austria
  permits reuse with the source "STATISTIK AUSTRIA" and a note of edits (Impressum of the tables). Reuse with source.
  The other species are in `Huehnerbestand2025.ods` and `BioViehbestand2025.ods` (Bundesland), and in Eurostat
  `apro_mt_ls_r` (NUTS 2, annual 1977-2025, cattle, pigs, sheep, goats; AT11 to AT34).
- **Fertiliser:** Eurostat `aei_pr_gnb` (CC BY 4.0) has the national mineral and organic N inputs: Austria 2015-2019
  mean `I_FRT_MIN` 114.2 kt N, `I_MNR` 170.2 kt N, gross balance 40.4 kg N/ha UAA. Statistik Austria, Agrarstrukturerhebung
  2020, Düngung (ODS and PDF `SB_1-17_AS2020.pdf`, section 2.7): 1,261,539 ha fertilised with farmyard manure and
  1,033,817 ha with mineral fertiliser; manure volumes and the manure transfer between farms (1.51 Mm3 given away,
  1.76 Mm3 taken over; by farm type, not by region). **No open municipality or district table of mineral fertiliser
  amounts was found.** The INVEKOS 2024 crop parcels (already raw; 222 crop-use classes) give the crop mix per unit.
- **Soil:** SoilGrids 2.0 (ISRIC, CC BY 4.0) is already in `data/processed/austria/sediment/soilgrids` (clay, sand,
  silt, SOC, coarse fragments, 0-5 and 5-15 cm). On farmland the unit means are clay 16 to 33 % (mean 23.8) and SOC
  3.5 to 12.8 % (mean 7.2, 0-5 cm).
- **Redox:** GZÜV Messnetz Grundwasser (data.gv.at, CC BY 4.0) is a station point layer (`GWMST`, 2,932 stations, no
  chemistry); no open GZÜV groundwater chemistry or redox table (O2, Fe, Mn) was found. The station GPKG is validation
  metadata only.

## Experiments (10 km country package, `river_quality PACKAGE 2013 2015 2019`, means 2015-2019; GZUEV bodies with cover
>= 0.25, 38 / 36 bodies in halves 0 / 1; rivers as in entry 2026-12-17-02)

Scores are mean absolute log(model/observed), share within a factor 2, and median model/observed. Main (`efec74b`):
groundwater 0.49 / 0.50, within x2 0.76 / 0.72; rivers 0.34 / 0.29, all 0.32, within x2 0.95.

| Change | Groundwater half 0 / half 1 (|log|, x2) | Rivers half 0 / half 1 (|log|) | Verdict |
|---|---|---|---|
| Real cattle by municipality (Statistik Austria 2025, farmland allocation; Eurostat per-head N) | 0.50 / 0.51, 0.74 / 0.72 | 0.34 / 0.30 | slightly worse; not adopted |
| Crop/grass surplus split 55 / 14 (was 45 / 25) | 0.44 / 0.50, 0.79 / 0.81 | 0.34 / 0.29 | groundwater better, rivers x2 0.91; mixed |
| Crop/grass surplus split 60 / 9 | 0.43 / 0.50, 0.79 / 0.81 | 0.36 / 0.32 | groundwater better, rivers worse; not adopted |
| Crop/grass surplus split 50 / 20 | 0.46 / 0.50, 0.76 / 0.75 | 0.34 / 0.29 | marginal; not adopted |
| `crop_livestock_share = 0` (even cropland surplus) | 0.45 / 0.50, 0.76 / 0.75 | 0.34 / 0.30 | marginal; not adopted |
| 5 km map, same 74 bodies | 0.481 / 0.495 | (rivers not re-scored) | small gain; 5 km all 97 bodies 0.46 / 0.43 |
| Body-polygon land-use weighting (offline, body farmland share / unit farmland share) | 0.485 overall; half 0 0.496 (worse), half 1 0.475 (better) | - | mixed; not adopted |
| Area-weighted lithology redox share per unit (composition of the 43 geology classes instead of dominant class) | 0.48 / 0.52, 0.76 / 0.72 | not scored | worse; not adopted |

**1. Real livestock.** The real municipality cattle map was built with the LAU 2021 polygons (GISCO, CC BY 4.0) and
the WorldCover farmland mask: cattle heads per ha of farmland of every municipality, per-head N from the national
Eurostat manure N over the 2025 cattle count; other species stayed at GLW4. It moves manure from the high GLW4
mountain pasture units to the lowlands, lowers the mean AT manure 48.8 to 47.4 kg N/ha, and changes the GZUEV score
slightly for the worse (0.49/0.50 to 0.50/0.51). The tap test was not rerun (the change is not adopted). A 2025 cattle
pattern does not fix the missing spatial mineral fertiliser or the hills.

**2. Crop and grass surplus split.** Shifting the national surplus from grassland to cropland raises the arable east
(e.g. Marchfeld 0.58 to 0.70, Weinviertel MAR 0.52 to 0.63, Welser Heide 0.43 to 0.50) and lowers several grassland
bodies, but the Molasse hills stay high (Hügelland zwischen Mur und Raab 2.57 to 2.74) and the rivers get worse in
half 1 at the stronger shifts. The split 60/9 improves groundwater half 0 0.49 to 0.43 and x2 0.76 to 0.79, but rivers
half 1 fall from 0.29 to 0.32 (x2 0.97 to 0.88). Not adopted; a stronger split would need the spatial fertiliser data
that are not open.

**3. Soil texture and SOC (idea 2).** The MITERRA-Europe leaching factors (Velthof et al. 2009; the same documentation
as the water factor already used) have clay classes <18, 18-34, 34-60, >=60 % and SOC classes <1, 1-2, 2-6, >6 %. On
Austrian farmland almost every unit falls in the 18-34 % clay class and the 2-6 % SOC class (clay 16-33 %, SOC 3.5-12.8 %),
so the class factors are nearly uniform. The leaching class goes the wrong way for the two large error groups: the
southern hills have less clay (24-25 %) than the arable east (27-29 %), so a clay factor would raise the hills and lower
the east further. Within the Molasse bodies the clay correlation with log(model/observed) is -0.42. Not implemented; a
continuous soil-water/denitrification model would need daily soil water in the quality chain and a primary source.

**4. Multi-compartment cell or better polygons (idea 4).** The 5 km map improves the same 74 bodies only slightly
(0.495 to 0.481, x2 0.743 to 0.757) and leaves the single gravel bodies low (Welser Heide 0.43 to 0.31, Südl. Wiener
Becken-Ostrand 0.18, Wulkatal 0.21 to 0.20). Splitting a body's nitrate by its own farmland share relative to the unit's
(an offline proxy for resolving the body polygon) improves the low arable bodies (Wulkatal 0.21 to 0.32, Südl. Wiener
Becken 0.69 to 1.03) but worsens the hills and some alpine bodies (Rheintal 2.61 to 4.17, Leithagebirge 0.55 to 0.10);
overall 0.495 to 0.485, with half 0 worse and half 1 better. So better polygons help where the body's land use differs
strongly from the unit, but not the two main error groups; the body-scale hydrology and the source terms matter more.
A multi-compartment cell that keeps one mixed aquifer store per unit cannot separate the bodies unless the water paths
are split too; better polygons (or sub-unit groundwater bodies with their own recharge and land use) are the more
promising direction, but only after the source terms.

**5. Spatially explicit redox (idea 5).** The package's `unit_geology.csv` carries only the dominant class of a unit;
using the area-weighted lithology composition of the 43 geology classes (grid `lithology.bin`, labels of units-50) gives
a reduced share different from the dominant-class share in 228 of 1,216 units (mean difference 0.006). With the existing
reduced shares (Molasse 0.05, Flysch 0.18) the GZUEV score changes from 0.49 / 0.50 to 0.48 / 0.52 (worse in half 1).
Without open chemistry (O2, Fe, Mn) or a redox map a spatial redox proxy cannot be fitted; the soil clay and SOC
correlations do not support one. Not adopted.

## What remains

The two error groups are the arable east and gravel bodies (model 0.2 to 0.6 of the measurement; need a spatial mineral
fertiliser and manure-transfer term) and the southern Molasse hills (model 2.5 to 3.4 times the measurement; high
manure and slope, clay lower than the east; candidate causes are manure transfer off the livestock-heavy hills, a
stronger interflow on sloping land, or higher recharge than the model's 176-193 mm). A real fix needs either open
sub-national mineral fertiliser application data, farm-level manure transfer data, or the GZÜV groundwater chemistry
(redox); none was found openly on 2026-12-21. The tap test was not rerun for the variants.

Reproduce (scripts and outputs in `data/logs/nitrate2/` of worktree `upstream-nitrate`, branch `sim/nitrate-2`):
`real_livestock.py` (real cattle map, `nitrogen-units-real-cattle.csv`), `run_variant.sh` (crop/grass variants),
`soil_units.py`, `mineral_factor.py`, `body_polygon_test2.py`, `realcattle10.csv`, `v1..v4.csv`, `base5.csv`,
`redox10.csv`; the redox experiment used a temporary per-unit `reduced_share` column in `nitrogen-units.csv` (not kept).
