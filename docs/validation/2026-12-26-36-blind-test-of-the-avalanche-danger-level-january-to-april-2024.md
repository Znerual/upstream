# 2026-12-26: Blind test of the avalanche danger level, January to April 2024: undecided, candidate for the northern rim refuted

Command: `uv run --project pipeline python -I pipeline/avalanche_blind.py weather`, then `test`, at commit 97bec787, run once. Protocol, frozen files, all tables: `docs/research/avalanche.md`, section 24. No change of the game.

**Weather used.** The verdict belongs to the package before the correction of the temperatures (2026-12-26-11), as the protocol fixes the model at its commit. It was the copy in main (`data/backup-before-forcing-fix-2026-12-26/export-austria`), not a rebuild. All checks of the script pass without a difference: December 2023 in 446 units, the 8,540 frozen levels of November and December 2023, the frozen law on 25,480 region days. What the correction changes was written down before the test (ae375a61).

15,893 region days with a rating; 81 of them at level 4 in the bulletins, none in Upper and Lower Austria.

| Law of section 22 against the law before | Before | Law of section 22 | Allowed | Result |
|---|---|---|---|---|
| Same level | 54.9 % | 54.9 % | 0.5 points lower | met |
| False alarms at level 4 | 75 % | 69 % | not more | not judged, fewer than 100 days |
| Days at level 4 found | 33 % | 30 % | 3 points fewer | not judged; 3.7 points fewer, it would have failed |
| Regions kept at 4 when the bulletin leaves it | 47 % | 15 % | at least 3 points fewer | met |
| **Verdict** | | | | **undecided** |

| Candidate for the northern rim against the law of section 22 | Law | Candidate | Allowed | Result |
|---|---|---|---|---|
| Rim: distance of level 4 from the bulletins | 0.2 points | 0.3 points | a third smaller | not judged, no excess |
| the same in the samples | | 0 % | 90 % | not judged |
| Rim: days at level 4 found | | | 80 % | not judged, there were none |
| All regions: same level | 54.9 % | 52.8 % | 0.5 points lower | **failed** |
| Styria: same level | 54.8 % | 50.8 % | 1 point lower | **failed** |
| All regions: days at level 4 found | 30 % | 32 % | 3 points fewer | not judged |
| **Verdict** | | | | **not confirmed** |

**On the corrected weather** (second run, for information): the same verdicts, criterion by criterion; same level 54.6 before, 54.7 % with the law, 52.5 % with the candidate.

**Reading.** The faster fall after a storm holds on data never seen. The small gain in the same level (0.3 points, 2026-12-26-01) does not. Level 4 has the right frequency, but 24 of 81 days are found. Seen afterwards and not part of the protocol: level 3 on 25 against 15 % of the region days.

**Decision.** The present law stays, by the protocol. The winter 2023/24 is spent as a test.
