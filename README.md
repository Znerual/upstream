# Upstream

A turn-based strategy game about drinking water. You lead a real country (first: Austria in
the Danube basin) and keep its people supplied with safe water from rivers, lakes, springs
and groundwater, season by season, from 1950 onward. The weather follows the observed
historic record; your decisions, your neighbours' decisions and global emissions make it
diverge. A scientifically grounded climate, land and hydrology simulation runs underneath a
top-down low-poly map.

Status: design phase and simulation v0. No game front end yet.

## Layout

| Path | Content |
|---|---|
| `docs/design.md` | Current design draft: game loop, mechanics, simulation architecture, data, decisions |
| `docs/research/` | Research reports with sources (models, data, divergence, quality, knowledge tree, runtime, comparable games) |
| `docs/brainstorm/` | Early brainstorm notes |
| `sim/upstream-sim/` | Engine-independent Rust simulation crate |
| `sim/upstream-cli/` | Command-line runner for the simulation |

## Build and test

```sh
cargo test
cargo run -p upstream-cli -- <forcing.csv> <latitude_deg>
```

The forcing CSV has the header `date,precipitation_mm,t_min_c,t_max_c`.
