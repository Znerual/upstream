# 2026-12-26: Run time of the passenger travel depends on the core

Season without closures, budget 1 ms, other work on the machine, program bound to one core: 0.89 to 0.92 ms on a fast core of the Core Ultra 7 265H (before this round 0.90), 1.28 to 1.29 ms on a slow one. With 4 closures 2.9 and 3.7 ms (budget 5), with 40 closures 5.7 and 7.3 ms (20). The 1.2 ms reported before were a slow core.

**Decision.** Budget kept at 1 ms, read on a fast core. A search of ways without a sorted queue was slower and was not taken.
