# 2026-12-28: Voter model: frozen test on 25 elections after November 2023, not passed

Page: `docs/modules/politics-voters.md`, sections 15.5 to 15.7. **Not passed: K1 failed. The coupling stays off and the game is unchanged.**

**Question.** Does the voter model frozen at `4ce32ecd` hold on elections that no table of the project contained?

**Order of the work.** Amendment of the source `d4aa06ed`, before any result was collected. Table `cc1ee6dc`, before the run. The test was run once. ParlGov 2026 could not be downloaded by a program, so the results come from the national authorities (`pipeline/politics_test/sources.csv`).

Output of `voters_entry test`, complete:

```
== Test on the elections after 2023-11-04, without Austria
25 elections: model 5.187, last result 5.342, families abroad 5.356, ratio 0.9709
  80 % range: 81.5 % of 130 counted values, 84.0 % of all six camps; 50 % range 56.9 %
    stay away: 20 of 20
    enter: 0 of 3
    vanish: 3 of 6
    stand: 103 of 121
  entries: 3 of 23, expected 3.5, central 95 % 1 to 7; log score 0.3572, plain rate 0.3877
  exits: 6 of 127, expected 3.6, central 95 % 1 to 7; log score 0.1385, plain rate 0.1921
  reported: better in 89.8 % of the samples of 20 countries; right sign 58 of 103
K1 error at most 0.97 of the better naive rule: FAILED
K2 70 to 90 % of the counted values in the range: PASSED
K3 number of entries: PASSED
K4 number of exits: PASSED

== Austria (reported only)
1 elections: model 4.812, last result 5.693, families abroad 4.791, ratio 1.0044
  80 % range: 83.3 % of 6 counted values, 83.3 % of all six camps; 50 % range 33.3 %
    stay away: 0 of 0
    enter: 0 of 0
    vanish: 0 of 0
    stand: 5 of 6
  entries: 0 of 0, expected -0.0, central 95 % 0 to 0; log score NaN, plain rate NaN
  exits: 0 of 6, expected 0.1, central 95 % 0 to 1; log score 0.0167, plain rate 0.0362
  reported: better in 0.0 % of the samples of 1 countries; right sign 4 of 5
NOT JUDGED: needs 20 elections, 15 countries and 80 values
```

**Reading.** The ranges and the chances to enter and vanish hold. The expected shares are 2.9 percent better than the last result, and 3 percent were asked for. The distance to the threshold is far smaller than the uncertainty of 25 elections, but the threshold was fixed in advance and is not moved. The model gets the direction of a camp right in 58 of 103 cases, little more than chance.

**Why** (`voters_diagnosis`, descriptive). Hungary 2026 alone costs 0.07 points of the mean, more than the 0.005 points that were missing: a new party of the same family as the government won, which camps cannot show. The third camp rose by 5.5 points on average, the model gave it 0.9. The camp com goes the wrong way in 13 of 18 cases. The test is also weak: 25 elections drawn from the older sets, where the model has 0.95, pass in 58 to 68 percent of the draws.

**Fourth round.** Protocol `67a2508a` before any fit, then a fit on 614 elections of 36 countries (0.957 of the last result, each country left out). Four kinds of additions were tried and none helps. The chance now keeps the mean of a share. The long runs (K5) stay within the record. Frozen in `regions/common/voters_fourth.toml`, not tested; the test needs 20 elections that the project has not used (section 15.9).
