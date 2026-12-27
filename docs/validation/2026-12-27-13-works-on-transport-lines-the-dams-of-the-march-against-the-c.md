# 2026-12-27: Works on transport lines: the dams of the March against the closures of the Northern Railway, failed, not built

Roadmap item 28, phase 3. Can a building action (gallery, raised line, second route) have an effect on closures that a record supports? Projects, sources and the five rules of the test:
`docs/research/transport.md`, section 22, committed before any code and before the simulated floods of the line were read.

- **Record.** Of twelve real projects one has closures before and after on a line and hazard of the model: the dams of the March and Thaya (2006 to 2013, EUR 122 to 130 million), Northern Railway. Closed
  from 21 July 1997 (end not known) and for about eight weeks in April and May 2006; none known since.
- **Program.** `cargo run --release -p upstream-game --example economy2_transport -- works PACKAGE PACKAGE_TRANSPORT`, 1,000 seeds, protection 30 years without and 100 years with the work. Package of
  2026-12-26. Log: `data/logs/transport-works/test-1.txt`.

| Rule | Limit | Result | |
|---|---|---|---|
| R1 closures 1997 to 2012 | 1997 and 2006, at most 2 others | 2002, 2006, 2010 | **failed** |
| R2 days a year | 1.75 to 7 | 2.51, a third of it from 2002 | passed |
| R3 with the work, 2013 to 2023 | none | none | passed |
| R4 without the work, 2013 to 2023 | at least one | 2013 | passed, wrong river |
| R5 no work | as on main | no library code changed, same output of the record tool | passed |

**Verdict: failed. No work enters the build menu; no game code.**

- 1997 was a flood of about ten years on the March (rank 8 or 9 of 74); the old dams were weaker than any level of the model.
- 2002 and 2013 are the Danube in Vienna (12,849 and 13,282 m3/s), which the line also meets. The March had no large flood after 2012, so the quiet years say nothing about the dams.
- A line has one protection level and closes as a whole. Pass Lueg, the only unbuilt project on a line of the model (EUR 531 million), would remove no closure.
- All closures of the country cost about EUR 4 million a year in the freight; the dams would cost 6.4 million a year over 30 years at 3 %, Pass Lueg 27 million.

Needed before another try: closures by section with a protection level by river, and a closure log of the railway or the state roads by place and cause.
