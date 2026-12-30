# 2026-12-29: Voter model in long campaigns: both models fail the long-run criterion K6, a fifth round freezes nothing, the switch stays off

Page: `docs/modules/politics-voters.md`, sections 21 to 23. The one test of the model (entry 2026-12-28-13-voter) is unchanged: K1 failed (0.9709 of the better naive rule, 0.97 allowed), K2 to K4 passed. The owner first decided to switch the elections on all the same, then, after long campaigns with the switch on, to keep them **off by default until a model passes K6**.

**Default game.** 18 reference campaigns to 2100 with the switch off give every reference of `modes.md` again. No reference and no target of a scenario changes. A save written by main (Ybbs at Opponitz, spring 1965) plays on for 40 seasons to the same state bit by bit as in main, with the switch off and on.

**K6** (mean share of every camp over the elections 20 to 38 in a row, all countries; band from 688 elections of 37 countries, fixed in commit e1a2e66a before the measurement) **and K7** (Austria 2025 to 2100, 300 seeds, wide band):

| | soc | chr | nat | eco | lib | com | K6 | K7 |
|---|---|---|---|---|---|---|---|---|
| Band of K6 | 24.7 to 33.9 | 30.5 to 42.4 | 3.0 to 8.2 | 1.5 to 3.6 | 8.1 to 18.2 | 3.7 to 9.5 | | |
| Third model (tested, behind the switch) | 17.3 | 19.0 | 11.9 | 9.6 | 13.2 | 11.1 | failed | passed |
| Fourth model (untested) | 22.2 | 28.5 | 10.8 | 6.1 | 13.2 | 8.6 | failed | passed |
| Fifth round, best error (`b` = 0.05) | 24.9 | 30.9 | 9.6 | 5.2 | 13.4 | 7.7 | failed | not run |

- **Cause of the drift:** the chance keeps the median of a share and raises its mean. With the mean kept, the third model ends in Austria where the fourth does. The random walk of the families abroad and the wear of office add little.
- **Weakness of K6, found after the measurement:** the last results of the 37 countries lie outside its band for four camps already (soc 20.9, chr 29.7, nat 14.4, eco 5.3). The criterion was not altered; the owner decides.
- **Fifth round:** none of eight strengths of a pull to the level of the family passes K6, so nothing is frozen and no unseen election is spent.

**The switch on against off**, 18 campaigns: the player loses 5 to 27 elections instead of 1 to 10 and spends 84 to 468 of 603 seasons in opposition instead of 0 to 72. The gap between passive and scripted play to 2100 falls from 7.5 to 3.8 points on Austria, from 10.5 to 5.8 on Greimpersdorf, from 9.6 to 7.8 on Opponitz.

**Time out of government** (record: 49 parties with 25 to 50 percent of the votes, median 44 percent of the time, quartiles 32 and 57; SPÖ and ÖVP 21 and 22): by the rules of the game a large party is out for 29 to 42 percent. Single spells are too long, because no government falls between elections, and SPÖ and ÖVP govern together half as often as in the record.

**Limits.** The fit set and the record of K6 are the same table. The runs of K6 hold the economy and the families abroad constant. The scenarios were not played with the switch on.
