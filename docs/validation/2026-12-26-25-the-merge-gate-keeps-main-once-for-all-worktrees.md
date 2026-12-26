# 2026-12-26: The merge gate keeps main once for all worktrees

Question: does every worktree build main and play its campaigns again? Logs of the last merge gate of six worktrees, night of 2026-12-26:

| Gate | Build of main | Campaigns of main played | Identity |
|---|---|---|---|
| views, first on `deea654e` | 124 s | all three | 699 s |
| mobility, first on `60a568ed` | 120 s | all three, and a second flood record for its own package | 623 s |
| avalanche, sediment, second on their main | none | none | 301 s, 255 s |
| chains, transport, with further campaigns | none | those of the options only | 416 s, 812 s |

So a second worktree on the same main did not build again. The cost came from the number of mains: 12 merge bases in 13 hours, while
only five builds were kept. Four faults could also give a wrong or a lost entry: a build could be removed while a gate used it,
`UPSTREAM_*` variables of the calling shell reached the kept runs of main, a package that changed during a run was kept under its old
content, and the compiler was not in the key.

New layout (`docs/testing.md`, "The cache of main"), branch `game/test-speed-4`. `strace` of the program on `ybbs-greimpersdorf` shows
that it opens the package, the regions and its flood records, and nothing in the folder it was built in; on `austria` the trace covers
the loading only.

| Case, `scripts/gate.sh warm` on `efba9011` | Result | Time |
|---|---|---|
| Empty cache, cold cargo folder, load 16 to 28 | all made: build 262 s, campaigns 52, 299 and 143 s | 758 s |
| Same main, another worktree | all kept | 1 to 2 s |
| New file times in the package; `UPSTREAM_ECONOMY=off` in the shell | all kept | 1 to 2 s |
| One byte more in the manifest of the Ybbs package | Ybbs played, Austria kept | 52 s |
| `--economy off` | that campaign played, the others kept | 143 s |
| `--start 2020 --seasons 8`, two worktrees at once | played once, the second waited 75 s | 79 s, 77 s |
| `--start 2020 --seasons 9` | played | 93 s |
| A file of a kept campaign damaged | found, played again | 42 s |
| Another compiler setting, two worktrees at once | built once (195 s), the second waited 193 s | stopped after the first campaign |
| Stopped during a campaign | no entry, an unfinished folder in `tmp/` | |

On a copy of the cache a build unused for 8 days was removed, but not while another process held it, and with a limit of 0 GB all but the
build in use.

`scripts/gate.sh merge` of the branch on `efba9011`, everything of main kept, all stages passed (load 13 to 19):

| Run | Whole | Identity |
|---|---|---|
| Sources of the library new in the worktree | 1138 s | 386 s, 129 s of it the flood record of the branch |
| Nothing to compile | 561 s | 232 s |

Before, with the build and the runs of main in the gate, a first run took 1406 s (identity 977 s, load 21, 2026-12-25).

**Limits:** the first run on a new main is no faster in itself; it moves out of the gates only when `warm` runs in main. The branch still
plays its own three campaigns, and makes its own flood record of Austria (100 to 200 s) after every change of the library. The commits
`cb8db177`, `5f5c6a46`, `85450987` and `efba9011` differ in documents only and have a build each, because the key is the commit.
