# 2026-12-26: Hours lost by travellers, and the line of the season report

The season report tells of lost time only when it is large. The limit comes from one campaign without decisions: Austria from 2023, 60 seasons, seed 1, coupling `passengers` on. Branch `game/passenger-views-1`.

| Million hours lost by closed, slow and broken lines | Seasons of 60 |
|---|---|
| below 1 | 42 |
| 1 to 3 | 15 |
| 3 and more | 3 (winters 2024, 2033 and 2037; most 5.7) |

The limit is 3 million hours (`LEAST_HOURS_M`). In the largest eight seasons, all winters, slow lines cause 95 to 99 % of the loss. Dense roads cost 23 to 30 million hours in every season and are not in this sum.

**Goods trains without a path:** none in the 60 seasons, so the line of the tab on them did not appear.

**Openings:** the Koralm railway opens in winter 2025/26 with one story for its two lines.

**Run time** in the game (release, other work on the machine): `economy_travel_lines` 1.5 to 2.3 ms, `economy_travel_change` 1.4 to 2.6 ms, each at most once a season and only for an open view.

**Limits:** one seed. Another seed or a warmer path gives other winters.
