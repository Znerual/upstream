# 2026-12-27: Effect of a planned work on the economy

Method, limits and decisions: `docs/research/work-economy.md`. Command: `work_economy <package> 26` (example of `upstream-godot`), a copy of main's `data/export/austria`, economic model and firm network on, seed 1. Campaign from 2023, the work planned after 26 seasons, in autumn 2029.
Output is that of the country, million EUR a year, difference with minus without. No rule, score or save changed.

**The preview left out the largest effect.** Before this entry a finished work did not count as public water capital in the preview. Levees at unit 1134 (27.5 million EUR, no flood in the seasons played) showed a difference of exactly 0. In the campaign they raise the output while they are built.

**Preview of the order beside two campaigns** that differ by the order alone. The campaigns have the generated weather of the game and their own chance, the preview three stretches of the record and chances of its own.

| | Campaigns | Preview, three courses | Difference |
|---|---:|---|---|
| Levees, first season | 8.30 | 8.31, 8.34, 8.46 | +0.2 to +1.9 % |
| Reservoir of 20 million m3 (60.3 million EUR), first season | 9.10 | 9.12, 9.15, 9.28 | +0.2 to +1.9 % |
| Levees, mean of four seasons | 20.0 | 20.5, 20.5, 21.0 | +2 to +5 % |

The test `the_preview_is_the_difference_of_two_campaigns` holds the first season within 5 % on the synthetic basin. With the weather and the chance of the campaign a copy is the campaign bit for bit (`trial_tests.rs`, since 2026-12-25).

**As if finished**, mean of four seasons, three courses:

| Work or law | Output | of it capital | lasting losses | losses of the season |
|---|---|---|---|---|
| Levees, 27.5 million EUR | 65.2, 65.2, 66.7 | 65.1, 65.2, 66.7 | 0.0 | 0.0 |
| Wells of 20,000 m3 a day, unit 167, 2.0 million EUR | 5.8, 8.2, 7.1 | 4.8, 4.8, 4.9 | 1.0, 3.4, 2.2 | 0.05, 0.08, 0.04 |
| Reservoir, unit 167, 60.3 million EUR | 147, 148, 153 | 143, 143, 146 | 4.5, 5.3, 6.7 | 0.09, 0.12, 0.16 |
| Fish pass, unit 167, 70.9 million EUR | 167, 167, 171 | all | 0.0 | 0.0 |
| Tariff at twice its level | 6.9, 11.2, 8.6 | 0 | 7.0, 10.9, 8.4 | -0.1, 0.3, 0.2 |
| Building code, strictest | 3.8, 4.6, 2.7 | 0 | 3.7, 4.5, 2.6 | 0.12, 0.11, 0.06 |
| Drinking water first | 0.4, 1.8, -29.1 | 0 | -3.9, 0.0, -33.0 | 4.3, 1.7, 3.8 |
| Pumping quota at 0.5 | -2,591, -4,770, -5,440 | 0 | -1,548, -3,325, -3,572 | -1,030, -1,426, -1,866 |
| Soil protection | 0.04, 0.03, -0.05 | 0 | 0.0 | 0.0 |
| Water charge, road salt limit, minimum flow 0.2 and 0.4 | exactly 0 | 0 | 0 | 0 |

- **Size of the capital.** `GDP ((K + c) / K) ^ 0.10 - GDP` with `K` = 17,335 and `c` = 27.5 million EUR is 0.0159 % of the output, 67 million EUR a year before the stock wears. In the campaign the levees are worth 61.8 when they are finished in summer 2031, because `K` has grown to 18,200 by then.
- **The minimum flow** also changes nothing in the campaign that orders it (0.4, eight seasons, all printed figures equal). Why was not looked for.
- **Soil protection** is below the threshold effects of the solver: no row appears.

**Chance and weather.** The wells with nine different chances of the economic model on the same three courses: 5.8 to 5.9, 8.1 to 8.3 and 6.9 to 7.1. With twelve courses of the weather: 5.9 to 18.0, mean 11.5. The weather decides, and three courses show the lower half of the range.

**A dry year in the campaign.** The wells were ready for spring 2030. Its four seasons from then gained 48, 35, 25 and 19 million EUR a year (mean 32), outside the twelve courses too. In that spring the wells gave 52,000 m3 more to 6 million m3 of irrigation demand. The rule on lasting losses takes the unserved share of
the irrigation water for all of farming: its gap fell by 0.0010, a tenth of that lasts, 41 million EUR a year. The figure follows from the rule; the rule is the question. In summer 2030 its gap was 4.8 % of GDP with every household and factory served, where the solver of the supply chains lost 0.013 %.

**Time**, Austria, three cores, first course and all three in s, the program before and after the change in turn (`trial_bench`, unit 200):

| Work | Before | After |
|---|---|---|
| Wells | 2.7, 7.7 | 3.0, 8.7 |
| Reservoir | 3.0, 8.3 | 2.9, 8.2 |
| Levees | 3.0, 8.3 | 3.0, 8.7 |
| Treatment plant | 3.9, 11.8 | 3.9, 11.6 |

An earlier round ran beside a compiler and is left out. The added time is below the scatter of the machine. A preview of a law is new and takes 4.0 to 4.7 s for the first course and 11 to 13 s for all, with two of them at once on three cores; on threads and only on request. A normal season runs nothing of it.

**Tests** (`trial_economy_tests.rs`, `effect.rs`): a law without a way into the economy and a work in the years of the record give exactly zero in every figure; levees give the capital formula within 5 % and nothing else; wells in a dry country lower the losses; the save and three further seasons of a campaign that asked for two previews equal those of one that did not.

**Merge gate** (`scripts/gate.sh merge`, no options), commit 5178a7e4 on main 5e881496: exit 0. The campaigns and saves of the Ybbs and of Austria from 1950 and from 2023 equal those of main.
