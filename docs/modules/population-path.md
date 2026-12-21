# Population path after the record

Status (2026-12-20, migration scenario 2026-12-21): built. After the last demand table (2023) the people of every unit
follow the official population projection of their municipality's district and Bundesland, so the water demand, the sewer
loads, the households of the land take and the people in the flood zones keep changing until 2100. Before this change the
people of 2023 held to 2100, and a zoning law passed after the record had no growth to act on (`docs/modules/zoning.md`).
The scenario `migration` adds a Bundesland-specific path of natural decline (births below deaths) and net migration,
with the migration component scaled by the economy of the campaign.

Code: `sim/upstream-game/src/population_path.rs` (tables, index of a municipality, factors of the units),
`sim/upstream-godot/src/population_path.rs` (loads the weights of the package and hands the factors to the demand table),
`DemandTable::set_people_path` and `DemandRow::with_people_scaled` (`sim/upstream-godot/src/water.rs`), the weights in
`upstream-cli demand` (`unit-zones-<year>.csv`, `sim/upstream-cli/src/demand_cmd.rs`). Tables:
`regions/austria/population_projection.toml` (scenario and code rules) and `population_projection.csv` (written by
`pipeline/population_projection.py`). Tests: `population_path.rs` of both crates,
`sim/upstream-godot/src/actions/population_path_tests.rs`, `demand_cmd.rs` (`unit_zones_sum_the_people_of_every_unit_by_zone`).
Validation: `docs/validation/2026-12-20-03-population-path-after-the-record-statistik-austria-and-oerok.md`,
`docs/validation/2026-12-21-11-population-scenario-migration-growth-through-migration-natur.md` and
`docs/validation/2026-12-21-12-economic-model-improvements-population-and-public-capital-in.md`.

## 1. Sources

| Source | Content | Licence | Use |
|---|---|---|---|
| Statistik Austria, Bevoelkerungsprognose 2026 (25 November 2026), open data `OGD_bevstprog_PR_BEVJD_11` | annual mean population by Bundesland, sex and age group, observed from 1952, projected 2026-2080, eleven scenarios | CC BY 4.0 | the Bundeslaender, scenarios main (Hauptszenario), high (Wachstumsszenario), low (Alterungsszenario) and migration (Oberes Wanderungsszenario, F-S25V4) |
| Statistik Austria, Bevoelkerungsbewegung 2026 (25 November 2026), open data `OGD_bevbewegung_BEV_BEW_3` | annual births, deaths, international and internal migration by Bundesland, 1961-2080, eleven scenarios | CC BY 4.0 | the natural change (births minus deaths) and net migration of the upper migration scenario, by Bundesland and flow year 2015-2079 |
| OeROK-Regionalprognosen 2021 (Statistik Austria for the OeROK, 2022), `OeROK_Prognose_2021.ods` | population on 1 January 2021-2051 by political district (Vienna: the 23 municipal districts) and Bundesland, one scenario | statistik.at terms: reuse with the source "STATISTIK AUSTRIA" and a note of edits; OEROK written consent obtained 2026-12-21 (CREDITS.md row 51) | each district's change of share within its Bundesland |
| Statistik Austria, Haushaltsprognose 2026 (9 December 2026), open data `OGD_f1741_HH_Proj_202302` | private households by Bundesland, annual mean, 2011-2080 | CC BY 4.0 | mean household size of the land take after 2024 |

The main scenario gives Austria 9,130,736 people in 2023 (observed), 9,282,972 in 2030, 9,330,849 in 2050 and 9,037,219 in
2080; the growth scenario 11.38 million and the ageing scenario 7.45 million in 2080. The migration scenario (the upper
migration variant) gives 9,420,186 in 2030, 9,933,011 in 2050 and 10,255,704 in 2080, with a natural decline (births
minus deaths) of 12,155 people in 2023, 18,663 in 2030 and 32,652 in 2050 and published net migration of 66,629, 57,323
and 47,497 in those years (the model's baseline migration, derived from the population change minus the natural
change, is 59,342, 55,893 and 46,609). The OeROK projection is older (base 2021) than the national one (base 2025); the game takes only its
shares of the districts within a Bundesland from it, and the level of every Bundesland from the newer national
projection. No newer projection by district was found.

## 2. Method

A municipality with code `c` lies in the Bundesland `c / 10000` and the political district `c / 100` (the divisors are
region settings). Its index from the base time `b` (the middle of the last table year, 2023.5) to the time `t` is

`I(c, t) = S(t) / S(b) * [D(t) / R(t)] / [D(b) / R(b)]`

with `S` the Bundesland in the national projection (chosen scenario), `D` the district and `R` the Bundesland in the
regional projection. The shares `D / R` of the districts of a Bundesland sum to one in every year of the regional
projection, so the district indices weighted by their regional base shares add up to the Bundesland's index. Annual means
sit at the middle of their year, the regional values of 1 January at the start of it; every series is linear in time
between its points.

