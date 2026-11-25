# 2026-11-25: Reproducible setup: fresh clone

Branch `infra/reproducible-setup` (`docs/reproduce.md`). A clone of https://github.com/Znerual/upstream (main at
f604781) into a scratch folder, with this branch fetched on top, run through `scripts/setup.sh` on the quick path and
through the first catchment steps, without the large downloads.

**Toolchains.** `scripts/setup.sh --list` without `--install` named the missing Godot 4.7.2 and its download; `--install`
fetched it (78 MB, GitHub release `4.7.2-stable`) into `.tools/godot-4.7.2/`; cargo and uv were present.

**Quick path.** `CARGO_BUILD_JOBS=4 UPSTREAM_DATA_CACHE=<main checkout>/data scripts/setup.sh --install --quick`: release
build of the command line and the game library 2 min 7 s plus 35 s (4 jobs), cache links, committed parameters, then
`frontend/check.sh`. Two failures in the first run, both fixed:

| What broke | Cause | Fix |
|---|---|---|
| `check.sh` step `import`: `res://assets/theme/upstream.tres:352 - Parse Error: [ext_resource] referenced non-existent resource at: res://assets/fonts/Kalam-Bold.ttf` | the first `godot --import` of a clone parses the theme before it has imported the fonts; a second import is clean | `check.sh` builds the import cache once without checking its messages when `frontend/.godot/imported/` is missing, then runs the checked import |
| `check.sh` step `package`: inputs `data/processed/ybbs-opponitz/dem.tif`, `population/zones.*`, `sites/industry-candidates.csv` missing | the quick path linked only `data/raw` | the cache step links every entry of `data/processed` to the cache as well (read only; the parameter step never writes through a link) |

Second run: all 14 steps of `check.sh` ok (build, validation index, import, parse, theme, charts, theme checks, package,
smoke of both packages, borders, loading, climate smoke, headless game start). `git status` of the clone stayed clean:
the data links are ignored (`.gitignore` now ignores `data/raw`, `data/processed`, `data/export` also as links, and the
step markers).

**Pipeline from the clone.** With `data/raw` linked to the cache and an empty local `data/processed`:
`build_region.py regions/austria/catchments/ybbs-opponitz.toml --steps gauges,terrain,lithology,hydrogeology,network`
ran in 1 min 31 s (the BEV terrain tiles streamed from the server); the 23 units of `units-200/units.csv` are byte-identical
with those of the main checkout.

**Fetcher.** `pipeline/raw_fetch.py --groups game,country` into an empty scratch folder: all 17 fetch sources downloaded
(2.5 GB in 61 s), unpacked and given a SOURCE.txt; one URL of the manifest was wrong (the JRC `datapackage.json` lives in
`data/`) and was corrected; the Bavarian GENESIS table is reported as the one hand step. `--check` against the main
checkout's `data/raw`: every one of its 62 folders is in the manifest.

**Not tested here:** the full downloads (about 60 GB; the Copernicus CDS needs the account of section 4 of the guide) and
the hours of the catchment and country steps; they run the same commands as the existing builds.

Pipeline lint: ruff (0.8.6) reported 16 findings (unused imports and variables, lambda assignments, an ambiguous name);
all fixed, `ruff check pipeline` clean; the pipeline unit tests pass.
