# 2026-12-25: Economic model: materials stocks and ratings of critical inputs, phase 0



Command: `uv run --no-project python -I pipeline/chains_download.py --folders economy-materials,economy-criticality --out data/logs/chains/raw` (both folders are fetched only on request and read by no step of the package). The figures below were computed from the downloaded files with throw-away scripts; nothing of this entry is in a package, and no rule changed. Rules concerned: `shocks.stock_days`, `shocks.stock_by_product`, `shocks.critical_share`.

**Question.** Entry 2026-12-25-06: with the stocks of the Annual Business Survey by industry every loss grows about 300 times, because services hold stocks of a few days and the solver takes every good above 0.1 % of the cost for critical. Is there an open source for the stocks of *materials* by industry, and an open rating of which inputs stop an industry? What would they change?

**What exists.**

| Source | Content | Licence, access | Verdict |
|---|---|---|---|
| U.S. Census Bureau, Annual Survey of Manufactures 2021, table AM1831BASIC01 (years 2018 to 2021) | Inventories of materials and supplies at the beginning and the end of the year (`INVMATB`, `INVMATE`), work in process and finished goods apart, and the cost of materials, parts and containers (`CSTMPRT`), by NAICS industry | Work of the United States government, public domain (17 U.S.C. 105). The bulk files of `www2.census.gov/programs-surveys/asm/data/2021/` need no key; the API of the same table needs a key and was not used | Usable. Manufacturing only, United States |
| Eurostat, structural business statistics | Change in stocks of goods and services, no level of the stocks | Open | Not usable for a stock in days |
| OECD STAN | No inventories | Open | Nothing |
| Pichler, Pangallo, del Rio-Chanona, Lafond and Farmer (2022), reproduction package, Zenodo record 7113762 | Ratings of IHS Markit analysts for every input of 55 industries of the WIOD classification: critical (1), important (0.5), not critical (0); the survey files by industry and the matrix (`data/IHS_matrices_processed/IHS_Markit_results_compact.csv`, rows inputs, columns industries); the stock days of the paper (`data/ons_table_ratio_inv_go.csv`) | Licence field of the record: Creative Commons Attribution 4.0. The article (Journal of Economic Dynamics and Control 144, 104527) is open access. The ratings were made by a commercial firm for the authors, who publish them under this licence | Usable with attribution. 560 MB, of which the matrix is 7 kB; only the matrix would be converted |

**Stocks of materials (United States, manufacturing).** 365 times the mean of the materials stocks of the year over the cost of materials, parts and containers:

| | 2018 | 2019 | 2020 | 2021 |
|---|---|---|---|---|
| All manufacturing, days of materials used | 27.4 | 29.5 | 33.5 | 31.6 |
| All stocks over shipments, days | 40.4 | 43.2 | 48.4 | 44.3 |

By subsector in 2021 the materials last 8.4 days (petroleum and coal products), 16.7 (food), 24.6 (transport equipment), 31.5 to 42.3 (paper, textiles, wood, chemicals, plastics, primary metals, minerals, printing, beverages), 46.8 to 52.0 (furniture, textile products, fabricated metal, electrical equipment) and 59.8 to 63.4 (leather, computers and electronics, miscellaneous, machinery, apparel).

Two things follow. The one value of the game, `shocks.stock_days` = 30, is the measured stock of materials of manufacturing as a whole (27 to 34 days), so its status can move from an order of size to a measurement of another country. And the stock days of the Annual Business Survey (`stock_days_by_product`) are all stocks over turnover, with finished goods and work in process, which do not help a firm whose input is missing; for manufacturing the materials alone are the right measure and the survey of the United States has them.

**Ratings of critical inputs against the present rule.** The present rule: a good (sections A to C) above 0.1 % of the cost of an industry is critical. On the Austrian coefficients of the package (64 products, mapped to the 55 industries of the rating by code) that is 338 pairs of a good and an industry. The analysts rate them:

| Using industry | Pairs | Critical (1) | Important (0.5) | Not critical (0) |
|---|---|---|---|---|
| Goods (A to C) | 181 | 102 (56 %; 89 % by coefficient) | 26 (14 %; 6 %) | 53 (29 %; 5 %) |
| Energy, water, construction (D to F) | 20 | 8 (40 %; 69 %) | 4 (20 %; 12 %) | 8 (40 %; 20 %) |
| Services (G to T) | 137 | 16 (12 %; 46 %) | 9 (7 %; 4 %) | 112 (82 %; 49 %) |

For the industries that make goods the present rule is close to the rating by value: nine tenths of the coefficients it calls critical are rated critical. For services it is not: four fifths of the pairs, and half of their value, are goods that the analysts rate as not needed for production. This is the cause of the growth of the losses in entry 2026-12-25-06 that the entry named: services with one to nine days of stock stop for goods that do not stop them. It is supported by the rating, not yet shown in the solver.

In the other direction the rating calls inputs critical that the solver never treats so: electricity for 31 industries, land transport for 28, telecommunications for 26, water for 19, wholesale for 19. Electricity and water have their own rules in the game; transport and telecommunications as critical inputs would be a new mechanism.

**What it would change, and what was not built.** Nothing was built. A build would have three parts, each a switch of its own, off:

1. A table `criticality.csv` of the package (input, industry, rating), converted from the matrix by `pipeline/chains_tables.py`, and a rule that takes a good for critical only where it is rated 1 (0.5 as a second switch or left out). This narrows the present rule; it does not add services as critical inputs.
2. Stocks of materials for manufacturing from the survey of the United States, by NAICS subsector mapped to the products C10 to C33, in place of the survey of all stocks; services keep `stock_days` until a source for their holdings of goods exists (none was found).
3. With 1 and 2 together `stock_by_product` could be tested again. The expectation from the table above is that the 300-fold growth disappears, because it came from services; that is a hypothesis until the solver has run with the rating.

Reasons not to build in this round: the rating changes which inputs stop an industry in every loss season, floods included, so the earlier validation runs of the solver and of the firm network (entries 2026-12-25-04 to -07) have to be run again, and the mapping of 64 products to 55 industries with ratings from the United Kingdom of 2020 needs its own check. The source is clear enough for that round.

**Limits.** The ratings are the judgement of analysts of one firm in spring 2020 for a pandemic model of the United Kingdom, for industries, not for firms. The stocks are those of the United States; 2020 and 2021 were years of disturbed supply. No source was found for the stocks of goods that services hold. The figures of this entry were computed once from the downloaded files and are not covered by a test.
