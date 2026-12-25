# 2026-12-25: A rounding residue of the irrigation demand is no shortage: seed 1 campaigns before and after

`SeasonSummary::shortage_frac` divided the delivered by the requested water of a sector. In some autumns without irrigation the daily sums leave 1.6e-13 to 7.4e-12 m3 of demand, nothing of it is delivered, and farming counted as completely dry. Now a demand of up to a part in 10^12 of all water requested, at least a millilitre (`summary::rounding_m3`), counts as none.

**The limit separates cleanly.** In four campaigns of 603 seasons the smallest real irrigation demand of a season was 9 m3, and every small one was delivered; the largest residue was 7.4e-12 m3. The limit lies near 1e-4 m3 for Austria.

**Seed 1, Austria, 1950 to 2100, before and after.** Transport links on where the economic model runs.

| Campaign | Autumns with a residue | Output of the season, after against before | Approval in the season, before / after | Points to 2100 |
|---|---|---|---|---|
| Model on, passive | 1957, 2087 | +3.7 %, +0.7 % | 36 / 53, 64 / 68 | 48.5 / 48.5 |
| Model on, `steady` | 2059 | +0.7 % | 53 / 57 | 58.9 / 58.9 |
| Model refused, passive | 1957, 2040, 2084, 2089 | +3.7 %, +4.4 %, +4.4 %, +4.4 % | 36 / 53, 51 / 69, 51 / 69, 50 / 68 | 48.5 / 48.5 |

The false loss of output faded below 0.05 % within two years. The autumn of a residue depends on the course of the campaign, so any small change could move it. Elections lost, seasons by role and the laws are the same before and after in all three.

**Saves without the economic model change too.** The value does not only feed the economic model: it is also the output gap of a shortage and its lasting loss (`economy.rs`, `links.rs`), a driver of approval (`groups.rs`) and an urgency of the political agenda. A campaign is the same byte for byte up to its first residue and differs after it. The runs of the save check meet none (Greimpersdorf 560 + 30 seasons, Austria 12 + 4) and equal those of main with the model on and refused.

**Test.** `a_rounding_residue_is_no_shortage` (`summary.rs`) fails without the limit; a demand of one cubic metre that stays dry is still a shortage.
