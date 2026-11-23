# Upstream

Strategy game about drinking water with a scientific climate and hydrology simulation.
Read `README.md` for the layout and `docs/design.md` for the current design and the decisions
taken so far.

## Rules

- The simulation crate (`sim/upstream-sim`) stays engine-independent: no rendering, no
  game-engine types, no global state. The front end (Godot with godot-rust) comes later.
- Implement models from published equations. Cite the source (paper, equation number) in the
  module documentation. Do not copy code from GPL, AGPL or non-commercial models
  (TUWmodel, PCR-GLOBWB, CWatM, LPJmL, JULES); reading their papers is fine.
- Licence policy: no GPL or non-commercial code or data inside the game. Such tools and data
  may be used only in the offline pipeline, and their outputs only where their terms allow.
- Every model module has tests for mass conservation and non-negative stores, plus at least
  one check against a published reference value.
- Units: mm and mm per day for water depths and fluxes, degrees C, days. State units in doc
  comments.
- Run `cargo fmt`, `cargo clippy --all-targets` and `cargo test` before committing.
- Python is for the offline data pipeline only; run it through `uv`.
- Research claims in `docs/research/` rest mostly on search summaries. Check a number
  against its primary source before it becomes a game constant.
- Raw and processed data stay out of git (`data/raw/`, `data/processed/`).