The factor of a unit is the mean index of its municipalities weighted by their people in the base year (the cells of the
population grid, `unit-zones-2023.csv`). That is the same as scaling every municipality's people by its own index: the
pattern of the people inside a municipality stays that of 2023 (the GHS-POP epoch 2020 scaled to the register). The
demand table of the year `y` after 2023 is the table of 2023 with every unit's people times its factor at `y + 0.5`:

- scaled: the people, the connected people, the household demand (public, peak and self-supplied), the services, the
  public industry and farm demand and the network loss, all of which `upstream-cli demand` derives from the people;
- held: the self-supplied industry, the livestock and the consumptive fraction.

Per-capita use, connection rates and network loss stay those of 2023: their series end in 2023, and the path changes the
number of people only.

**Scenario `migration` and the economy.** The population of each Bundesland is integrated from the base year (2023)
with the annual natural change `N(y) = births(y) - deaths(y)` and the annual net migration `M(y)` of the upper migration
variant:

`P(y + 1) = P(y) + N(y) + f(y) * M(y)`.

The table's `M(y)` is the year-on-year change of the published upper migration population minus `N(y)`, so at `f = 1`
every Bundesland follows the published upper migration projection exactly; nationwide the natural change is negative
from 2023 on (the birth deficit; some Bundeslaender still have a small natural surplus in early years), and the net
migration is positive in every Bundesland and year. The economic factor is

`f = clamp(1 + growth_sensitivity * (growth_annual - reference_growth) - debt_sensitivity * max(0, debt_years - debt_free_years), min_factor, max_factor)`

with `growth_annual` the annualised real GDP growth of the last simulated season (`TurnResult::economy`),
`reference_growth` the smooth growth of the GDP series (`economy::reference_growth`, 1.24 % a year after 2027), and
`debt_years` the debt of the last season in years of revenue (`economy::debt_in_years_of_revenue`). The factor of the
flow year `y` is recorded once, in the first season of the year `y + 1`, from the last simulated season (autumn of `y`);
later seasons of the year keep it. Before the last demand year and for years before the campaign start it is 1; future
years of a preview hold the last recorded factor. A growth shortfall or high debt lowers immigration, and the natural
decline then lowers the population; a boom raises immigration. The factor is national, the natural change and the
baseline migration remain those of each Bundesland.

**Rules beyond the projections.**

- Each series holds its last value: the Bundeslaender after 2080, the district shares after 2051 (the regional table runs
  to 1 January 2051). From 2080 to 2100 the people are those of 2080.
- Municipalities abroad (the units of the foreign headwaters, `zones.csv` column `country`) and cells outside every
  municipality hold their people of 2023 (factor 1). Their own projections (UN WPP, Destatis, CZSO) are not read.
- A district without a regional series follows its Bundesland (none in the Austrian table: every district of the
  municipality codes has one; Rust and Eisenstadt-Umgebung share the merged OeROK region).

**Allocation by district, not by the land-take rule.** The growth of the people goes where the official projection puts
it, scaled inside each district by the people of 2023. The alternative, allocating new people to the units by the fitted
rule of the new building land (`docs/modules/zoning.md`, section 6), would tie the people to an allocation that explains
about a third of where land was built (R2 0.35) and that was fitted on built-up area, not on residents. The district
projection is the simplest defensible choice: it is published, it keeps the spatial pattern of 2023 inside a district, and
it needs no fitted parameter. The new building land keeps its own allocation rule, so the land of a unit and its people do
not grow in lockstep; both follow the same national number of new households.

**Households.** The land take counts the new households: the people of the player's units over the mean household size.
After 2024 the size follows the Haushaltsprognose 2026 (population of the Bevoelkerungsprognose 2026 over private
households, annual means): 2.177 people in 2030, 2.122 in 2040, 2.087 in 2050, 2.080 in 2060, 2.066 in 2070 and 2.052 in
2080, held after (`regions/common/zoning.toml`; the edition before gave 2.04 for 2050).

**GDP.** The GDP series (`regions/austria/gdp.csv`, `docs/modules/society.md`) is total real GDP, and after 2027 a trend of
1.24 % a year, the compound growth of total GDP 2004-2024, years in which the population grew by about 0.6 % a year. The
series is the base level; from its projection start (2028) the population/labour link of `economy.rs` multiplies potential
output by `(population growth / 0.6 %) ^ 0.5`, so the people of this path move total GDP and GDP per head, and the public
water-capital link adds the investment effect (`docs/modules/society.md`). The migration response is stress-tested over
growth deviations and debt years in `population_path.rs` (`migration_response_stress_sweep_is_monotone_and_bounded`) and
`examples/economy_stress.rs`.

## 3. Settings

`regions/austria/population_projection.toml`, section `[path]`:

| Key | Value | Meaning |
|---|---|---|
| `scenario` | `main` | `main`, `high`, `low`, `migration`, or `none`: the people of 2023 hold, as before the path |
| `national_source`, `regional_source` | `statistik-austria-2026`, `oerok-2021` | rows of the table |
| `state_of_zone`, `district_of_zone` | 10000, 100 | municipality code over the divisor |

`[path.migration]` (economic response of the scenario `migration`, game design, estimated):

