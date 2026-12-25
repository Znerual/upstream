# 2026-12-25: Passenger base year from records and four natural experiments

Offline study, nothing in the game changed. Protocol and numbers: `docs/research/mobility-model.md`; the protocol was committed (1b345d08) before the comparison. Scripts in `data/logs/mobility/base/` (not versioned): `base.py`, `change.py`, `check2.py`, `exper.py`.

**Base year 2024** between 59 nodes, two markets, three modes: state and national totals met by construction (car 86.3, railway 13.0 bn person-km of residents). 86 % of the commuters between municipalities are recorded flows; other trips are filled by rules.

| Held-out level | Required | Result | Outcome |
|---|---|---|---|
| Light vehicles at the stations, 63 links | median ratio 0.7 to 1.3; half of the links within 30 % | 0.73; 27 % | median passed, spread **failed** |
| Over the limit of Vienna, car | within 25 % | 271,000 against 463,278 (record: working day) | **failed** |
| Over the limit of Vienna, public transport | within 25 % | 119,000 against 141,317 | passed |

| Natural experiment | Required | Record | Model | Outcome |
|---|---|---|---|---|
| Arlberg road tunnel closed 2024 (not seen before) | right sign, within 10 points | -17.9 points | -15.9 % | passed |
| Fall of the fuel price 2012 to 2016, car person-km (not seen before) | half to twice, right order | +8.5 % | +12.6 % | passed |
| Klimaticket, railway person-km 2019 to 2023 (seen before) | half to twice | +9.0 % | +11.2 % | passed |
| Koralm line, passengers a day (seen before) | 5,000 to 14,000 | about 7,000, later 10,000 | 16,900 | **failed** |

No constant was fitted to an experiment or changed after it.

**Decision.** The model carries changes, with constants from the literature. The matrix does not carry the load of single links: the game takes the count of a station where there is one. Effects of new lines are shown as uncertain.
