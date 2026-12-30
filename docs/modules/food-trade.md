# Food, trade and virtual water (roadmap item 19)

Mechanic 7 of the design (section 3.4): the water embedded in the food the country grows, imports and exports.
Code: `sim/upstream-game/src/food.rs` (the food system of a harvest year, prices, levers, society effects),
`sim/upstream-sim/src/water_use/irrigation.rs` (`irrigated_and_crops`, `set_levers`: the rainfed food fields and the
lever areas), `sim/upstream-godot/src/landscape.rs` (`take_harvests`, `set_field_levers`),
`sim/upstream-godot/src/actions.rs` (`harvest_year`, the levers on the fields), `food_api.rs`
(`UpstreamActions.food_status`), `frontend/scripts/food.gd` (Food window, season briefs). Data:
`regions/common/food.toml` (groups, parameters), `regions/austria/food.toml` (normal yields),
`regions/austria/food_history.csv` (`pipeline/food_trade.py`), `pipeline/water_footprint_table.py`. Validation:
`docs/validation/` (virtual water and food trade).

## 1. Data and licences

| Data | Use | Licence |
|---|---|---|
| FAOSTAT crops and livestock production (QCL) and trade (TCL), Europe bulk files, Austria (area 11), 1961-2024 | production, area, imports and exports in tonnes and 1000 USD per product group and year | CC BY 4.0 (FAO statistical database terms of use, read 2026-11-25; no use to promote a business); citation in `data/raw/faostat/SOURCE.txt` |
| Mekonnen and Hoekstra (2011), HESS 15, 1577-1600, Tables 2 and 3 (global average green, blue and grey water footprint per tonne of 126 crops and their products, 1996-2005) | footprint per tonne of every traded and produced item | CC BY 3.0 (the article); the national and gridded WaterStat data carry no open licence and are not used |
| Vanham (2013), Water Science and Technology 67, 824-830 | figures for the comparison only (Austrian footprints per person and day) | quoted numbers |

`pipeline/food_trade.py` maps every FAOSTAT item to a product group by the FAOSTAT commodity code ranges and to a
footprint: its Table 3 row, a named derived product (flour, sugar, oils and cakes, beer, wine), the rapeseed oil value of
the article's text, or the Table 2 average of its crop category; meat, milk and eggs have no footprint (the open footprints
of animal products are not licensed for reuse) and count in tonnes only. Production counts the primary products only.

## 2. The model

See the module documentation of `food.rs`. In short, per harvest year (after the autumn):

- **Yields from the simulated fields.** The field model of the irrigation layer (FAO-56 soil water balance, FAO-33 Ky
  yield response; `docs/modules/water-use.md`) now keeps the rainfed fields of the food crops (all but grassland); they
  ask for no water. The area-weighted relative yield of a group's crops over their 1991-2020 normal is its yield anomaly;
  the production is the FAOSTAT trend (centred five-year mean) times the anomaly. Irrigated fields yield more in dry years,
  so the irrigation programme stabilises the harvest.
- **Cropland.** The player's land-use changes scale the production of the groups with crops by the cropland of the
  player's units now over the cropland of the package's land-cover history of the year (`Landscape::cropland_ratio`,
  `food::scale_cropland`); fields turned into forest or town are missed in the harvest.
- **Trade.** Exports take half of a production change (estimate), imports close the record's apparent consumption.
- **Water.** Domestic footprint per tonne from the simulation: green `10 (ET_c - I) / Y`, blue the simulated irrigation,
  grey the global average; imports at the global averages of the record's import mix. Dependence on water abroad
  `D = V_import / (WF_production + V_import)`.
- **Prices.** Record years take the import unit value against its five-year trend (spikes above 8 %:
  1973, 1974, 1980, 1995, 2004, 2008); later years draw spikes (scenario card, below), half carried into the next year; bad relations
  with the neighbours add up to 10 %. Consumer food prices follow with the import share of the supply by value (pass-through
  0.5), farm income with the domestic harvest and half the price change.