| Key | Value | Meaning |
|---|---|---|
| `growth_sensitivity` | 4.0 | factor change per unit of annual GDP growth minus reference growth (1 percentage point = 4 %) |
| `debt_sensitivity` | 0.1 | factor loss per year of debt above `debt_free_years` (10 % a year) |
| `debt_free_years` | 1.0 | debt in years of revenue without a loss of immigration |
| `min_factor`, `max_factor` | 0.0, 1.5 | bounds of the factor |

A region without the two files, a package without `demand/unit-zones-<year>.csv` (exported before this change) or the
scenario `none` keep the people of the last table.

## 4. What follows the path

Every reader of the demand rows (`Campaign::demand_now`) sees the people of the path:

- the water demand and the allocation of the units;
- the people and connected people of the quality chain, so the sewage loads and the waterborne disease;
- the season summary's people, so the society's population, the spending scaled by the people and the deaths per 100,000;
- the flood-zone people (the shares of the flood maps times the people) and the assets of the maps;
- the building ban (the growth of the record people of a season) and the new households of the land take.

The dynamic scenario rebuilds the demand table's people path in `Campaign::step_population_path` at the start of each
season, before the building ban and the demand rows are taken. Its migration factors are saved in
`Campaign::population` (`population_path::PopulationState`) and the path is rebuilt on load from the package's
`unit-zones-<year>.csv` (`Campaign::rebuild_population_path`); the zones themselves are static package data and not
saved.

Catchment packages (Ybbs) scale their national figures to the country's people of `society.toml`, which do not change;
there the path changes the units' demand and loads, not the national people.

## 5. Record years

The demand tables of 1951 to 2023 are unchanged (rebuilt and compared byte for byte), and the factors act only after the
last table year: `DemandTable::at` returns the same rows for every year up to 2023 with and without a path (test
`the_path_leaves_the_record_and_scales_the_people_after_it`), and the seasons of a campaign up to the last table year are
identical (test `the_record_years_replay_with_the_population_path`). In the reference campaigns and scenarios (seeds 1
to 3, 96 runs) the season lines through 2023 are identical with and without the path, and the runs without it equal
main's baseline in every score (validation entry 2026-12-20-03).

## 6. Measured effects

Main scenario, Austria package (validation entry 2026-12-20-03):

| Year | Statistik Austria | Austrian municipalities (model) | Game people (Austrian units) |
|---|---|---|---|
| 2023 | 9,130,736 | 9,126,074 | 9,345,888 |
| 2030 | 9,282,972 | 9,279,000 | 9,496,870 |
| 2050 | 9,330,849 | 9,327,900 | 9,544,917 |
| 2080 | 9,037,219 | 9,034,200 | 9,255,771 |

The game's people include 338,000 people of foreign municipalities in border units owned by Austria and lack 118,000
Austrians in units owned by the neighbours, as in the record. Household water requested rises by 1.6 % in 2030 and 2.1 %
in 2050 and falls by 1.0 % in 2080. The scores move by at most 0.2 points, except the last-ice scenario (about 1 point
lower, safe share 0.003 lower). A building ban on the HQ100 zone from 2025 keeps 26,700 people out of it by 2050 and
31,000 by 2100; the land take without a law is 15.1 ha a day in 2024, 9.5 in 2030, 7.2 in 2040 and 2.3 in 2050.

## 7. Limits

- The map of the settlements (`sites/settlements.csv`) holds the towns of 2023 after the record; only the units' people
  follow the path.
- One people factor per unit: the age structure, migration and the people per household are not modelled per unit.
- The OeROK shares end in 2051 and rest on the base 2021 (before the immigration of 2022); the newer national projection
  sets the level of each Bundesland.
- Foreign headwaters hold their people of 2023.
- The static scenario switch (`main`, `high`, `low`) changes the national level only; the regional shares are those of
  the main scenario. The scenario `migration` changes the level of every Bundesland through its own natural change and
  migration, but its economic factor is national (not per Bundesland), and the district shares remain those of OeROK.
- The natural change and migration of the scenario `migration` come from the upper migration variant, whose age
  structure differs from the main scenario; they are not the main scenario's births and deaths plus a migration shock.

## Sources

- Statistik Austria (2026). Bevoelkerungsprognose 2026, Hauptszenario, Wachstums-, Alterungs- und oberes
  Wanderungsszenario. Open data `OGD_bevstprog_PR_BEVJD_11`, data.statistik.gv.at, CC BY 4.0.
- Statistik Austria (2026). Bevoelkerungsbewegung 2026, Geburten, Sterbefaelle, Wanderung nach Bundesland und
  Szenario. Open data `OGD_bevbewegung_BEV_BEW_3`, data.statistik.gv.at, CC BY 4.0.
- Statistik Austria (2026). Haushaltsprognose 2026. Open data `OGD_f1741_HH_Proj_202302`, CC BY 4.0.
- OeROK (2022). OeROK-Regionalprognosen 2021-2050: Bevoelkerung. Bearbeitung Statistik Austria; table
  `OeROK_Prognose_2021.ods`, statistik.at.
