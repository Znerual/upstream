# 2026-12-25: Passenger travel in Rust, and the cause of the high Koralm figure

Module `economy2/passengers/`, off by default (`couplings.passengers`). Method: `docs/research/mobility-model.md`, sections 4 to 7. Command: `cargo run --release -p upstream-game --example economy2_passengers -- experiments TRANSPORT`.

| | Record | Prototype | Rust | Outcome |
|---|---|---|---|---|
| Base year, car / railway / other, bn person-km | 86.3 / 13.0 / 11.3 | the same | 86.8 / 12.8 / 11.5 | reproduced |
| Arlberg 2024, trips of the matrix | | -15.9 % | -16.0 % | reproduced |
| Arlberg 2024, all counted persons (within 10 points) | -17.9 points | | -9.5 % | passed, half of the record |
| Car person-km 2012 to 2016 (half to twice) | +8.5 % | +12.6 % | +10.6 % | passed |
| Railway person-km 2019 to 2023 (half to twice) | +9.0 % | +11.2 % | +12.2 % | passed |
| Koralm, settled (5,000 to 14,000) | 7,000, later 10,000 | 16,900 | 16,169 | **failed** |
| Koralm after the repair | | | 11,207; first season 7,067 | **no test**: the repair was made with the result known |

**Cause of the Koralm failure.** (1) The base year held 922 daily railway trips between Wolfsberg and Graz, a pair with a railway way of 276 minutes; the new line multiplied them by eight. Of all railway trips between nodes 3 % are of this kind. They now count as other public transport, and a first railway takes its share from its cost. (2) The delay of the reaction also held back the choice of the way.
No constant was set by the Koralm figure; the limit of the first repair changes the result by less than 0.2 % between two and four times the car time.

**Campaign from 1995 to 2036 with the coupling on** (example `passenger_run`; 164 seasons, simulated economy reached). Car person-km 1996 to 2015 +14 % (Eurostat +24 %), railway 2005 to 2024 +37 % (Eurostat +78 %): the game grows about half as fast as the record. This was compared without a protocol. In 2029 to 2036 a year has 16 to 32 broken and 19 to 42 buckled rails, up to 0.7 M hours lost by closures and 6 to 24 MEUR of lost time in all.

**Save and switch.** Merge gate on main 5748c3b6: with the coupling off all campaigns equal main; with it on the campaign from 2023 reaches six seasons of the simulated economy and the resumed run equals the uninterrupted one.

**Run time of a season** (release, machine under load): median 1.2 ms without closures (budget 1 ms: **slightly over**), 3.5 ms with 4 closures (5 ms), 6.9 ms with 40 closures (20 ms).

**Decision.** The coupling stays off. Effects of new lines stay marked as uncertain until another new line with counts before and after has been tested.
