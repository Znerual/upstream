# 2026-12-27: Avalanche danger level: why level 3 is too frequent, diagnosis on spent winters; test on the canton of Bern not possible

Tables, limits and proposals: `docs/research/avalanche.md`, section 26. **No change of the game, nothing fitted.** The winter 2025/26 stays unseen.

**Question.** The law gives level 3 or 4 on more region days than the bulletins, and limits fitted on Tyrol did not cure it (2026-12-27-01). Which input drives the excess?

**Data.** 71,372 region days with a rating, November 2021 to April 2025, all spent; full bulletins of the seven services for the elevation ranges and aspects. The ratings of the services besides Tyrol were used to look only.

| | Tyrol | Other states |
|---|---|---|
| Level 3 or 4: model; bulletin | 34.7; 27.3 % | 25.1; 14.7 % |
| False days (model 3 or 4, bulletin lower) | 16.5 % | 14.0 % |
| Missed days (the reverse) | 9.1 % | 3.6 % |
| Bulletin 2, model 3 or 4 | 28.7 % | 26.2 % |
| False days with 5 to 20 mm of new snow in three days (bulletin 2, model 3) | 66 % | 63 % |

| Checked | Result |
|---|---|
| New snow | drives it: 81 % of the difference in the score; at 5 to 10 mm in three days the model has level 3 or 4 on 62 % of the days in Tyrol (bulletin 25 %) and on 52 % in Upper Austria (6 %) |
| Drift | adds to it in Styria, Upper and Lower Austria, the smaller part |
| Air temperature, weak-layer measure | no cause: colder days go with the snowfall, the weak-layer measure hardly differs |
| Elevation bands | no cause: with only the terrain above the bound of the bulletin the share rises from 28.0 to 36.6 % |
| Aspect | listed in the bulletin as often as a random one |
| Weather nodes, distance to the border | rank correlation with the excess 0.06, and 0.30 with larger excess far from the border |

**Reading.** The false days are as frequent in Tyrol as elsewhere. Tyrol balances them with missed days at level 3 without new snow (old weak layers, wet snow), the other states have few of these, so the same error shows as an excess there.

**Decision.** The law stays. Three proposals with protocol sketches for the winter 2025/26 are in section 26: a law for level 3 with other terms for small snowfalls and dry days, permission of the other services for a fit, and a double level "2 to 3" near the limit.

**Test on the canton of Bern** (frozen in 2026-12-25-57): **not judged, not run.** On 2026-12-27 `geofiles.be.ch` and `www.be.ch` did not accept a connection from this machine (time out after 135 s, several attempts), while other Swiss servers answered. The catalogue opendata.swiss lists the file as open data, but all its formats lie on the same server. No file of the cadastre was seen; the protocol stays frozen.
