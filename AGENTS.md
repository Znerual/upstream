# Upstream

Strategy game about drinking water with a scientific climate and hydrology simulation.
Read `README.md` for the layout and `docs/design.md` for the current design and the decisions
taken so far.

## Rules

- The simulation crate (`sim/upstream-sim`) stays engine-independent: no rendering, no
  game-engine types, no global state. The Godot 4 front end (`frontend/`, `sim/upstream-godot`) only adapts it.
- After any merge or change that touches `sim/` or `frontend/`, run `frontend/check.sh` (build, import,
  parse check, smoke tests, game start). It must report no failure before a commit. In GDScript, create the
  extension classes with `Native.make("<Class>")` (`frontend/scripts/native.gd`), never by name.
- The player's text is English in the code and the tables, and every text has a German entry in `frontend/lang/de/*.po`:
  run `frontend/tools/language.py update` after a new text and translate it (`docs/modules/language.md`, terms in
  `docs/glossary-de.md`).
- Implement models from published equations. Cite the source (paper, equation number) in the
  module documentation. Do not copy code from GPL, AGPL or non-commercial models
  (TUWmodel, PCR-GLOBWB, CWatM, LPJmL, JULES); reading their papers is fine.
- Licence policy: no GPL or non-commercial code or data inside the game. Such tools and data
  may be used only in the offline pipeline, and their outputs only where their terms allow.
- Every model module has tests for mass conservation and non-negative stores, plus at least
  one check against a published reference value.
- Units: mm and mm per day for water depths and fluxes, degrees C, days. State units in doc
  comments.
- Checks come in two tiers (`docs/testing.md`): run `scripts/gate.sh fast` while working on a change and before a commit;
  merge main, then run `scripts/gate.sh merge` before a merge into main (format, clippy, all Rust tests with the slow tier,
  pipeline checks, every step of `frontend/check.sh`, save identity against main; `--changed-results` when results change
  on purpose). Do not build main yourself for the save comparison: the script keeps campaigns by content for all worktrees; measure with `scripts/campaign_cache.sh`.
  Mark long tests `#[ignore = "slow tier"]`. When `target/` grows, delete `target/debug/incremental` instead of running
  `cargo clean`.
- Builds: incremental compilation stays on (do not set `CARGO_INCREMENTAL=0` outside `scripts/release.sh`). The build folders
  of the checkout and all worktrees are limited by `scripts/target-guard.sh` (limits at its head), installed as a user timer
  with `scripts/install-target-guard.sh`. Each worktree keeps its own `target/`: a shared compiler cache (sccache) was
  measured on 2026-12-23 and saves nothing here, because the workspace crates dominate the build.
- Python: `scripts/check_pipeline.sh` (also run by `frontend/check.sh`) must pass before a commit that touches
  `pipeline/`: `uvx ruff@0.17.6 check pipeline` with zero findings (default rules of the pinned version; fix the code,
  a per-line `# noqa: <code> - <reason>` only with a reason, no file- or project-wide ignores) and the unit tests
  (`uv run --project pipeline --with pytest python -m pytest -q pipeline`).
- Anything that changes simulation results lives in Rust with tests (terrain analysis,
  aggregation, bias correction, models). Python only downloads data and converts formats;
  run it through `uv`.
- Keep the code region-independent so new regions and countries need only data and
  configuration: no region names, coordinates, CRS codes, dataset class names, gauge IDs or
  calibrated values in Rust code. Region specifics live in `regions/<region>/` (tables such
  as lithology-to-karst shares, configuration) and in the processed data; code takes them
  as inputs. Per-cell quantities that vary in space (latitude, elevation, lithology) come
  from rasters, not from one constant per run.
- Research claims in `docs/research/` rest mostly on search summaries. Check a number
  against its primary source before it becomes a game constant.
- Raw and processed data stay out of git (`data/raw/`, `data/processed/`).
- Validation results go into their own file in `docs/validation/` (one file per entry, named
  `YYYY-MM-DD-NN-slug.md`, first line `# YYYY-MM-DD: title`). Start one with
  `uv run --project pipeline python -I pipeline/validation_index.py --new "title"`, which also
  rewrites the index `docs/validation.md`; never edit the index by hand. `frontend/check.sh`
  fails when the index is stale.
