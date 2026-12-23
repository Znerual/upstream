# 2026-12-23: Economic model: trade partners and companies of the world

Code `sim/upstream-game/src/economy2/partners.rs`; test `cargo run --release -p upstream-game --example economy2_partners -- data/processed/austria/economy/inputs`.

**Data that can ship.** Exports of goods reported by Austria by partner and two-digit product from 2002 (Eurostat Comext, `DS-059366`; the copyright notice excludes only data that Austria declares at eight digits), growth of GDP by country (World Bank, World Development Indicators, CC BY 4.0). Partners with a known growth cover 99 % of the exports of 2022.
FIGARO cannot carry the world side: its cells outside the EU, EFTA and the candidates are not free for commercial reuse. The OECD table (ICIO 2026) is used offline only; nothing in `regions/` or in a package comes from it.

**Total exports.** Growth of real exports of goods and services (national accounts) on growth of GDP, 2003 to 2025 without 2020 to 2022:

| Foreign demand | Slope | R2 | Error in 2015 to 2025, estimated to 2014 (points) |
|---|---|---|---|
| euro area | 2.65 | 0.85 | 2.47 |
| all partners, weighted by the exports of the year before | 2.98 | 0.88 | 1.89 |

The partners are better, on eight test years only. The quarterly equation keeps the euro area: quarterly GDP of the partners is not in the data, and the residuals drawn from the record already contain what the other partners did in the quarter. Adding their growth to the equation would count it twice.

**Products: negative result.** Exports of a product to a group against the growth of the group, relative to the other pairs of the same year: slope 2.18 (0.67) to 2014, 0.92 (0.61) after it, R2 below 0.02. With the slope of the first period the error after 2014 is 13.63 points, without it 13.61. Export demand is therefore not split by partner and product.

**Adopted.** The groups (other Europe, North America, East Asia, others) take the growth that they had against the euro area in the year whose quarter is drawn. Their output is reported and drives the revenue index of the companies of the world. Nothing of the domestic economy depends on it (test `partners_follow_the_drawn_year_and_change_nothing_else`).

**Check against the OECD table (offline, one calculation outside the repository; no code or value of it is kept).** Shares of the groups in the exports of goods of 2022, OECD against Comext: euro area 48 and 55 %, other Europe 26 and 26 %, North America 10 and 8 %, East Asia 11 and 7 %, others 6 and 5 %. The OECD follows the goods to the user behind the first country, so Germany and its neighbours weigh less.
Branches of 1995 to 2024 (67,325 pairs of country and branch above 1 billion USD): the share of a branch in the output of its country hardly moves with the growth of GDP (slope -0.09, standard error 0.03; manufacturing 0.02). An index with elasticity 1 to regional output is therefore right on average; it says little about a single branch and nothing about a single company.

**Not covered.** The companies follow one of five regions, not their country or industry. They do not fail, enter or invest, and supply no Austrian firm.