- **Domestic price and the harvest** (since 2026-12-19, `domestic_flexibility` of `food.toml`). The national yield
  anomaly `A` (the group anomalies weighted by trend production and export unit value) moves the farm-gate price of the
  domestic produce by `d = 0.2 (1 - A / E)`, clamped to -0.2..0.3, with `E` the mean anomaly of the last five harvests
  (`domestic_expectation_years`; none before the first harvest, then `d = 0`): the price answers the surprise of a harvest,
  and a lasting change of the yields is met by trade. Against the normal (`E = 1`) the small packages, whose anomaly runs
  10 to 13 % above 1 in every decade, had a food price 1 % lower in every year. The consumer index becomes
  `1 + 0.5 ((p - 1) m_v + d (1 - m_v))` (reserve lever as before), the farm income `sum P u (1 + 0.5 (p - 1) + d) / sum T u`:
  a poor harvest raises the food price for the households a little and is partly made good to the farmers by the price
  (natural hedge). The import price record is not touched, so the record years replay the world prices; the domestic term
  follows the simulated harvest in every year. Estimate: Austria sells in the EU single market, whose wheat price follows
  the EU-wide yield, mainly France and Germany, so a region with other weather gains little natural hedge (Feng, Patton,
  Binfield and Davis 2014, EuroChoices 13(3), 19-25, abstract read); in the drought of 2018 EU wheat production fell by
  9 % and the Matif price rose by 17 % (press summaries of the Commission's short-term outlook, not read), a price
  flexibility of about 1.9. No published share of an Austrian anomaly shared EU-wide was found; 0.2, about a tenth of that
  flexibility, keeps the link small. The spike draw after the record is not linked to the harvest: no source ties
  European harvests to world price spikes (the 2010 spike followed the Russian drought and its export ban). El Nino and the price of crude oil
  were tested as drivers of the chance on 1993 to 2024 and failed, world stocks could not be tested
  (`docs/research/food-spikes-heat-pumps.md`, 2026-12-28). A second round found no driver inside the game world that explains the record: the harvest of Austria has the wrong sign
  and only five episodes exist, so no further test was spent (`docs/research/water-demand-round-2.md`, section 2.2).
- **Spikes after the record: a scenario card, class C** (range, untested; `docs/design/feature-classes.md`, `food/card.rs`, `scenario_card` of `food.toml`, since 2026-12-28). The chance of a year is drawn once per
  campaign, evenly from 3.9 to 14.0 %: the 80 % interval of Clopper and Pearson for the five recorded episodes in 64 years (1973 and 1974 are one). Each spike has the size of a recorded episode, 8.5 to 16.0 %.
  The draws have a stream of their own by seed and year, so nothing the player does moves them; previews have no spike. The message and the food window carry the mark "Untested range", the cases, and
  the crises that the measure misses (2011 and 2022: the import price of Austria rose by 3.7 % and fell by 0.7 % against its five-year mean). No cause is named. Campaigns saved before keep their draws (six spike years in 64, mean size 11.6 %).
  `FoodYear::yield_anomaly` and `domestic_price_change` keep both values.

## 3. In the game

- **Levers** (Law window, section Food and trade; `policies.toml`): protein crops instead of maize (up to 30 % of the maize
  area to soybean and sunflower; the fields and their irrigation follow), an irrigation programme (up to three times the
  irrigated field area, at most the irrigable land of the region; the irrigation demand on the rivers and aquifers rises), domestic sourcing (up to 30 % less trade
  both ways), a strategic food reserve (buffers half of a consumer price spike). Their cost enters the budget
  (`food_programmes`).
- **Society**: households feel the consumer food price (driver `food_price`), farmers the farm income (`farm_income`);
  a price spike of imported food is a message with the dependence on water abroad; after the record it says that it is a scenario event.
- **Food window** (top bar, World): the harvest year by group (harvest, trend, imports, exports, water per tonne), the national
  water balance and prices, charts of the water in the food, production and trade against FAOSTAT, and the dependence.
  The season report has a brief only for a poor or a good harvest.

## 4. Tests

`food.rs`: the record parses and the price spikes of 1974, 2008 and 2011 are found; a normal year gives the trend, a drought
lowers the production and the farm income and raises imports, virtual water and dependence; each lever acts in its
direction; drawn prices are deterministic and spike with the record's frequency; a poor harvest raises the domestic price,
the consumer price and (against the link switched off) the farm income, a good one lowers it, and the record's import price
stays (`a_poor_harvest_raises_the_domestic_price`). `food/card.rs`: the interval, the episodes, sizes and chance of the draws, no spike in a preview. `irrigation.rs`: the lever areas.
Real-package test (ignored): `real_country_food_hindcast` (the validation).

## 5. Open points

- Animal products: their water (feed, grazing) is not counted; an open source of their footprints, or the feed balance of
  the field model, would add the largest part of the national footprint.
- Grassland and fodder are not part of the production.
- The yield anomaly has no amplitude correction (roots and tubers vary more in the model than in the record).
- Footprints of imports are global averages, not those of the exporting countries.
