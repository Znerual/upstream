# 2026-12-26: Commits of main with the same sources share one entry of the gate cache

Two costs of the merge gate were left after entry 2026-12-26-25: every commit of main had a build and campaigns of its own, also when only
documents had changed, and one test took most of the slow tier. Branch `game/test-speed-5`, proofs of 2026-12-27.

**Cache of main.** The key of a build is now the names, modes and contents of the files of the commit without `docs/` and the `*.md` files
of the top folder (`docs/testing.md`, "The cache of main"). `cb8db177`, `5f5c6a46`, `85450987` and `efba9011`, which had a build each,
have one key; so have `63ff02e9` and `576350ea`. Checked with real commits in a clone and a private cache, starting from `aaa673ea`:

| Commit on top of it, `scripts/gate.sh warm` | Result |
|---|---|
| none, empty cache | all made: build 263 s, campaigns 39, 196 and 105 s; 605 s in all |
| `docs/` (two files changed, one new), `README.md`, `CREDITS.md` | hit: program and three campaigns kept, 2 s |
| one byte in `sim/upstream-sim/src/lib.rs` | miss |
| that byte taken back in a further commit | hit, 1 s |
| one byte in `regions/common/actions.toml`, `frontend/project.godot`, `pipeline/validation_index.py`, `scripts/region_switches.py` | miss, each of the four |
| mode of a file in `regions/`; `frontend/README.md` | miss, both |

The misses were stopped when the build compiled the crates of the game. The gate of `a16a229e`, which names an entry by its commit and builds
from the whole commit, ran in the same cache: it listed the new entry, left it whole and made its own. Its program, its regions and the
last states of its three campaigns are equal byte by byte to those of the new entry, which was built without `docs/`. In its first run the
campaign of Austria from 1950 failed, at the time when the Austria package of main, to which the clone was linked, was written again; the
log of that run was not kept, but the content of the package differs before and after, and a gate refuses a campaign during which it changes.
The next run passed.

**Bound on the sediment** (`no_unit_turns_to_mud_in_a_campaign`). About 200 of its 215 s went into the flood record of 80 years at loading. The
record gives the flood statistics and the usual water, which do not reach the sediment. With a record of 1 year the season means of all 1,216
units in the four seasons are the same bit for bit, and the test takes 21 to 28 s. With the repair of the diverted sediment (`ccfcba40`)
reverted this version fails in the first season, unit 599 with 18,539 mg/l against the bound of 10,000, the figure of entry 2026-12-26-10; with
the repair back it passes, highest value 741 mg/l.

**Limits:** a commit that touches only `frontend/`, `pipeline/` or `scripts/` still builds main again, although the campaigns read none of
them. Entries made before this change are not reused, so the first run after the merge builds main once more. Neither the old nor the new
length of the sediment test sees a growth over decades; that needs the long campaign of entry 2026-12-26-10.
