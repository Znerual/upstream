# Tickets: what they should do in play

Status (2026-12-28): decided 2026-12-28 by the coordinator on the owner's mandate: option (c), section 8. Built, with the holders of the ninth round. Record: `docs/research/klimaticket.md`
(section 20: the ninth round). Classes A, B and C: `feature-classes.md`.

## 1. Link to water

The link between tickets and drinking water is weak, and this decides the priority. Three paths exist in principle:

- Emissions: fewer car trips would lower the emissions of a small country. The world climate of the game does not notice this.
- Money: the player runs the water administration, and the budget of the game is the water fund (decision of 2026-12-21, `docs/modules/society.md`, "Budget scope"). Tickets are paid by the federation and the states, from other purses.
- Approval: a cheap ticket could please voters, but no tested link exists, and the player does not grant the ticket.

A ticket therefore belongs to the picture of the country and not to the core of the game. Every option below that costs more than a few
days of work should rank behind work on water. The recommendation in section 7 follows from this.

## 2. What is known

| Part | State | Class |
|---|---|---|
| Prices and dates of the national and the nine state tickets | record (`klimaticket.md`, section 4.4) | B |
| Number of holders after a change of the price | passed on unseen cases in the ninth round: Lisbon +30.5 against +24.2 % recorded, Porto +42.1 against +49.0, Reutlingen +258 against +185, Budapest +10.8 against +18.3 | A for cuts of city and regional passes, confirmed (entry 2026-12-28-18) |
| The same for a rise of the price | the rise of the national ticket of August 2025, foretold by an older version: -9.0 % recorded against -10.4 % (section 11.5, inside a wide limit) | A, with one event |
| The same for a cut of the national ticket | no case. At a price 30 % lower the law gives 2.3 times the holders | untested |
| Travel by railway and road caused by a ticket | failed or open in rounds 3 to 9; the test of the ninth round has a power of 6 % | not A |
| Cost to the public | recorded (section 3) | B |

On the branch, the switch `holders.enabled` offers the ten tickets as laws with recorded prices from their recorded start on. They cost
the water fund nothing and do not change travel. Groups may like or dislike the law when it is made, but the ticket in force moves no
approval, because no purse of the game pays for it.

## 3. Who pays: recorded figures

