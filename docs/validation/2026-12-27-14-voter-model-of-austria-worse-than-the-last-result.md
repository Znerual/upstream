# 2026-12-27: Voter model of Austria: worse than the last result

Page: `docs/modules/politics-voters.md`; evidence: `docs/research/politics.md`. **The model failed its main tests. It is in the game as a shadow, off, and moves nothing.**

**Question.** Can growth, unemployment, inflation, asylum applications, the party families of Europe and the parties in government predict Austrian elections better than the last result?

**Data.** 24 National Council elections (Ministry of the Interior) and 157 state elections since 1945 (German Wikipedia, checked against open data of Burgenland and Carinthia: largest difference 0.06 points), by camp. Fit to 2012, test from 2013. The criteria were committed before the fit (`fe39dcdf`), the values before the test (`b04107e0`); the test was run once with `voters_check test`. All results up to 2025 were public knowledge.

| Check | Model | Last result | Last result and family abroad | Verdict |
|---|---|---|---|---|
| National Council, 4 elections, mean error of five camps | 4.92 points | 4.59 | 4.78 | **failed** |
| States, 26 elections | 5.16 points | 4.88 | 4.94 | **failed** |
| 80 percent range holds | 53 % of 150 values | | | **failed** (65 to 92 %) |
| Right sign of moves of 1 point and more, states | 44 % of 110 | | | **failed** (60 %) |
| Turnout, 26 elections | 3.75 points | 3.84 | | passed |
| Seats of 2019 and 2024 from the votes | exact | | | passed |
| New lists, squared error of the chance to pass 4 percent, 11 lists | 0.106 | plain rate 0.199 | | passed |
| New lists, 80 percent range | 7 of 11 | | | passed |
| Federal President 2016 and 2022 | 10 of 13 candidates in the range | | | not judged |

**Reading.** The fit period holds almost no signal beyond the last result (gain 0.08 points for the nation). The effect of asylum applications has the wrong sign. The largest errors come from a scandal, a pandemic, a change of leader and new parties, none of which is an input.

**Decision.** By the protocol the coupling to the elections of the game is not on by default; the choice is with the owner (section 8.4 of the page). Nothing was fitted again.

**Unseen test.** The fan for Upper Austria (autumn 2027) and Tyrol (autumn 2027) is committed in section 8.2 of the page.
