# Avalanches from a layered snowpack and wind drift: research, data, design and prototype

State: phase 0, work in progress. Section 1 was written and committed **before** any model result was compared with a
record. The other sections follow.

## 1. Test protocol, fixed before the comparison

**Records**

| Record | Use | Period |
|---|---|---|
| Danger level of the Tyrolean bulletin, 12 regions, highest value of the day over elevation and time of day | fit and test | 1993/94 to 2017/18 (CAAML archive), 2018/19 on (Avalanche.report) |
| Highest danger level of the other Austrian services (Techel 2018, EnviDat) | test only, other regions | 2011/12 to 2014/15 |
| Avalanches of the event cadastre of the torrent and avalanche control service, day known, day of month not 1 (placeholder) | fit and test | winters 1961/62 on; 1950/51 and 1953/54 apart |
| Eight dated closures of the Arlberg railway (`transport.md`, section 10) | test only | 1999, 2012, 2018, 2019, 2021 |

**Split by winter (November to April)**

- Fit: 1993/94 to 1997/98 and 1999/2000 to 2010/11. Event cadastre also 1961/62 to 1992/93.
- Test: 1998/99 (Galtür) and 2011/12 to the end of the weather record. 1950/51 and 1953/54 are test winters of the
  event cadastre; their weather is scaled reanalysis.
- All parameters of the snowpack come from publications and are not fitted. Wind factors are fitted on station wind of
  the fit winters. Only the last step (features to danger level, features to release) is fitted to the records.

**Models compared, all with the same fitted last step** (ordinal logistic regression, same days and regions)

- B0: the rule of the game, 50 mm water equivalent of snowfall in three days (yes or no). Also 57 and 95 mm.
- B1: three-day snowfall of the unit alone.
- B2: snowfall of one and three days at the release bands and the season (sine and cosine of the date); no snowpack, no wind.
- M1: B2 and the layered snowpack without drift.
- M2: B2 and the layered snowpack with drift.

M2 is worth building only if it beats B2 on the test winters. M1 against M2 shows the worth of the wind.

**Measures.** Exact agreement, agreement within one level, mean of the recalls per level, rank correlation, hit rate and
false alarm ratio for "level 4 or 5", days per winter and level. For events: area under the ROC curve per unit and
day, and hit rate at an equal number of alarm days. For closures: alarm on a closure day or the day before; alarm days
per winter. The previous day's bulletin level is never an input.

**Not blind.** The eight closures, the number of cadastre events per winter and on the worst days, and the known
avalanche winters were seen before this protocol. No danger level statistics were computed before it.
