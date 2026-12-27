# 2026-12-27: Ticket prices and fuel prices in the passenger tables

Command: `uv run --project pipeline python -I pipeline/passenger_tables.py study`, then `economy2_passengers experiments|history` (coupling `passengers` on; it is off by default). **No change of the default game.**

The price list of the fuel marks 2011 and 2022 with a footnote sign, and the reader skipped both years. They were filled in between their neighbours, so the peak of 2022 was missing. Both are read now, with a test that no year from 1996 to 2024 is missing.

| Person-km, model | Before | After | Record |
|---|---|---|---|
| Railway 2015 to 2019 | +8.9 % | +8.8 % | +11.6 % |
| Railway 2019 to 2024 | +18.8 % | +19.6 % | +12.8 %, still **failed** |
| Car 2012 to 2017 | +9.3 % | +9.7 % | +10.3 % |
| Car 2017 to 2024 | +3.4 % | +2.6 % | -2.1 %, still **failed** |

New line test N1: 9,270 before, 9,287 after. The path to 2100 and the settled experiments do not change.

The ticket test of 2019 to 2023 compared two autumns, which hold a part of the next year. By whole years the model grows by 17.4 %, not 21.4 % (record 9.0 %). The verdict stays **failed**.
