# 2026-12-25: Newspaper stories on closed transport links

A season of the simulated years whose closed roads, railways and Danube sections cost the economy at least EUR 5 M gives a story on the front page (`docs/modules/events.md`, "Closed transport links"). No rule, score or default changed.

**Threshold.** Campaigns on the package of Austria from 1950 to 2100, no decisions, `modes_run` with `UPSTREAM_RUNS_NEWS=1`. The economy is simulated from winter 2028 on, 291 seasons. Seasons with at least this loss through closed links:

| Loss, million EUR | Seed 1 | Seed 2 | Seed 3 | A decade, seed 1 |
|---:|---:|---:|---:|---:|
| 2 | 44 | 46 | 39 | 6.0 |
| 3 | 33 | 33 | 29 | 4.5 |
| **5** | **23** | **23** | **16** | **3.2** |
| 8 | 15 | 14 | 12 | 2.1 |
| 10 | 12 | 8 | 10 | 1.6 |
| Largest | 80 | 84 | 67 | |

A closure that goes on is told once, in its first season. That leaves out 5, 4 and 4 of these seasons, all of them directly after a season with a story, so 18, 19 and 12 stories are printed: 2.5, 2.6 and 1.6 in ten years.

**Without the simulated news.** The front pages come from `actions/news.rs`. The simulated news (`news.md`) are one source of its stories and stay off; the closures are another and need the transport links only.

**Saves.** `scripts/gate.sh merge` without `--changed-results`: the campaigns of the save identity are those of main 588b89d byte for byte, because they end before the simulated years. A later campaign with a costly closure has one more id on a front page and is otherwise the same. The tests cover the threshold, the years of the record, the archive, a closure that goes on, and the id read back (`save_tests.rs`, `transport_news.rs`).

**Preview of a work.** `preview_checks.gd` now asserts the note that chance closes roads and railways in the courses of the preview. The game of the check does not reach the years in which the lost output is shown, so the check hands the panel such a year; it asks for the note with transport links and for its absence without them, in both languages.

**Limits.** The cost in the story is that of the season in which it stands; for a long closure most of it can fall in the next season (winter 2076, seed 1: 65 after 29 million EUR). The threshold is a fixed amount, while the economy grows by 90 % from 2028 to 2100.

## Second round: relative threshold, and the end of a closure

The threshold is now a share of the output of the season, set to EUR 5 M of the 105,000 M of a season of 2028. A closure that goes on is told again when its new season costs at least twice what was told, and when the line is open again, then with the cost of its seasons together. The same three campaigns, with the same economy in every season:

| | Seed 1 | Seed 2 | Seed 3 |
|---|---:|---:|---:|
| Seasons above the threshold | 18 | 16 | 13 |
| Stories "closed" | 15 | 13 | 10 |
| Stories "still closed" | 0 | 0 | 0 |
| Stories "open again" | 5 | 8 | 6 |
| Front pages with one of them | 19 | 20 | 15 |
| Stories "closed" in ten years | 2.1 | 1.8 | 1.4 |

The costly second seasons, such as winter 2076 of seed 1 with EUR 65 M after 29 M, are now part of the story "open again". This replaces the two limits above on the cost of the next season and on the fixed amount. A test covers the threshold in a larger economy, the factor of two, the sum at the end, and a line that no story told of.
