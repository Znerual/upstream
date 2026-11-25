# 2026-11-25: Virtual water and food trade: harvest hindcast and the water balance of the food

Roadmap item 19 on branch `sim/virtual-water`; model in `docs/modules/food-trade.md`.

### Setup

- **Record**: FAOSTAT production (QCL) and trade (TCL) of Austria 1961-2024 (FAO 2026, CC BY 4.0), aggregated to ten
  product groups with the global average water footprints per tonne of Mekonnen and Hoekstra (2011, Tables 2 and 3,
  CC BY 3.0) by `pipeline/food_trade.py` (`regions/austria/food_history.csv`).
- **Simulation**: the country package of the calibrated 1,216 units with land cover, lakes and reservoirs, quality chain,
  sediment and the field model of the irrigation layer (`data/export/austria-full`; INVEKOS 2024 parcels of the fiboa copy,
  CC BY 4.0, rasterised on the calibrated grid; 17,843 ha irrigated, the rainfed fields of the food crops kept), played
  passively from 1950 to 2020 (349 s; test `real_country_food_hindcast`, ignored). The normal yield of each crop is the
  1991-2020 mean of the field model itself (`regions/austria/food.toml`); nothing is fitted to the record, so no split
  sample is needed.

### 1. Simulated yield against the record

Per crop, the field model's relative yield of the year (offline run of `upstream-cli irrigation units` 1991-2020, all
fields) against the FAOSTAT yield over its centred five-year mean (correlation of the yearly anomalies):

| Crop | r 1991-2020 | sd simulated / record | 2003 sim / record | 2018 sim / record |
|---|---|---|---|---|
| Winter wheat | 0.52 | 0.072 / 0.098 | 0.86 / 0.86 | 0.92 / 0.85 |
| Grain maize | 0.70 | 0.099 / 0.081 | 0.80 / 0.90 | 0.93 / 0.96 |
| Spring cereals (barley) | 0.34 | 0.113 / 0.085 | 0.80 / 0.91 | 0.92 / 0.85 |
| Sugar beet | 0.62 | 0.128 / 0.076 | 0.75 / 0.89 | 0.89 / 0.93 |
| Potatoes | 0.65 | 0.152 / 0.096 | 0.71 / 0.87 | 0.90 / 0.91 |
| Soybean | 0.49 | 0.096 / 0.098 | 0.83 / 1.02 | 0.93 / 0.92 |
| Sunflower | 0.36 | 0.098 / 0.100 | 0.81 / 1.03 | 0.92 / 1.02 |
| Grapevine | -0.25 | 0.038 / 0.133 | 0.92 / 1.00 | 1.00 / 1.16 |

In the game, per product group (the harvest years of the passive run against FAOSTAT production over its trend):

| Group | r 1961-2020 | r 1991-2020 | 1992 | 2003 | 2012 | 2015 | 2018 |
|---|---|---|---|---|---|---|---|
| Cereals | 0.26 | 0.48 | 0.97 / 1.00 | 0.85 / 0.87 | 0.98 / 0.84 | 0.93 / 1.01 | 0.92 / 0.87 |
| Maize | 0.35 | 0.61 | 0.81 / 0.77 | 0.80 / 0.91 | 1.04 / 1.10 | 0.83 / 0.83 | 0.93 / 0.96 |
| Oil and protein crops | 0.06 | 0.08 | 0.85 / 1.02 | 0.82 / 0.87 | 1.03 / 0.89 | 0.84 / 0.88 | 0.93 / 0.99 |
| Sugar | 0.37 | 0.46 | 0.78 / 0.99 | 0.76 / 0.87 | 1.01 / 0.89 | 0.78 / 0.83 | 0.89 / 0.84 |
| Potatoes and roots | 0.25 | 0.59 | 0.75 / 0.97 | 0.72 / 0.83 | 1.05 / 0.95 | 0.74 / 0.81 | 0.90 / 0.93 |
| Vegetables | 0.34 | 0.43 | 0.68 / 0.95 | 0.73 / 0.95 | 0.98 / 0.96 | 0.77 / 0.92 | 0.90 / 0.91 |
| Fruit | -0.08 | 0.01 | 0.82 / 0.92 | 0.79 / 1.03 | 1.06 / 0.95 | 0.90 / 1.13 | 1.03 / 1.42 |

(simulated / record anomaly.) The drought years 2003, 2015 and 2018 show in the field crops; maize and potatoes follow
the record best (r 0.6 since 1991). Before 1991 the agreement is weaker (management and varieties change the record more
than the weather; the gridded forcing before 1961 is reanalysis). Fruit and grapes do not follow: their losses come from
frost and hail, which the daily water balance does not see. Roots and vegetables vary about 1.5 to 2 times more in the model
than in the record (irrigation of vegetables and potatoes is underrepresented in the 2024 parcels; no amplitude is fitted).

### 2. The water balance of the food

Mean of the harvest years, km3 per year:

| | 1996-2005 | 2011-2020 |
|---|---|---|
| Footprint of the domestic production (simulated: green from the field evapotranspiration, blue the irrigation, grey global) | 6.37 (blue 0.034) | 6.24 (blue 0.019) |
| The same at the global average footprints (record) | 9.71 | 10.18 |
| Virtual water import (simulated trade / record trade, global averages) | 7.86 / 7.62 | 13.50 / 13.05 |
| Virtual water export (domestic footprint / record at global averages) | 3.76 / 4.90 | 5.57 / 7.70 |
| Footprint of consumption (crops including feed, no animal products) | 10.46 = 4,153 l per person and day | 14.17 = 5,628 l per person and day |
| Water from abroad in the food supply | 55 % | 68 % |
| Temperate crops: production over consumption | 0.92 | 0.81 |

Published for comparison (Vanham 2013, Water Science and Technology 67, 824-830, with the national footprints of
Mekonnen and Hoekstra 2011 for 1996-2005): the water footprint of the Austrian agricultural production 2,066 l per person
and day (about 6.0 km3), of the consumption of agricultural products 3,655 l, of which 1,570 l for the edible crop
products and 1,729 l for the animal products; Austria a net importer of virtual water. The simulated domestic footprint
(6.4 km3 for the crops alone, without grassland and animal water) agrees with the national production footprint within
6 %; with the global average per tonne it would be 60 % higher (Austrian yields are above the world average). The
consumption footprint of the model (4,153 l, crops with the feed for the animals) is 14 % above Vanham's total for all
agricultural products (3,655 l): the imports carry global average footprints, and processed goods that are imported and
exported again count at their import footprint. The net import of virtual water (4.1 km3 in 1996-2005, 7.9 km3 in 2011-2020) has the published sign
and grows with the trade of the record.

### 3. Prices

Import unit values above their five-year trend by more than 8 % (spikes): 1973, 1974, 1980, 1995, 2004, 2008 (of 64
record years: frequency 0.09, mean excess 0.12); after the record the game draws spikes at that rate. The 2011 and 2022
world price spikes do not show in the Austrian import unit values (the euro and the import mix).

### Open points

- Animal products (meat, milk, eggs) have no open footprint per tonne; their water enters only through the feed crops.
- The yield of grassland and fodder, frost and hail losses of fruit and grapes.
- Footprints of the imports by the exporting country instead of the global average.
