# 2026-12-21: Economic model improvements: population and public capital in GDP, stress tests and budget scope

Task: implement the four economic improvements identified after the migration scenario: link population/labour to
GDP (or at least GDP per head), add public-capital/productivity effects from water infrastructure, calibrate or at
least stress-test the sector sensitivities and migration response, and decide the budget scope.

### 1. Population/labour link to GDP

`economy.rs` adds `EconomyState` (saved in `CountryState::economy`, default factors 1 for older saves). From the
projection start year of the GDP series (Austria 2028; from the campaign start without a series) each calendar year
multiplies the potential output by

`((population / previous population) / (1 + reference_population_growth_annual)) ^ population_elasticity`

with `reference_population_growth_annual = 0.006` (the population growth embedded in the 2004-2024 GDP trend) and
`population_elasticity = 0.5` (a labour-share order of magnitude, estimated; `[economy]` in
`regions/common/rules.toml`). The observed and official forecast GDP years are unchanged. `EconomyStep` gains
`gdp_per_head_eur` and the population factor; the treasury API exposes GDP per head, the factors and the water
capital stock.

Measured with `cargo run --release -p upstream-game --example economy_stress` on the Austrian tables:

| Population path | Factor 2080 | Potential 2080 (million EUR) | Series 2080 | GDP per head 2080 / 2028 |
|---|---:|---:|---:|---:|
| main | 0.8441 | 683,034 | 809,188 | 1.641 |
| migration | 0.8966 | 725,489 | 809,188 | 1.550 |

A smaller population lowers total GDP by less than proportionally, so GDP per head rises; the migration scenario
keeps more people and therefore more total GDP than main.

### 2. Public water capital

`[water_capital]` in `regions/common/rules.toml`: initial stock 1,600 EUR per connected person (the supply stock per
person of `[grants]`: network 1,390 + production 210), depreciation 2 % a year, output elasticity 0.10 (order of
magnitude of the public-capital literature; estimated). The stock grows each season with the player's project
construction plus the municipal eligible investment of `mandatory::step_grants` (new connections, renewal and
waterworks). From the same projection start the potential output is multiplied by
`(stock / stock at the start of the projection) ^ elasticity`; the stock accumulates before it so the historic and
forecast series are unchanged.

Measured by the same example (2028-2080, initial stock from the 2028 population):

| Annual investment | Stock 2080 (million EUR) | Factor 2080 |
|---:|---:|---:|
| 0 | 5,116 | 0.8992 |
| 500 | 21,478 | 1.0379 |
| 1,000 | 37,839 | 1.0984 |

Without investment the stock depreciates and lowers potential; with investment the public capital raises it. Tests:
`economy::tests::water_capital_investment_raises_potential_after_the_projection`,
`turn::tests::economic_links_move_output_after_the_gdp_projection`.

### 3. Stress tests of sector sensitivities and migration response

- Sector sensitivities (`sector_sensitivity_stress_sweep_is_bounded` and the example): the full-shortage output gap
  of Austria is 0.3250 (the weighted sector GDP shares times sensitivities); scaling all five sensitivities by
  0.5x / 1x / 2x gives 0.1625 / 0.3250 / 0.6500, half shortages give half the gap, and the step with an extra flood
  gap stays bounded (`gdp_meur_year >= 0`, `potential > 0`).
- Migration response (`migration_response_stress_sweep_is_monotone_and_bounded` and the example): the factor is
  monotone in growth and debt and bounded to 0..1.5. On the real table:

| Growth deviation | Debt 0 | Debt 1 | Debt 3 | Debt 6 |
|---:|---:|---:|---:|---:|
| -5 pp | 0.800 | 0.800 | 0.600 | 0.300 |
| -2 pp | 0.920 | 0.920 | 0.720 | 0.420 |
| 0 | 1.000 | 1.000 | 0.800 | 0.500 |
| +2 pp | 1.080 | 1.080 | 0.880 | 0.580 |
| +5 pp | 1.200 | 1.200 | 1.000 | 0.700 |

Constant factors on the real migration table: 2050/2080 population 8.53/7.52 million at factor 0, 9.37/9.16 at 0.6,
9.93/10.26 at 1.0, 10.63/11.62 at 1.5. The sweep stays positive, monotone and within 0.5x to 1.5x of the baseline.

### 4. Budget scope decision

Decided 2026-12-21: the budget remains the national water fund's, not the whole state budget. The player is the
water administration; the fund's levy, tariffs, grants and debt are the decisions the game is about, and the score's
debt-over-GDP anchor and approval drivers are calibrated to that fund. A whole-state budget would dwarf every water
decision and break that calibration without adding a water decision. Documented in `docs/modules/society.md`
("Budget scope") and the open design questions; general taxation, transfers and counter-cyclical fiscal policy remain
outside the model.

### 5. Gates

- `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
  `cargo test --workspace`, `scripts/check_pipeline.sh` (ruff, 71 tests), `frontend/check.sh` (with the package
  re-exported if an exporter input changed).
- New tests: `economy::tests::population_link_follows_people_after_the_gdp_projection`,
  `economy::tests::water_capital_investment_raises_potential_after_the_projection`,
  `economy::tests::sector_sensitivity_stress_sweep_is_bounded`,
  `population_path::tests::migration_response_stress_sweep_is_monotone_and_bounded`,
  `turn::tests::economic_links_move_output_after_the_gdp_projection`, plus `gdp::tests::parses_and_interpolates_geometrically`
  for the projection start.
- Scripted check: `cargo run --release -p upstream-game --example economy_stress`.

### 6. Assessment and limits

The four improvements are implemented and tested. The population and public-capital links are deliberately applied
after the observed and forecast GDP years so the historic record and the official forecast stay unchanged; their
coefficients (0.5, 0.006, 1,600 EUR, 2 %, 0.10) are estimates, not fitted to Austrian macro data. The links are
national, not regional; the budget scope decision keeps the water fund. The reference campaign scores and scenario
targets of `regions/austria/scenarios.toml` were not remeasured for the post-2028 GDP path yet.
