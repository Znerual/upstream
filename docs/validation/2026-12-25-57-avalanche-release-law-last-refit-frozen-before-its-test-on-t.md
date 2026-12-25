# 2026-12-25: Avalanche release law: last refit, frozen before its test on the canton of Bern

Command: `uv run --project pipeline python -I pipeline/avalanche_bern.py [file]` (the test, not run yet). Protocol, criteria and frozen files: `docs/research/avalanche.md`, section 18; committed in 05e5555, before any data of the cadastre were in a working copy. No change of the game.

**Question.** Does the return period of the three-day snowfall sum repair the release law, and how can that be tested fairly?

| Item | Result |
|---|---|
| Refit on the 50 Austrian development winters, loss of the left-out winters | 5302.6 with the new feature, 5313.6 without: small gain |
| Rank correlation of the left-out winters | 0.74 against 0.73 |
| Test on the event cadastre of the canton of Bern, 75 winters | **not made**: the server does not answer, the file is missing |
| Test on records already seen | not made, on purpose |
| Chance that a right law passes criteria 1 and 2 (invented records) | 26 to 39 %; wrongly rejected 4 to 6 % |
| Chance that a record that only follows the three-day sum passes | 0 % |

**Check of the script.** Unit tests on invented records: changed frozen files are refused, unclear columns stop the test, and the verdict falls as passed, not passed or undecided with the record.

**Decision.** No pass is claimed. The model stays switched off. Until the test, the proposal is snowfall for the date of closures, avalanche paths for the exposed links, and the layered model for the display of the danger level only (`docs/modules/avalanche.md`, section 0).
