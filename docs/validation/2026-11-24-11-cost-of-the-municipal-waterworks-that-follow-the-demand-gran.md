# 2026-11-24: cost of the municipal waterworks that follow the demand (grant share plus operation)

The works grew for free (`follow_demand`, country package entry below). Now the capacity they add is eligible investment
and its operation is a budget line (`docs/modules/society.md`, Mandatory costs). Passive player 1950-2020, seed 1, no
decisions: `UPSTREAM_DEV_KEEP_OFFICE=1 UPSTREAM_BUDGET_YEARS=71 UPSTREAM_DATA=<package> cargo test --release -p upstream-godot
real_campaign_budget -- --include-ignored --nocapture` (the test prints the new column "works"). Same code with both unit costs
set to 0 against the real values, million EUR; negative debt is a reserve.

| Package | Debt end of 2020 before | after | Works operation 2020 (per year) | Capacity added 1950-2020 (m3/day, country scale) | Balance 2020 before | after |
|---|---|---|---|---|---|---|
| Ybbs at Opponitz (k = 772 to 939) | -1,156 | +383 | 20.9 | 1.95 million | +82 | +48 |
| Ybbs at Greimpersdorf | -1,103 | +675 | 17.9 | 2.15 million | +78 | +39 |
| Country with the layers (`austria-layers`, copy of the package of the layers branch, 789 units) | +6,104 | +8,628 | 18.4 | 2.44 million | -124 | -216 |
| Country, older 909-unit package (`austria`, its `water_use.toml` has no `[supply.municipal_works]`) | +15,078 | unchanged (the works do not grow there) | 0 | 0 | -521 | -521 |

The passive country budget gets 2.5 bn EUR (41 %) worse by 2020; the balance of the country package was negative before
(-124 MEUR in 2020, interest 181 MEUR) and the extra interest on the extra debt (255 MEUR in 2020) is most of the
2020 difference. Of the 2.5 bn about 0.9 bn is the operation itself (works line 9 to 18 MEUR a year from 1970) and the rest
interest on it; the grant share on the added capacity is small (1.95 to 2.4 million m3/day times 300 EUR = 0.6 to 0.7 bn EUR
of eligible investment, 5 to 11 % of it granted: at most 0.08 bn EUR over 25 years, outstanding commitments +3 MEUR in 2020).
The grant rate was not changed.

Unit costs (estimates, sources in `regions/common/rules.toml`): 300 EUR per m3/day of added capacity (EUR 2020; a production
well of the Wasserwerk Grossharthau, Saxony, 2024: 265,000 EUR for 55 m3/h = 200 EUR per m3/day, about 170 at 2020 prices;
154 to 412 USD per m3/day for new treatment plants in a survey, search summary only; well plus simple plant rounded to 300),
operation 9 EUR per m3/day and year (3 % of the investment; no sourced Austrian or German value found). The capacity is the
town's wells (0.8 times the demand), spring catchment (1.2) and river intake (0.5) of `regions/common/actions.toml`, so one
m3/day of demand growth adds 2.5 m3/day and costs 750 EUR of eligible investment and 22.5 EUR a year to run.

Choices and caveats. (1) The operation is charged on the capacity added since the start, not on the installed stock: with
the stock of 1950 (2.5 times the 1950 demand) the line starts at 28 MEUR a year against a 64 MEUR network line that is already
calibrated to the supply of 1950, and the passive country debt would be 10.2 bn instead of 8.6 (Opponitz 6.6 bn, Greimpersdorf
2.7 bn); that first variant was measured and dropped. (2) The investment per connected person (1,600 EUR) comes from the whole
drinking-water investment (17.3 bn EUR) and already holds works, so the eligible base counts them partly twice. (3) The
operation line multiplies the cumulative catchment capacity with the current country scale `k` (k rises with the population
share of the catchment, 772 to 939 at Opponitz), the grants add the capacity at the `k` of its season.
