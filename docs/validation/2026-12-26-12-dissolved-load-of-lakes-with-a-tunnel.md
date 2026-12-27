# 2026-12-26: Dissolved load of lakes with a tunnel

The lake boxes of the water quality had the same gap as the sediment (entry 2026-12-26-10): the outflow of the lake was that of the river and the intakes, without the water of a tunnel. Solids, nitrogen and phosphorus of that water stayed in the lake. Reaches without a lake had it right.

Campaign 2023 to winter 2029/30 (save of the gate), main 12e29f6f against the branch, content of the lake over its volume:

| | Median of the other lakes | Unit 1026 | Unit 797 | Unit 991 |
|---|---:|---:|---:|---:|
| Dissolved solids, mg/l | 116 | 255 to 196 | 1,260 to 184 | 170 to 38 |
| Nitrogen, mg/l | 1.6 | 0.11 to 0.08 | 1.9 to 0.45 | 0.68 to 0.09 |
| Phosphorus, mg/l | 0.014 | 0.0029 to 0.0025 | 0.0076 to 0.0028 | 0.0107 to 0.0020 |

The test `a_tunnel_takes_the_solids_of_the_lake_water` gives 21,958 against 431 mg/l without the repair and the same value with it. GDP differs by 3e-7, the outflow of the units by at most 2e-5.

**Limit.** The load leaves the model with the tunnel, as that of an intake does; the water arrives clean at the other end. For a reach that receives a tunnel the concentrations are therefore too low. The campaign to 2100 of the entry 2026-12-26-10 was run without this repair.
