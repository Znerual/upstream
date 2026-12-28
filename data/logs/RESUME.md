# Resume: game/irrigation-supply-4 (fourth round of the irrigation)
Evidence note 674fbacc (docs/research/irrigation-record.md, sections 13 to 15), choices on offline runs 1751ed19 (section 15.1). The machine crashed on 2026-12-28 at about 14:00; nothing tracked was lost,
the scratch in /tmp (baseline binaries, old saves of rounds 2 and 3) was. Code of all repairs is written; not built or tested before the crash.
Next: cargo test (upstream-sim, upstream-godot), packages (Austria: loads, irrigation, supply, display; then the three catchments), fit `reserve` of [supply.small] on Upper Austria 2018 only,
criteria (data/logs/irrigation4/crit.py, crit3.py on examples/irrigation_trace), scripts/campaign_cache.sh set references and scenarios, old saves, play time, austria-5km, record section 16, validation entry, gate.
Limits since the crash: 2 processes, 3 threads and 6 GB each; load below 24 before heavy runs; commit before long runs.
