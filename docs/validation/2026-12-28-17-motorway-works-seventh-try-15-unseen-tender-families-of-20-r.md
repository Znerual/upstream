# 2026-12-28: Motorway works, seventh try: 15 unseen tender families of 20 required, the payer test is not run

Roadmap item 28, phase 3, seventh try after entry 2026-12-28-16. Protocol, freeze and result: `docs/research/transport.md`, section 28. The protocol was committed before any request for an older call (f17416eb), the parser and the scripts were frozen before the count (2f022c34). No limit was changed.

- **Question.** Motorways had met seven of eight rules; the payer rule failed on the number of cases (14 of 14 right, 20 families required). This try tests that rule alone, on calls for tender of 2017 to 2023 from ted.europa.eu that no round had read: at least 20 families, the right buyer in at least 80 %.
- **Count.** 930 calls make 892 families; 663 are dropped because an award or a call of theirs was read before; 229 are unseen, and **15 of them name a motorway**.

| Rule | limit | result |
|---|---|---|
| unseen motorway families | at least 20 | 15: **the test is not run** |
| right payer | at least 80 % | not computed |

**Verdict: not tested. Nothing changes in the game.**

- Title and buyer of the 15 families were not looked at. They stay closed for a later test.
- They are not added to the 14 of the sixth try, whose result is known.
- Next: at least five more unseen families from calls of 2027. The section also fixes how contracts over several years count on the railway in that round.
