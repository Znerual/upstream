# 2026-12-27: Voter model drives the elections of the game behind a switch: six campaigns against today's draw

Page: `docs/modules/politics-voters.md`, sections 16 and 17. **Built, switched off** (`[coupling] elections`, `regions/austria/voters.toml`): the frozen model that drives the elections is not tested yet (entry 2026-12-27-18-voter, section 15.4).

**Command.** `modes_run data/export/austria campaign:2100 passive|steady 1..3` with the switch on and off, three runs at once (`data/logs/politics3/campaigns.sh`), on the package before the irrigation by district (main `6f535006` plus the branch at `d82ea7ec`). The player leads the party of the head of government of 1950. "Lost" is an election after which another party leads the government; about 33 elections in each run.

| | passive 1 | passive 2 | passive 3 | steady 1 | steady 2 | steady 3 | all |
|---|---|---|---|---|---|---|---|
| Elections lost, one draw (today) | 10 | 3 | 4 | 10 | 12 | 8 | 47 (24 %) |
| Elections lost, voter model | 18 | 17 | 14 | 26 | 19 | 25 | 119 (60 %) |
| Seasons in opposition of 603, one draw | 176 | 52 | 68 | 72 | 56 | 52 | 13 % |
| Seasons in opposition of 603, voter model | 312 | 324 | 260 | 352 | 248 | 360 | 51 % |
| Score 2100, one draw | 49.6 | 49.9 | 49.5 | 58.3 | 58.6 | 59.3 | |
| Score 2100, voter model | 49.7 | 49.5 | 46.7 | 58.4 | 57.4 | 57.6 | |
| Part of the water policy in the squared moves of the player's party | 1.2 % | 2.0 % | 0.9 % | 0.2 % | 0.3 % | 0.6 % | |

**Reading.** With real parties the player loses the lead far more often, because one party leads the government after only about half of the elections and a good water policy hardly helps: it moved the party by 0.4 to 0.8 points, all causes together by 4.5 to 8.1 points (root mean squares). In passive 3 the score falls by 2.8 points, because governments of others pass laws that cost the water fund money (debt part 0.61 against 0.95). No score, grade or target was changed. **Before the switch is turned on, the owner has to look at the scores**, which were set for a player who is in office most of the time.

**Without the rest of the game** (300 seeds, approval 50): the player's party leads after 47 percent of the elections from 1961 and 49 percent from 2023. In a game without orders the results lie in the 80 percent range of the fan in 72 to 88 percent of the cases (test `a_passive_campaign_follows_the_fan`).

**Water.** With the approval held at a value over 1,800 elections from 1995, the water policy explains 0.1 percent of the variance of the moves at an approval of 45 or 55, 0.4 percent at 40 or 60, 2 percent at 30 or 70, and 10 to 12 percent at 0 or 100.

**Found on the way.** The first election of a campaign from 1950 came a year late, since the term of five years was used before 2008 (corrected before these runs).

**Saves.** With the switch on, a campaign from 2023 saved before spring 2024 and loaded by a new process equals the uninterrupted one over eight seasons with a National Council election, and differs from the defaults.

**Merge gate** (`scripts/gate.sh merge --with-elections austria/voters:coupling.elections=true`), `game/politics-3` `fa47ff29` on main `70752dcf`: exit 0. The default campaigns equal main; the switched campaign resumes identically and differs from the defaults. The first gate (on `6f535006`) failed at one point: with plain `--with` the campaigns keep the office whatever an election says, so the switch did nothing. The option `--with-elections` was added for that.
