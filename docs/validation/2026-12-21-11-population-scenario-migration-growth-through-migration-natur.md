# 2026-12-21: Population scenario migration: growth through migration, natural decline and the economic link

Task: add a Bundesland-specific population scenario whose growth comes from net migration and whose natural
change is a birth deficit (births below deaths), with a total population above the main scenario and with the
immigration component linked to the economic key metrics of the game, so that a worsening economy lowers
immigration. The scenario is a switch of the population path (`docs/modules/population-path.md`); the default
stays `main`.

### 1. Data and method

- Statistik Austria, Bevoelkerungsprognose 2026 (`OGD_bevstprog_PR_BEVJD_11`), scenario `migration` = upper
  migration variant F-S25V4: annual mean population by Bundesland, 2015-2080.
- Statistik Austria, Bevoelkerungsbewegung 2026 (`OGD_bevbewegung_BEV_BEW_3`), same scenario F-S25V4: births,
  deaths, international and internal migration by Bundesland, 1961-2080. The pipeline writes the annual natural
  change (births minus deaths) and the baseline net migration by Bundesland and flow year 2015-2079. The baseline
  net migration is the year-on-year change of the published upper migration population minus the natural change,
  so that at factor 1 the integrated population follows the published upper migration projection exactly.
- The district shares stay those of the OeROK-Regionalprognosen 2021, as in the main scenario.
- Economic link: `f = clamp(1 + 4 (growth_annual - reference_growth) - 0.1 max(0, debt_years - 1), 0, 1.5)`.
  The growth deviation is the annualised GDP growth of the last simulated season minus `economy::reference_growth`;
  `debt_years` is the debt of the last season in years of revenue. The factor of flow year `y` is recorded once
  in the first season of the year `y + 1` and saved in `Campaign::population` (`PopulationState`); later seasons
  keep it. Before the last demand year and for years before the campaign start it is 1.

### 2. Population totals

Annual mean population of Austria, million (sum of the nine Bundeslaender of the table; model integration of the
flows, test `the_real_table_has_the_migration_scenario`):

| Year | main | migration | difference |
|---|---|---|---|
| 2023 | 9,130,736 | 9,130,736 | 0 |
| 2030 | 9,282,972 | 9,420,186 | +137,214 (+1.5 %) |
| 2050 | 9,330,849 | 9,933,011 | +602,162 (+6.5 %) |
| 2080 | 9,037,219 | 10,255,704 | +1,218,485 (+13.5 %) |

Nationwide natural change (births minus deaths) is -12,155 in 2023, -18,663 in 2030 and -32,652 in 2050; the
model's baseline net migration (derived from the population change) is 59,342, 55,893 and 46,609 in those years
(the published component net migration of F-S25V4 is 66,629, 57,323 and 47,497). Natural change is negative
nationwide from 2020 on, though some Bundeslaender still have a small surplus in early years; net migration is
positive in every Bundesland and year. The scenario therefore grows through migration while its natural
component declines through the birth deficit.

### 3. Economic response

Factor values from the settings (test `the_migration_factor_follows_growth_and_debt`):

| Economy | Factor |
|---|---|
| GDP growth at the reference, debt <= 1 year of revenue | 1.00 |
| GDP growth 1 percentage point below the reference | 0.96 |
| GDP growth 3 percentage points below the reference | 0.88 |
| GDP growth 3 percentage points below, debt 3 years of revenue | 0.68 |
| GDP growth 1 percentage point above the reference | 1.04 |
| extreme crisis / boom | clamped to 0.00 / 1.50 |

Integrated population at constant factors (the same table and flows, test
`the_real_table_has_the_migration_scenario`): factor 0.8 gives 9,652,472 in 2050 and 9,708,356 in 2080; factor
0.5 gives 9,231,663 and 8,887,333; factor 0 gives 8,530,315 and 7,518,962. A worse economy thus lowers
immigration and the natural decline takes over; a boom raises the population above the upper migration
projection.

The season loop test `the_economy_scales_the_migration_of_the_next_year` sets the growth of the last simulated
season 5 percentage points below and above the reference on a synthetic dynamic path and checks the next year's
people: the crisis arm has `(99 + 0.8 * 6) / (99 + 6)` of the trend arm, the boom arm `(99 + 1.2 * 6) / (99 + 6)`.
The save test `a_saved_dynamic_path_keeps_its_migration_factors` packs a campaign after a crisis season, restores
it into a fresh campaign with the package zones, and checks the saved factors, the demand rows and four further
seasons. The record years replay unchanged (the existing record test and the path tests).

### 4. Gates

- `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
  `cargo test --workspace` (777 passed, 2 ignored; doctests passed).
- `scripts/check_pipeline.sh`: ruff 0.17.6 clean, 71 pipeline tests passed.
- `pipeline/population_projection.py` rebuilt `regions/austria/population_projection.csv` (7,685 rows; the 1,830
  new rows are the migration population series and its natural and migration flows).

### 5. Assessment and limits

The scenario meets the request: it is Bundesland-specific, grows above main, splits the change into a negative
natural component and a positive migration component, and scales migration with GDP growth against the trend
and with debt in years of revenue. The economic response is national (one factor for every Bundesland), the
natural change and migration come from the upper migration variant rather than a decomposition of the main
scenario, and the default scenario stays `main` until the owner decides otherwise.
