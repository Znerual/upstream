# 2026-12-16: Camps, governments and coalitions: elections and points before and after

Branch `feature/agenda`, CPU path, Ybbs at Opponitz, `modes_run ... campaign:2100`, seeds 1 to 3, 603 seasons. Before: the state
the branch started from. After: camps, programmes and coalitions on (`modules/society.md`, Camps, governments and coalitions); the
passive run answers nothing, the steady run answers by `politics/auto.rs` (partner whose demands cost least, place in the
government, compromises for its own laws, promised laws in time).

| Run | Points | Elections lost | Seasons in opposition | Mean approval | Junior seasons | Laws repealed / weakened by others |
|---|---|---|---|---|---|---|
| passive 1 | 73.7, after 73.7 | 1, after 1 | 16, after 16 | 68.2, after 74.7 | 0 | 0 / 0 |
| passive 2 | 73.7, after 73.7 | 2, after 2 | 36, after 36 | 68.1, after 70.5 | 0 | 0 / 0 |
| passive 3 | 73.7, after 73.7 | 1, after 1 | 20, after 20 | 68.2, after 72.5 | 0 | 0 / 0 |
| steady 1 | 77.0, after 77.0 | 10, after 4 | 184, after 36 | 55.0, after 62.6 | 32 | 2 / 0 |
| steady 2 | 77.0, after 76.5 | 10, after 4 | 171, after 16 | 51.9, after 64.7 | 56 | 4 / 2 |
| steady 3 | 77.0, after 77.0 | 12, after 4 | 207, after 36 | 51.9, after 62.6 | 32 | 1 / 1 |

**The rule of the election did not change.** With `UPSTREAM_RUNS_SIMPLE=1` the new build gives the same run as before (steady 1: same
years lost, 184 seasons, 77.0 points), and the passive runs lose the same elections with the camps on. The steady
runs lose fewer because approval is higher: other governments repeal the water fund levy, which costs approval, and partners and
governments bring laws that the groups want. Two controls with simple elections, seed 1: without the levy approval 58.4 and
5 elections lost; with the levy, the hygiene law and the irrigation programme 57.4 and 7 lost.

**The pumping quota.** A first version let governments introduce it after a drought. Passive seed 3 then lost 11 elections and seed 2
lost 9: the quota at 0.4 (text: permits cut by 24 %) leaves 26 % of the demand delivered on the Ybbs from 2000 on. The permits
are the demand of the first season times a headroom (`water.rs`, `baseline_permit_m3d`), for every use and not only for groundwater,
so after decades of growth any quota hits the towns. This held for a quota of the player too.
Governments and partners no longer ask for this law. Repaired at the merge: permits now follow the demand before policy, so a
quota cuts the same share in every decade; the numbers of this entry were measured before that and contain no quota.

**Limits.** One small catchment; three seeds; the answers of the script are not those of a person. Scores, grades and targets
in `modes.toml` and `scenarios.toml` were not changed.
