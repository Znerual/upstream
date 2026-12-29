# 2026-12-28: Tickets, ninth round: holders pass four unseen passes and are on, no law for the travel

Protocol in `2dbe5cd8` before any fit and never amended; freeze in `f5e2fdda`; then the outcomes of the holders were read once. Assistants gathered the new cases into sealed files. Method, cases and limits: `docs/research/klimaticket.md`, section 20. Programs and data: `data/logs/ticket-travel-9` (not in the repository).

| Test | Limit | Result | Power: true law, wrong laws pass |
|---|---|---|---|
| T2 travel depends on the place as predicted, 23 towns | slope 0.5 to 1.5 | **open**, not read | 6 %; 6 and 6 % |
| T1 level, T3 range of the travel | within 0.15; 65 % of the cases | not read | 96 and 89 % for a true law |
| **H-holder**, passes that people pay themselves, 4 cases | mean error within 0.15 | **passed**, +0.001 [-0.05, 0.21] | 91 %; 3 and 6 % |
| H-school, H-employer | the same | **open**, one case each | |

- **Travel.** On 44 known cases neither trips a head nor the size of the town, the two properties known for new towns, predicts how much free rides bring. The best form gives +35 to +40 % everywhere, while American towns gained about a third and most of the French ones doubled. By the protocol the travel ends there, and the 23 towns stay sealed for a later law. Of 17 properties looked at, only the fare paid before helps (+0.12 in `ln trips` for one standard deviation, 37 American cases).
- **Holders.** Lisbon +30.5 % (predicted +24.2), Porto +42.1 (+49.0), Reutlingen +258 (+185), Budapest +10.8 (+18.3). Four cuts of city and regional passes; no national ticket and no rise among them.

**On since this entry:** `holders.enabled` in `regions/common/passengers.toml`. The national ticket and those of the nine states are laws with their recorded prices; the player can change a price or repeal a ticket, but not pass one before its record. The game reports holders and what they pay. It has no travel and no fares lost. The game has no budget of the federation or a state that could pay, so a ticket does not move the approval of any group (`approval = false` in the ten laws). `passengers`, `tickets.enabled` and `state_tickets.enabled` stay off. The national ticket now answers to a cut with the tested spread 0.601 instead of 2.99, also in the model that is off.

**Known tests of the travel, run again with this spread** (`economy2_passengers history|tickets`, record of round 5):

| Test | Result | |
|---|---|---|
| R1 | railway 2025 against 2024: 12.5 to 12.7 bn person-km, +1.8 % in round 5 with the same rules (record +0.9) | passed |
| R2 | railway 2015 to 2019 +8.7 % (record 9.5), 2008 to 2015 +13.2 % (16.8) | passed |
| R3 | railway 2019 to 2023 +6.6 % [+3.5, +11.0]; to 2024 +12.6 % [+9.9, +16.9] | passed |
| **R4** | the ticket at its price of 2024 against none: **+9.4 %** of the railway, at most +8.0 allowed; +7.5 % with the old spread | **failed** |
| R6 | T2c (the effect must not depend on the calendar) fails as since round 5; T1a to T1d, T2a, T2b, T2d, T2e pass. S3 to S9 were not run again | failed as before |

R4 fails because the test keeps the price of 2024 (885 EUR) until 2030 while the recorded price rises to 1,061. Against the record that is a cut by 17 %, and the new spread lets more people buy. By the protocol R4 is a condition for the travel, which is off anyway, and none for the holders. It is one more reason against the travel, and it warns that the response of the national ticket to a cut is carried over from cities and regions.

**Tickets on against off** (`modes_run`, one build, one frozen copy of the package; the two region tables differ only in `holders.enabled`):

| Runs | Result |
|---|---|
| Scenarios floods, dry-years and drought-2003, passive and steady, seed 1 (six pairs) | the same output: points, approval, debt, damage, targets met |
| Campaigns to 2100, passive and steady, seeds 1 to 3 (six pairs) | the same output |

Play time in the campaigns: 3.02 s a season with the tickets and 3.07 s without, on a busy machine and without its NVIDIA driver, so not comparable with other entries. The campaigns ran on the program of `96f7164e`. The machine crashed during the first attempt; all twelve were played again from the start, after a scenario of before the crash had given the same bytes.

Two side effects were found by such pairs and removed before. The tickets raised the approval by up to 1.8 points (dry-years) for free, and the water fund paid staff for every ticket in force. A first batch showed a difference in flood damage (6,118 against 5,625 million EUR in floods, passive); the package was rewritten while it ran, and on the frozen copy the difference is gone. References and scenario targets were not changed. Old saves get the ten laws at the recorded price with their next season (test `the_tickets_join_an_older_save_and_wait_for_their_record`).
