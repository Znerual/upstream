# 2026-11-24: no double counting of the waterworks (network share of the grants base, pipe share of the running cost)

The 1,600 EUR per newly connected person of the grants base came from the whole drinking-water investment (17.3 bn EUR), which
holds the waterworks; since the works grow by themselves and enter the base at 300 EUR per m3/day, they were counted twice.
`[grants] supply_eur_per_person` is now the network share, 1,390 EUR (86.8 %); `[network] eur_per_km_year` 1,300 to 1,130 EUR
(the same share; its staff and maintenance part held the works, now the works line). Sources and arithmetic: `regions/common/rules.toml`
[grants] and `docs/modules/society.md` (Municipal waterworks). Split: replacement value of the Austrian supply stock by asset type, calculated
from counts and KPC unit prices of the study "Technische Herausforderungen in der Siedlungswasserwirtschaft" (data of 2011,
Tabellen 12 to 17): production 2.27 bn EUR (springs 0.20, wells 0.11, treatment 0.07, buildings 0.71, reservoirs 0.89, pumps 0.23,
control 0.06) = 13.2 %; network 14.98 bn EUR (mains 11.24, house connections 3.43, hydrants 0.30) = 86.8 %; sum 17.2 bn EUR, as
the 17.3 bn EUR of the BMLUK sum. The study itself gives no stock split (new investment 93 % network, renewal 86 % network).
No tests needed new expected values: the mandatory and grants tests read the constants from the rules.
Passive player 1950-2020, seed 1, no decisions, same command as the entry below (`real_campaign_budget`), million EUR, negative
debt is a reserve; "grants only" keeps the per-km rate at 1,300 (Ybbs runs only).

| Package | Debt end of 2020 before | grants base only | both changes | Balance 2020 before | after | Grants payout 2020 before | after |
|---|---|---|---|---|---|---|---|
| Ybbs at Opponitz | +383 | +8 | -903 | +48 | +73 | 81.1 | 79.0 |
| Ybbs at Greimpersdorf | +675 | +287 | -853 | +39 | +73 | 81.2 | 79.0 |
| Country with the layers (`austria-layers`) | +8,628 | not run | +6,613 | -216 | -145 | not noted | 79.2 |

The grants base moves little (-2 MEUR a year of payout in 2020), the largest part comes from the network line (-10 MEUR a year in
2020, -13 % of the per-km half: 162.5 against 172.6 MEUR) and the interest on the cumulated difference. The passive player now has
a reserve on both Ybbs packages (without the works cost it was -1,156 and -1,103), the country is still 6.6 bn EUR in debt (6.1 bn
without the works cost).

Open points. (1) The works of the start year (about 4 MEUR a year, 6 % of the 1950 network line of 60 MEUR) are no longer charged
anywhere. (2) The renewal base is the pipes only; the renewal of the works (about 25 MEUR a year of eligible investment) is not
counted. (3) The split uses replacement values of the stock as a proxy for the investment shares of the last 65 years, and the
investment shares as a proxy for the running-cost shares. (4) The grants column of the 2026-11-24 entry below and the table in
`society.md` were stale; the sizes in `society.md` were replaced by the measured values.
