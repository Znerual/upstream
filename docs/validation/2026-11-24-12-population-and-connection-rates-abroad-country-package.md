# 2026-11-24: population and connection rates abroad (country package)

Foreign units kept the GHS-POP pattern of 1975 before 1975 and Austria's connection rates. Now the pattern abroad is scaled
to municipal totals (Bavaria: GENESIS 12411-002 and Heft 451; Czechia: CZSO censuses 1950-2021; population indices for the
German cells outside Bavaria and the small parts) and the demand tables of foreign units take their owner's connection
rates (`docs/research/foreign-population.md`, Implementation; `docs/modules/water-use.md`). Rebuilt with
`build_country.py --steps population,display` on the extended package (1,216 units).

Sample check, municipal totals that scale the grid, at mid-year as the demand tables use them, against the census (and the
GENESIS value of 31 December before; 2020: GENESIS 31.12.2020 and the Czech census of 2021):

| Place | 1950 census / model | 1961 census, 31.12.1960 / model | 1970 census, 31.12.1970 / model | 2020 reference / model |
|---|---|---|---|---|
| Munich | 830,833 / 830,833 | 1,085,067, 1,101,389 / 1,111,919 | 1,293,599, 1,311,987 / 1,301,457 | 1,488,202 / 1,481,451 |
| Augsburg | 208,549 / 208,549 | 244,206, 241,671 / 242,417 | 254,233, 256,595 / 255,849 | 295,830 / 294,274 |
| Regensburg | 119,633 / 119,633 | 127,343, 126,018 / 126,442 | 133,066, 134,491 / 134,067 | 152,270 / 151,433 |
| Passau | 47,789 / 47,789 | 47,056, 47,760 / 47,827 | 48,797, 49,100 / 49,033 | 52,415 / 52,324 |
| Brno | 299,099 / 299,870 | 324,173 / 324,868 | 344,218 / 343,365 | 398,510 (2021) / 397,119 |
| Znojmo | 25,146 / 25,217 | 27,456 / 27,532 | 29,645 / 29,552 | 33,736 (2021) / 33,760 |

The model equals the census at its date; the differences are the interpolation to mid-year (Bavaria from 1961 on the
year-end Fortschreibung, which lies 1.5 to 2.5 % above the census of 1961 in the big cities). The part of a municipality inside the
unit network is 99 to 101.5 % of its total for five of the six (cell rasterisation at the border); Munich's is 71 %: the west
and north of the city drain to the cut Wuerm and Amper and lie outside the unit network.

Country package, units abroad (demand tables, mid-year):

| | 1951 before | 1951 after | 2023 before | 2023 after |
|---|---|---|---|---|
| People in units abroad | 6.92 million | 5.58 million | 8.34 million | 8.43 million |
| German / Czech units | 5.28 / 1.38 million | 4.12 / 1.25 million | 6.59 / 1.44 million | 6.66 / 1.47 million |
| Connection rate German / Czech units | 0.35 / 0.35 | 0.74 / 0.40 | 0.93 / 0.93 | 0.995 / 0.950 |
| Public withdrawal of the units abroad (m3/day) | 248,000 | 371,000 | 1.68 million | 1.80 million |

Map: Munich's cluster 982,000 people in 1951 (before 1.6 million; city 830,833 plus suburbs; the research note estimated
0.93 million for city and Landkreis) and 1.93 million in 2023 (before 2.03 million); Augsburg 250,000 / 401,000,
Regensburg 141,000 / 205,000, Passau 45,000 / 49,000, Brno 309,000 / 413,000, Znojmo 25,000 / 35,000 (1951 / 2023). 432 towns
abroad hold 4.0 million people in 1951 and 6.6 million in 2023. Headless screenshots (water use view, `UPSTREAM_SITES_YEAR`
1951 and 2020, Munich, Brno and the Bavarian Danube; `screenshots/foreign-population/`, not in git) were looked at by eye:
the towns abroad keep their places and names, carry the hatching of household wells in 1951 (Bavaria 15 %, Czechia 42 %,
Austria 48 % of the town's water use from wells) and none in 2020, and their water use grows four- to fivefold (Munich 87,000 to
413,000 m3/day, Brno 22,000 to 85,000).

Heft 451 parse: 1,322 of 2,078 Bavarian municipalities read for 1950 (80 % of the 1950 population of the Bavarian domain),
the rest from the Kreis sums; every city of the table equals its printed value.
