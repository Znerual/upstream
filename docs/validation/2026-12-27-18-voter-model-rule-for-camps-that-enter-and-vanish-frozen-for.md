# 2026-12-27: Voter model: rule for camps that enter and vanish, frozen for the elections after November 2023

Page: `docs/modules/politics-voters.md`, section 15. **Frozen, not tested.** The test needs elections that no copy in the project holds; the CC0 release of ParlGov is not available before the week of 2027-01-04. The coupling stays off until it is passed.

**Question.** The second model failed on its range because camps that come from zero or vanish had no rule (entry 2026-12-27-17). Does a rule with few fundamentals, and a chance that grows with the measured volatility, give a range that can be trusted?

**Order of the work.** Protocol `9458240b`, before any fit. Freeze `4ce32ecd`: `regions/common/voters_entry.toml`; the effects of `voters_panel.toml` are unchanged. The spent hold-outs were run after the freeze.

| | Elections | Error over the better naive rule | 80 % range, counted values | Entries seen, expected (central 95 %) | Exits |
|---|---|---|---|---|---|
| Choice set, countries left out | 381 | 0.961 | 79.0 % of 1,686 | 82, 84.8 (constants fitted with volatility left out) | 57, 58.5 |
| Hold-out A, **spent** | 137 | 0.950 | 70.9 % of 592 (62.3 before) | 45, 33.7 (24 to 44) | 42, 32.7 (24 to 42) |
| Hold-out B, **spent** | 63 | 0.951 | 82.5 % of 332 (81.6 before) | 9, 4.4 (1 to 9) | 4, 6.9 (2 to 12) |

**Reading.** Exits can be told from size and age (log score 0.107 against 0.154 for the plain rate, countries left out). Entries hardly can (0.358 against 0.367). In A the range only just reaches the lower limit of 70 percent and the entries lie one above their interval, so the test can still fail.

**State elections of Austria, spent.** Range 70.6 percent (1986 to 2012) and 64.3 percent (from 2013). 24 entries were seen where the rule of the parliaments expects 5.2: the transfer to states does not hold.

**Left for the holder of the release:** the five steps of section 15.4. Criteria K1 to K4 and the least number of elections are fixed in section 15. The third fan for Upper Austria and Tyrol 2027 is in section 15.3.
