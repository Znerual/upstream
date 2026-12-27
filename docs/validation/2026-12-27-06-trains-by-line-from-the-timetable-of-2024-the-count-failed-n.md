# 2026-12-27: Trains by line from the timetable of 2024: the count failed; no trains to Eisenstadt

Protocol and tables: `docs/research/mobility-model.md`, section 14; protocol committed in `1d85da19` before the count. Coupling `passengers`, off by default: **no change of the default game.**

Question: does a count of every passing train in the timetable of 2024 give better trains by line than the present mix of the counts of 2020 and the trains that stop at both ends?

| Check | Result | |
|---|---|---|
| Z1 within 25 % of the count of 2020 | 20 of 44 lines, 22 needed; median ratio 1.12 | **failed** |
| Z2 train-km | 63 % of the country, 55 to 100 % asked for | passed |
| Z3 at least the trains that stop at both ends | not on two lines at Vienna | **failed** |

**The trains by line stay as they are.** The rule fails around Vienna, where lines share stations and the city railway runs beside them.

The line Wiener Neustadt to Eisenstadt had 25 trains a day in the model and has no direct train in the timetables of 2024, 2026 and 2027. It has left the passenger model. The Koralm railway goes from 9,567 to 9,555 passengers a day; no verdict changes.
