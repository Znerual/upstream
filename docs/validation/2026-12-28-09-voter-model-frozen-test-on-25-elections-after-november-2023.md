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