Payments of the federal transport budget (UG 41), million EUR. Source: Austrian Parliament, Budgetdienst, "UG 41-Mobilität", analysis of
the budgets 2025 and 2026, pages 15 and 21
(<https://www.parlament.gv.at/dokument/budgetdienst/untergliederungsanalysen/BD-UG-41-Mobilitaet-Budgets-2025-und-2026.pdf>, read on 2026-12-28).
The paper states no open licence, so single figures are quoted with the source and no table of it is shipped.

| Line | 2024, provisional outturn | 2025, draft budget | 2026, draft budget |
|---|---|---|---|
| All payments of UG 41 | 5,357 | 6,029 | 6,592 |
| Transport service contracts | 1,112 | 1,288 | 1,566 |
| Climate tickets | 627 | 780 | 815 |
| of these, national ticket | 413 | 560 | 590 |
| of these, transfers to the states for regional tickets | 214 | 220 | 225 |
| Receipts from the sale of the national ticket | 260 | 286 | 339 |

The federation's net cost of both kinds was 367 million EUR in 2024 (627 less 260), 6.9 % of the payments of UG 41; the paper gives 494 for
2025 and 477 for 2026. The transfers are divided among the states by population (page 21).

The Court of Audit (report 2025/38, as used in `klimaticket.md`) gives other figures for the national ticket in 2024: an expense of 426
million EUR, of which 244.05 paid by holders and 181.95 by the federation. The two sources do not agree; they may differ in the
accounting basis, which was not checked. The Budgetdienst was chosen (section 8), and the text names the difference.

What each state adds from its own budget: to be compiled, from the accounts of the states (Rechnungsabschlüsse). A yearly figure by
state was not found.

Who decides: the National Council votes the federal budget; the ministry in charge of transport sets the terms of the national ticket; each state, with its
transport association, sets its regional ticket. The compensation of the operators rests on the KlimaticketG and on contracts. The water
administration decides none of this.

## 4. Option (a): the federal and state budgets as payers

A report "Transport budget" beside the water fund, never mixed with it.

- **The player sees** the recorded lines of section 3, the holders of each ticket, the receipts, and the net cost of the federation. State contributions appear only once they are compiled.
- **The player decides** nothing new in office. In the variant with laws, the ten recorded tickets and their price can be changed, and the report shows what this costs the federation. The cost is information and not a limit.
- **What acts:** holders on receipts and cost. Nothing reaches the water fund, approval or travel.
- **Classes:** record B; holders A for a cut, pending. After 2026 the lines need a rule: compensation per holder kept at its last recorded real value. That is an assumption from one case, so it is shown as a projection and not used as class C. The compensation caused by a changed price cannot be simulated, because it depends on the travel.
- **Smallest honest version:** three lines, namely payments for the national ticket, receipts, and transfers to the states. A full UG 41 is not needed for them.
- **Risk:** a budget that the player can see but not use invites the question why it is there. A whole state budget was rejected on 2026-12-21, because it would dwarf every water decision.

## 5. Option (b): the effect on travel as a range

Cases from rounds 3 to 9:

| Case | Effect | Place in `klimaticket.md` | Comparable with a paid national pass? |
|---|---|---|---|
| Austria, national ticket, 2023 | railway travel +4.1 % (interval -8.9 to +18.2) | section 11.1 | yes |
| Austria, the same, 2024 | -0.8 % (-9.3 to +15.8) | section 11.1 | same case |
| Austria, two synthetic controls (Wallimann 2024) | +3.3 (not significant) and +6.8 points | section 5.3 | same case |
| Austria, survey of holders | 3 to 6 % of railway travel | section 14.1 | same case |
| Germany 2023, Deutschlandticket | railway trips over 30 km +30 to +34 %; surveys disagree on how much is new (4 to 15 % of the trips with the ticket) | section 14.1 | partly: much lower price, monthly |
| Vienna 2012, yearly pass 365 EUR | passengers +1.4 % (-2.4 to +5.6) | section 13.1 | partly: one city |
| Tallinn 2013, free rides for residents | passengers +5.8 % | section 18.4 | no |
| Free rides in the USA, 21 unseen events | mean +28 %; 15 of 21 gained | section 19.9 | no |
| Free rides in France: Aubagne, Vitré, Châteauroux, Gap | +116, +131, +109, +3 % | section 19.9 | no |

Free rides for everybody are not a price of a yearly pass, and section 19.9 says that none of these cases measures holders of a pass. They
must not widen the range for the ticket.

For a paid pass this leaves three independent places: Austria, Germany and Vienna. The proposed rule asks for at least five, so **the range cannot act
under that rule**. It can be shown: "In Austria the ticket changed railway travel by an amount between about -9 and +18 %; the best
estimates lie between -1 and +7 %." If the owner wants it to act nevertheless, the honest range for railway travel is 0 to +18 %, the
upper end of the Austrian interval, without a negative effect.

- **The player would see** more passengers on the railway and slightly fewer on the road after a ticket starts, with the mark "Untested range".
- **What would act:** railway travel by the drawn value. For the road, the model of the project gives -0.4 % car travel and +1.3 % other public transport (section 11.2), and the survey says that 22 % of the holders' trips were made by car before. Both are single sources.
- **Transport module:** the coupling `passengers` is off, and it would have to run. Its cost is 0.9 ms a season, 1.3 ms with the ticket; previews play up to 24 seasons more.
- **Emissions:** the game has emissions of the whole economy but none of passenger travel. A new small rule would be needed, to change a figure that does not change the climate of the game.

## 6. Option (c): record and history only

- **The player sees** each ticket at its recorded date, with price, holders where they are recorded, and the recorded cost to the federation. The view says that its effect on travel is not known well enough to simulate.
- **The player decides** the ticket laws of the ninth round if holders are switched on, otherwise nothing.
- **What acts:** nothing outside the ticket view. Classes: B, and A for holders, pending.

## 7. Comparison and recommendation

| | (a) Payers | (b) Travel as a range | (c) Record |
|---|---|---|---|
| Realism gained | the true payer is visible | small effect, uncertain sign | full for the past |
| Risk of a false statement | low to 2026, medium after | high | low |
| Link to water | none | very weak | none |
| Agent work | half a day to one day; more if state accounts are compiled | one to two days | under half a day |
| Play-time cost | under 0.1 ms a season (estimate) | 1.3 ms a season, and the previews | none |

Recommended: (c), with the holders of the ninth round if its final report confirms them, and the three recorded payment lines of (a) as
text in the ticket view. Option (b) stays closed until the data of `klimaticket.md`, section 19.10, are obtained. No further round on tickets before
open work on water is done.

## 8. Decisions

The owner left the questions of this document to the coordinator, with one priority: accuracy of the simulation first, the game second.
Each answer below was decided 2026-12-28 by the coordinator on the owner's mandate.

1. **Option (c), record and history only**, with the payment lines of the federation as text. The link to water is weak, and the effect on travel is not proven.
2. **The holders law stays** if the final report of the ninth round confirms it, with the note that a cut of the national ticket is untested.
3. **The Budgetdienst of the parliament is the source** of the payment lines, because it covers both kinds of ticket and the years 2025 and 2026. The text names the difference to the Court of Audit.
4. **The travel effect is a sentence with its interval** and does not act.
5. **A ticket changes no approval.** No tested link exists, and the player does not pay for it.
6. **No data requests are sent.**

The ninth round confirmed the holders on four unseen passes (validation 2026-12-28-18), so their laws stay on; the view says that no national ticket was among the tested cases.

Built in the part "Tickets of the record" of the tab "Travel this season": the mark "From the record", and from 2026 on the sentence on travel with its interval, the payments of the
federation and the difference to the Court of Audit.

## 9. What would be built first

| Step | Agent work | Play-time cost |
|---|---|---|
| Payment lines 2024 to 2026 as sourced text in the ticket view, German text | under half a day | none |
| Sentence on the travel effect with its interval | with the step above | none |
| Merge of the holders law after its final report | gate and review only | to be taken from that report |
