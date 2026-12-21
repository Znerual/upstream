# 2026-12-21: Sub-Bundesland mineral fertiliser and farm-level manure transfer: open data and downscaled proxies

Question: the blocker of entries 2026-12-21-02/03 asks for mineral fertiliser below Bundesland level and farm-level
manure transfers. Are these data openly available, and what do downscaled proxies do?

## Open data search

- **Sub-Bundesland mineral fertiliser:** not found openly. Eurostat `aei_fm_usefert` (CC BY 4.0) gives inorganic N and
  P consumption only by NUTS 2 (Austria 2001-2014; no NUTS 3 values: `geo=AT111` is empty). Statistik Austria's
  Agrarstrukturerhebung 2020 tables (`LFNaehrstoffe2020.ods`, PDF `SB_1-17_AS2020.pdf`) give fertilised area by farm
  size class and farm-type totals of manure transfers, not district or farm-level mineral amounts. The INVEKOS 2024
  parcel layer (`fiboa/at_crop_2024.gpkg`, 2.96 M parcels) has crop use only (`snar_bezeichnung`), no fertiliser or
  organic flag. `statcube.at/statcube/opendatabase?id=def1209fb` is behind a login; data.gv.at has no dataset for
  `Düngemittelverbrauch`, `Düngung` or `Düngebedarf` below Bundesland level (searches of 2026-12-21).
- **Farm-level manure transfer:** not found openly. The Agrarstrukturerhebung 2020 reports 1.51 Mm3 given away and
  1.76 Mm3 taken over by 5,534 / 6,552 farms, and net balances only by farm type (Marktfrucht +1.02 Mm3, Veredelung
  -0.52 Mm3, Futterbau -0.49 Mm3); no regional or farm-level table. BML and Statistik Austria pages checked on
  2026-12-21 have no district table. Access would need restricted microdata (Agrarstrukturerhebung/INVEKOS
  livestock/fertiliser records) or a data request.

## Downscaled proxies

**Sub-Bundesland mineral factor.** NUTS 2 mineral N (2010-2014 mean, 108.6 kt N for Austria) was allocated to the
units of each Bundesland by WorldCover cropland area times an INVEKOS crop-demand weight (cereal 1.0, roots 1.2,
industrial 0.9, vegetables 1.5, legumes 0.2, permanent crops 0.5, grass 0.3, fallow/other 0). Per ha cropland this
gives Steiermark 202 kg N/ha against Niederösterreich 62 kg N/ha and a national mean of 77; the relative factor is
2.6-2.9 in the Molasse hills and 0.6-0.8 in the arable east, i.e. the same wrong direction as the NUTS 2 per-UAA
factor already tested (entry 2026-12-21-03: groundwater 0.47/0.49 vs 0.49/0.50, rivers 0.35/0.29). The subnational
version amplifies the Steiermark factor from 1.92 to 2.68 and was not run; it would raise the already high hills and
lower the already low east.

**Farm-level manure transfer.** A 6.0 kt N transfer (1.51 Mm3 of manure at about 4 kg N/m3) was moved from the 242
units whose manure N exceeds their crop and grass N removal (Eurostat `O_CRP` 117 kt N and `O_FOD` 122 kt N,
2015-2019) to cropland-deficit units weighted by deficit; total deficit is 47.7 kt N. Because total manure N
(170 kt) is below total crop+fodder removal (239 kt), only a small part of the manure can be moved. Model result:
groundwater 0.47 / 0.50 vs 0.49 / 0.50, x2 0.76 / 0.72; rivers 0.34 / 0.29, all 0.32, x2 0.94. Not adopted.

## Outcome

The two requested datasets are not openly available; the downscaled proxies are too coarse/small to fix the arable
east or the Molasse hills. The next step for real data is a data request/restricted microdata for Agrarstrukturerhebung
or INVEKOS (livestock, fertiliser, manure transfer) or GZÜV groundwater chemistry. Script and outputs:
`data/logs/nitrate2/subnational_mineral_transfer.py`, `nitrogen-units-subnational-mineral-transfer.csv`, `tr6*`.
