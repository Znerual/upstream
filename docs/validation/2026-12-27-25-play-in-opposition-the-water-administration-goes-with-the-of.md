# 2026-12-27: Play in opposition: the water administration goes with the office, six campaigns against round 3

Page: `docs/modules/politics-voters.md`, section 20. **Built, switched off** (`[coupling] elections`, `regions/austria/voters.toml`).

**Command.** `modes_run data/export/austria campaign:2100 passive|steady 1..3` with the switch on, three runs at once (`data/logs/politics4/campaigns.sh`), the same package for both columns. "Round 3" is the program of main `8faaad76` (the player keeps the water administration in opposition), measured again because the package had changed since entry 2026-12-27-19-voter. "Now" is commit `20db1c38`. The scripted player passes laws, builds only in office, and campaigns before elections (steady only); the passive one orders nothing.

| | passive 1 | passive 2 | passive 3 | steady 1 | steady 2 | steady 3 |
|---|---|---|---|---|---|---|
| Score 2100, round 3 | 49.8 | 50.2 | 49.8 | 56.2 | 56.4 | 55.6 |
| Score 2100, now | 51.3 | 51.3 | 50.8 | 55.6 | 54.1 | 54.8 |
| Seasons of 603 with the water administration, now | 135 | 251 | 347 | 247 | 387 | 251 |
| Seasons in opposition, round 3 | 352 | 228 | 200 | 332 | 152 | 348 |
| Seasons in opposition, now | 468 | 352 | 256 | 356 | 216 | 352 |
| Elections lost, round 3 | 20 | 12 | 11 | 23 | 13 | 20 |
| Elections lost, now | 26 | 19 | 14 | 27 | 16 | 21 |
| Mean debt over output, round 3 (%) | 0.19 | -0.26 | 0.17 | 0.14 | 0.09 | 0.17 |
| Mean debt over output, now (%) | 0.33 | 0.24 | 0.24 | 0.13 | 0.33 | 0.29 |
| Safe drinking water, own / other governments (%) | 94.3 / 96.1 | 94.9 / 96.3 | 95.6 / 96.0 | 95.1 / 96.2 | 95.5 / 96.4 | 95.0 / 96.4 |

**Reading.** A passive player gains 1 to 1.5 points, because other governments build treatment plants, sewage works and buffer strips. A steady player loses 0.6 to 2.3 points: the government restores no rivers and keeps more debt. The shares of safe water of the two rows are not a comparison of skill: the player governs more in the first decades, when fewer people had safe water. The number of elections lost differs from round 3 in every run; the water policy now counts for another party, which moves the draws, and six runs do not separate that from chance. No score, grade or target was changed.

**Proposals.** The scripted player proposed a higher water levy only; all 51 proposals were voted down (92 of 92 in round 3). Most other laws have a real chance (test `report_proposals`, section 20.3).

**Corrected on the way.** (1) The government ordered a second treatment plant for a town while the first was under construction, because its size followed the demand; 2,934 plants fell to 1,965 in passive 1. The steady strategy of `modes_run` has the same fault and was left as it is, since the grades rest on it. (2) The government answered a debt once in a term, and the debt reached 13 billion EUR in 2094 in one run (scores then 54.3, 52.5 and 53.5 for the steady player). It now answers every year while the debt is above its own limit.

**Speed.** A season takes 1.7 to 2.3 s in these runs, less than in round 3 (2.2 to 3.6 s), because the default policy does not search for river works.
