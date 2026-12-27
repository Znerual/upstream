# 2026-12-25: Transport links in Rust: agreement with the prototype, closures 1961 to 2023, run time

Command: `cargo run --release -p upstream-game --example economy2_transport -- loads|draws|time|closures ...` (arguments in the file). Tables: `pipeline/transport_download.py`, `pipeline/transport_tables.py`, `upstream-cli transport build`. Method and all results: `docs/research/transport.md`, section 12.

**Question.** Does the Rust code (`sim/upstream-game/src/economy2/transport/`) give the tonnes and detours of the prototype of entry 2026-12-25-31, and does it meet the time budget of a season (0 ms without closures, about 10 ms with, 35 ms at worst with the solver)?

**Set-up.** Same inputs, same random numbers for the comparison, no parameter fitted again. The game does not use the code yet: no package has the tables and no season calls it.

**Results.**

| Test | Prototype or budget | Rust | Outcome |
|---|---|---|---|
| Tonnes on every link at home, no closure and four closures, same random numbers | within 1 % | largest deviation below 0.01 % | met, after four corrections of the prototype |
| Tauern road, Mt (record 15.8, held out) | 11.2 (0.71) | 10.9 (0.69) | **just outside 30 %** after the corrections |
| Felbertauern, Mt (record 0.85, held out) | 2.2 | 1.7 | still **failed**, twice the record |
| Reschen, Mt (record 0.62, held out) | 2.4 | 2.3 | still **failed**, four times the record |
| 38 lorry counts, own random numbers, 30 draws | median ratio 1.02, 76 % within 30 % | 0.95, 76 % | as good |
| Danube at home, million tkm (held out) | record 1,187 | 1,319 | 11 % too many |
| Arlberg railway closed by snow, a year | 0.67 times, 1.9 days | 0.67 times, 2.0 days | same |
| Floods, closures per link and year | 0.020 | 0.020 | same |
| Cost of a closure with 30 draws against 4,000, 90 % of the links | 14.3 % with independent numbers | 5.4 % with a Latin hypercube | 30 draws taken |
| Routing in a season with closures: median, 95 %, longest of about 5,000 | 10 ms, 35 ms at worst | 2.1, 10.0, 16.0 ms | met; the solver of the losses is not included |

**Reading.** The prototype had three errors: a road without a cost (Pustertal), distances over a road that the model closes to lorries, and railway tonnes at places without a railway. Its closure cost for the Felbertauern in 2013 (EUR 4.8 M) was too high for that reason; it is EUR 2.5 M now, against 0.76 to 1.41 M in the record, still too much. The chance that a debris flow hits a line rests on one event (June 2013, five known hits on 282 km), and the durations after floods and debris flows are estimates.

**Decision.** Parts 1 and 2 can merge without an effect on the game. The limits of entry 2026-12-25-31 stay: corridors only, no tonnes on small passes shown as facts, no claim that a given storm closes a given line.
