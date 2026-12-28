# 2026-12-28: Works on transport sections, fourth try: event registers do not give the place

Roadmap item 28, phase 3, fourth try after entry 2026-12-27-22. Protocol, freeze, result and diagnosis: `docs/research/transport.md`, section 25. The protocol was committed before any test outcome (5469d6b1), the numbers were frozen before the test (6e0d2a0a), each part ran once. No limit was changed.

- **Model.** The exposure of a stretch of line is the number of earlier events there, drawn to the mean of all stretches below mapped avalanche paths or torrent catchments.
- **Split by time.** Austria (event cadastre of the control service) to 2004 against 2005 to 2026; Norway to 2012 against 2014 to 2026; South Tyrol to 2012 against 2013 to 2025. British Columbia only within one message form, on years already seen.

| Rule | Limit | Outcome seen before? | Result | |
|---|---|---|---|---|
| B2 avalanches, Austria 2005 to 2026, 140 stretches and 3 places outside | at least 0.5 | unseen | 0.30 (0.42 without the places outside) | **failed** |
| B3 the same | at most 0.33 | unseen | 0.48 | **failed** |
| B4 the same | at least 5 | unseen | 24 places, 44 events | passed |
| B2 avalanches, Norway 2014 to 2026, 2,705 sections and 1,717 places outside | at least 0.5 | unseen | -0.34 (0.40 without the places outside) | **failed** |
| B3 the same | at most 0.33 | unseen | 0.39 | **failed** |
| B4 the same | at least 5 | unseen | 2,487 places | passed |
| B2 torrents, Austria 2005 to 2026, 693 stretches | at least 0.5 | unseen | 0.22 (0.37 without the places outside) | **failed** |
| B3 the same | at most 0.33 | unseen | 0.34 | **failed** |
| B4 the same | at least 5 | unseen | 179 places, 555 events | passed |
| B2 torrents, South Tyrol 2013 to 2025, 997 stretches | at least 0.5 | unseen | 0.12 (0.26) | **failed** |
| B3 the same | at most 0.33 | unseen | 0.59 | **failed** |
| B4 the same | at least 5 | unseen | 229 places | passed |
| A4 nothing built, British Columbia, messages 2006 to 2018; 2019 to 2025 | 0.8 to 1.25 | **seen** | 1.24; 0.89 | passed |
| A5 worst tenth, the same | 0.67 to 1.5 | **seen** | 1.49 (347 closures, model 233); 1.10 (167, 152) | passed |
| C1 a real work pays, 11 projects | 64 to 94 % | ratios unseen | 9 % (one of 11), median ratio of gain to cost 0.30 | **failed** |
| C2 more often with works than without | more | unseen | 81 % of 21 paths against 63 % of 30 | passed, but see below |
| B5 no work | as on main | | no code of the game is changed | passed |

**Verdict: failed for avalanches, for torrents and for the value. No work enters the build menu; no game code.**

- The Austrian register is uneven in place and time: the stretch with most events before 2005 had none after, and the events by state shift with who reports. With 44 later avalanche events near a line, perfect knowledge would reach a rank correlation of about 0.56.
- In Norway almost half of the later slides fell outside every known section.
- A4 and A5 hold once the two message forms of British Columbia are kept apart. These years were seen, so this repairs a fault and is no new evidence.
- One of 11 real avalanche projects pays by the guideline, houses included; 83 % did in the assessments of 1989 to 2003.
- C2 passes only through a few stretches with dozens of old events; with equal exposure no path pays in either group.

Needed before another try: the closure log of a state road department and benefit-cost sheets of real projects, which only the owner can ask for.
