# Play in opposition: what the player does out of office

Status (2026-12-29): proposal, no code. The questions of section 7 are open. Priority of the owner: accuracy of the simulation first, the game second.
What is built: `docs/modules/politics-voters.md`, section 20; `docs/modules/society.md`, "Opposition".

## 1. Why this matters, and when

There are two games, by the switch `[coupling] elections`:

| | Switch off (the game as shipped) | Switch on (elections by the voter model) |
|---|---|---|
| Who runs works, research and treaties while the player is out of office | the player | the government, unless the player's party holds the water portfolio |
| Seasons in opposition, 18 reference campaigns of 603 seasons | 0 to 72 | 84 to 468, median 335 |
| Laws | motions | proposals on which the parties vote |

The switch stays off until a voter model has passed its test on unseen elections, which cannot be run before about December 2028
(`politics-voters.md`, section 25.7). **While it is off, a player in opposition loses little and lacks nothing.** With it on, a player spends about half of a
campaign without orders to give. So most options below pay only later, and the first question is which of them are worth building now.

## 2. What the player can do today with the switch on

Propose a law (half of the political capital, a vote of the parties by blocks), fight a bill of the government, trade votes, campaign in a group, run an election
campaign in the last four seasons before a vote, accept an offer to join a government. Works, research, treaties and enforcement are closed. The window Politics
shows what the government builds and why.

Three things are missing:

1. **A place to act.** Water is built and measured somewhere; out of office the player has only votes.
2. **Work that adds up.** A motion that fails leaves nothing behind. Ten seasons of opposition are ten separate tries.
3. **A picture of the difference.** The player cannot see what the time in office and the pressure from outside have changed.

## 3. Rules that every option must keep

- The score stays that of the water of the country over the whole run (section 20.5). No option may add points for being in opposition.
- No option changes votes beyond the ceiling of section 16: water policy moves a party by at most 10 percent of its share.
- Nothing touches the voter model or its random numbers.
- Real persons: only what the record states. No invented question, speech or scandal is given to a named person.
- A means whose size has no record is a rule of the game and says so. If it acts on the world beyond that, the classes of `feature-classes.md` apply.

## 4. Options

### (a) Water in the states

Where the player's party heads or shares a state government, the player runs water works and permits in that state, with a share of the budget.

- **For:** it gives a place to act. In Austria much of water law is executed by the governors and district authorities and much of the building is done by municipalities and
  associations (recalled, not read), so it could also make the country more accurate. The nine state elections are simulated already when the switch is on.
- **Against:** the largest piece of work. The budget is one national fund, the map is cut into catchments and not into states, and two administrations (state and federal) would
  order works at once. The heads of the state governments after the record come from the untested model. A player of a new party stands in no state election.
- **Needs before a design:** sources for who decides what (Wasserrechtsgesetz, Umweltförderungsgesetz) and for how the money is divided, and a rule that assigns each unit of the map to a state.

### (b) Motions that build up

A failed proposal leaves a file. Bringing it back within some years costs less capital, and evidence raises its chance: a gauge or a measuring station on the reach in
question, a flood or a shortage since the first try.

- **For:** small. It turns observation (`observe.md`) into a means of opposition, and it works with the switch off as well, for motions.
- **Against:** the size of the effect has no source. It would be a rule of the game with a ceiling, inside the present ceiling of 0.7 for the chance of a block.

### (c) Control of the government

The player may ask for a report on one subject a year: works, debt, enforcement, drinking water quality. The report shows the figures of that subject with their history. If the government misses a
legal duty (treatment where there is none, supply below the safe level), the answer names it and the government takes that work first in the next spring.

- **For:** it fits the parliament of the record (questions, court of audit), explains the simulation to the player, and works through a rule the government already has.
- **Against:** with the switch off the government runs no works, so there is little to control. Figures the player already sees elsewhere must not be hidden to make the report worth having.

### (d) A record of what the player caused

In the debrief: the measures of the water in office and out of it (built), and beside them the laws that came from the player's proposals, how long they stayed in force, and what changed
in their subject. No new simulation; a comparison with a run without them is not claimed.

- **For:** small, no effect on the game, useful with the switch on and off.
- **Against:** "what changed since" is no proof of a cause, and the text must say so.

### (e) Pass the time

A button that plays on until the next event that asks something of the player: a vote, an offer, an election, a disaster.

- **For:** the smallest option. It answers the empty seasons directly.
- **Against:** it admits that they are empty, and it hides what the government does.

## 5. Comparison

| | Accuracy of the country | Play | Useful with the switch off | Agent work (estimate) | Risk |
|---|---|---|---|---|---|
| (a) states | could gain | high | no | several days, after research | budget, map, two administrations |
| (b) motions that build up | none | medium | yes | about a day | a size without a source |
| (c) control | small | medium | no | one to two days | none large |
| (d) record of effects | none | low to medium | yes | under a day | a wrong claim of cause |
| (e) pass the time | none | low | little | under half a day | none |

The estimates rest on the size of comparable work on this module and were not checked by a trial. None of the options would add noticeable time per season, (a) excepted, which was not estimated.

## 6. Recommendation

1. Now: **(d)**, because it is useful in the shipped game, cheap, and touches no rule.
2. When the voter model has passed its test: **(c)** and **(b)** before the switch is turned on, then **(e)** if play still has empty stretches.
3. **(a)** only as a project of its own on how water is governed in Austria, judged by accuracy. It starts with sources and not with code.

If the test of 2028 fails, (a), (c) and (e) lose their purpose, so building them earlier is a bet on that test.

## 7. Questions for the coordinator

1. Build (d) now? Recommended: yes.
2. Wait with (b) and (c) until the voter model has passed? Recommended: yes. (b) would also work now, but nobody has asked for more in the short oppositions of the shipped game.
3. For (b): may evidence raise the chance of a proposal by a rule of the game without a source, inside the present ceiling and marked as such? Recommended: yes, at most 10 points.
4. For (c): may a report make the government take up a missed legal duty, or only show it? Recommended: only a legal duty, and only by order of its own list, without extra money.
5. Is (a) wanted as a research task on who decides and pays for water in Austria, apart from opposition? Recommended: yes, at low priority, because it may improve the simulation whoever governs.
6. Should a player be able to skip opposition altogether by (e)? Recommended: decide after a played campaign with (b) and (c).
