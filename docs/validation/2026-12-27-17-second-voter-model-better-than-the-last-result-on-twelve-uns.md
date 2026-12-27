# 2026-12-27: Second voter model: better than the last result on twelve unseen countries, range too narrow, not coupled

Page: `docs/modules/politics-voters.md`, sections 11 to 13. **The model beats the last result on unseen countries. Its range is too narrow, so it failed the test as a whole and does not drive the elections of the game.**

**Question.** Can a structural model (who governs, economy, own mean, party families abroad, attention to issues) predict parliamentary elections better than the last result, with a range that can be trusted?

**Data.** ParlGov, development copy of 2023-11-04 (provisional); AMECO; Eurostat; Standard Eurobarometer 63 to 106 (tables by country, open licence). Choice on 381 elections of 22 countries, Austria only to 2012. Test on 12 countries never used in the project (A) and on Belgium, the Netherlands and Sweden, which had only entered a mean of party families (B). Protocol `298bd5fc`, frozen values `be48ee1c`, test run once (`voters_panel test`).

| Check | Model | Last result | Families abroad | Verdict |
|---|---|---|---|---|
| H1 A, 137 elections, mean error of a camp | 4.97 points | 5.23 | 5.34 | passed: 0.950 (limit 0.97) |
| H2 A, better in samples of countries | 99.9 % | | | passed (90 %) |
| H3 A, 80 percent range | 62.3 % | | | **failed** (70 to 90 %) |
| H4 B, 63 elections | 2.80 points | 2.94 | 3.04 | passed |
| H5 B, 80 percent range | 81.6 % | | | passed (70 to 90 %) |
| H6 right sign, moves of 1 point and more | A 56.7 %, B 61.3 % | | | reported |

**Reading.** Governing costs votes, and rising unemployment costs more. Attention to migration, attention to the environment and asylum applications did not help. The range fails because the model has no rule for camps that enter from zero or vanish: 87 of 592 values in A; without them it holds 73.1 %.

**Austria from 2013 (spent, decides nothing).** Nation 4.47 points against 4.59 for the last result, states 4.42 against 4.88, range 59 %.

**Decision.** No coupling. Both models have committed fans for Upper Austria and Tyrol 2027. A third round would need elections since November 2023; the owner decides.
