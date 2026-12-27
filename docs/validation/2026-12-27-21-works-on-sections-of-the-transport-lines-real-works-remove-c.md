# 2026-12-27: Works on sections of the transport lines: real works remove closures, the model does not find the place, failed, not built


Roadmap item 28, phase 3, second try after entry 2026-12-27-13. Can a work on one section of a line have an effect that a record supports, and does the model know which section closes? Protocol, freeze, result and diagnosis:
`docs/research/transport.md`, section 23. The protocol was committed before any closure was joined to a work (f8f9f1a2), the numbers were frozen before the test (03f6b3df), the test ran once.

- **Records.** Norwegian road data bank (NLOD 2.0): 73,920 slides on roads with place, date and closure, 2,999 exposed sections, 248 usable works of 2003 to 2022 that shield a road. Vorarlberg: closures for avalanches by stretch, December 2005 to May 2013 (Brucker 2013, figure 13).
- **Halves.** Norway by groups of sections within 2 km; Vorarlberg by odd (fit) and even road numbers (test).

| Rule | Limit | Result | |
|---|---|---|---|
| A1 closures expected after the works without them | at least 10 | 59.3 | passed |
| A2 fewer closures than without works | 5 % | 1 closure, chance below 0.0001 | passed |
| A3 size of the effect, frozen at 40 % | 18 to 53 closures | 1 | **failed** |
| A4 nothing built, no effect | 0.8 to 1.25 | 1.08 | passed |
| A5 worst tenth of the sections, ten years later | 0.67 to 1.5 | 1.19 | passed |
| A6 closed days a section and year, model over record | 0.5 to 2 | 2.93 | **failed** |
| B1 closures on the even roads, model over record | 0.67 to 1.5 | 0.76 | passed |
| B2 rank correlation over 33 stretches | at least 0.5 | -0.01 | **failed** |
| B3 closures on stretches without one in the record | at most a third | 0.31 | passed |
| B4 stretches with a closure | at least 5 | 21 | passed |
| B5 no work | as on main | no library code changed | passed |

**Verdict: failed. No work enters the build menu; no game code.**

- Real works act: over both halves 26 closures after 248 works against 100.7 expected; tunnels, galleries and new roads 1 against 23, dams, fences and snow bridges 9 against 20. Seen after the test, so no evidence for a rule.
- The model knows the closures of a region, not the place: all stretches of a weather unit close together.
- No work pays through the freight (2 % of 479 sections with a published cost, for a perfect work); with the time of travellers 9 %. The tunnel Hylland to Slaen on the E16 is built with a net benefit of -1,935 million crowns.
- Not tested: whether Norwegian effects hold in Austria, railways, floods.

Needed before another try: the closure database of the state road department of Vorarlberg (road, km, time and cause since 2005), which only the owner can ask for.
