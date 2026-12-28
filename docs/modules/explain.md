# Explanations: causes, water balance, advisors, guided tour

Four features help the player understand the country. All of them show numbers of the simulation of that season and
respect the fog of knowledge: what no station measures and no model of the player estimates is named as unknown, with
what would measure it.

| Path | Content |
|---|---|
| `sim/upstream-sim/src/water_balance.rs` | Water ledger per unit (`UnitWater`, `UnitLedger`) and the balance of any set of units (`AreaBalance`) |
| `sim/upstream-godot/src/explain/` | `record.rs` (what a season leaves behind), `normals.rs` (usual seasons), `fog.rs` (what may be known, and from where), `causes.rs`, `balance.rs`, `advisors.rs`, `mod.rs` (state and texts), `tests.rs` |
| `sim/upstream-godot/src/explain_api.rs` | GDScript face on `UpstreamActions`: `explain_cause`, `explain_roots`, `explain_balance`, `advisors_said`, `advisors_council`, `advisors_enabled`, `set_advisors_enabled` |
| `regions/common/explain.toml` | Every text of the causes and the water balance |
| `regions/common/advisors.toml` | The five advisors, their rules and sentences |
| `frontend/scripts/explain.gd`, `explain_words.gd` | Page Why of the right dock; names of places; opens what a text points to |
| `frontend/scripts/water_balance.gd`, `sankey.gd` | Window Water balance and the flow diagram |
| `frontend/scripts/advisors.gd` | Section of the season report |
| `frontend/scripts/tutorial.gd` | Guided tour |
| `frontend/scripts/explain_checks.gd` | Check in the real game (`frontend/check.sh`) |

## 1. Water ledger

For a set of units `S`, in m3:

```text
storage change = rain + snowfall - evapotranspiration - evaporation
               + inflow from abroad + river inflow from outside S - river outflow of S
               + groundwater in - groundwater out + tunnels in - tunnels out
               - withdrawals + return flows + water added by data
```

The basin writes the terms of every unit and day while the game runs; this changes no result. The ledger closes for every
set of units, because a flow between two units enters both with the same number. The tests require less than 1e-6 mm per
season for single units, catchments and the whole basin, with groundwater, reservoirs, glaciers and water use.

"Water added by data" is the first filling of a recorded dam and the ice that is put back while the glacier geometry is
held at its survey year. Return flows count when they arrive, one day after their decision.

The campaign keeps the ledgers of the last four seasons, and of the last one also the claims, shortages and flow peaks.

## 2. What is usual

The run over the record that gives the flood statistics also adds up the ledgers of its seasons. The mean of each of the
four seasons over the reference period (`[normal]` in `regions/common/actions.toml`, 1961 to 1990) is the usual season.

This run has **no water use** and the land, lakes and dams of the start year. A difference to it therefore has three parts:
the weather, what the country takes from its waters, and what was built since. The pages say "Usual flow, without
water use". The diagram leaves "usual" out where it says nothing: for water use, and for stores that usually give back
over a year what they took.

The means are kept in `cache/season_normals.bin` beside `flood_record.bin`, under the same key. **Every package needs
`export_flood_cache` again after a change of the library sources**, as before; without the file the game runs the record
once and keeps the result in the user cache.

## 3. Chain of causes

A page has an id (`shortage:12`, `flow:12`); the trail of the player is a list of ids.

| Id | Question | Parts |
|---|---|---|
| `approval` | why the approval moved | contributions of the turn, points |
| `shortage`, `shortage:u` | who went short, and at which source | missing water, m3 |
| `river:u`, `reservoir:u`, `wells:u`, `spring:u` | what the source gave, and to whom | m3 |
| `flow:u` | why the river carries more or less than usual | terms of the water balance above `u`, m3/s |
| `use:u` | who takes water above `u` | withdrawals, m3 |
| `rain:u`, `snow:u`, `evap:u`, `ground:u`, `warming:u` | one term of that balance | |
| `disease`, `disease:u` | where people fall sick | |
| `flood`, `flood:u` | which places were flooded | |
| `loss`, `loss:c` | what floods, shortages and outages cost the economy, and why industry and state `c` lost output (only with the economic model, `docs/modules/economy.md`, section 5) | million EUR |
| `transport` | closed and slow roads, railways and river sections of the season with their days and cost, the costliest slow lines with speed and capacity, and the rules that acted with their kind of evidence from `transport.toml` (`Page.evidence`; "provisional" where the source of the value says so) (`docs/research/transport.md`, sections 13 and 20); slow lines alone give the page, but no question of the season; says that the simulation draws them; every line leads to the map layer "Transport" (target `transport:<link>`) | million EUR, days |
| `travel` | why people travelled more or less than in the same season a year before: people and jobs, income, prices, trains offered, new lines and other times, by car, railway and other public transport, with the kind of evidence of its rule from `passengers.toml` and the two tests that failed. It starts no chain of the season; the tab "Travel this season" leads to it. Absent in the first year and without the coupling `passengers` | million person-km |
| `ticket` | what the national ticket does, from its price to the fares that the railways lose, and what is known about each step: holders passed the test on the price rises of 2025 and 2026, the effect on travel is not proven and stands as a range, the test on railway travel from 2019 to 2024 failed; below the lowest recorded price of the national ticket (885 EUR of 2020) it says that no Austrian evidence stands behind it. Without the travel of persons (as shipped) it holds the price, the holders and what they pay, and says why nothing stands there about travel. The part "Flat-rate tickets" of the tab "Travel this season" leads to it, and it leads to the law (`law:transport`). Absent without `[tickets] enabled` and without a valid ticket | million person-km, million EUR |
| `state_tickets` | what the tickets of the states do: their holders, the largest first, the failed test on Vorarlberg, the open one on Vienna 2026, and the effect on travel that the record of Vienna does not prove. The part "Tickets of the states" leads to it. Without the travel of persons it holds the holders alone. Absent without a model of these tickets and without a law in force | thousand people |
| `ticket_history` | why the game does not simulate what the recorded tickets change: the four failed tests of the last round. The part "Tickets of the record" of the tab "Travel this season" leads to it. Absent in a game that runs the tickets with the travel of persons | |
| `avalanche` | a season with danger level 4 of the snow model (`avalanche.md`): the day with most regions at it, and their new snow; says that it is simulated and without effect in the game; every region leads to the map layer "Avalanche danger" (target `danger:<region>:<day>`) | mm |
| `outage`, `outage:n` | what set a large power cut off, and why load stayed without supply (`outage.md`) | missing electricity |
| `outage_where:n`, `outage_who:n`, `outage_water:n`, `outage_start:n` | how it came back by state, who bore the damage, whose water failed, which plants started | electricity, damage |

The parts of `flow:u` are the differences of all other terms of the closed balance, so they add up to the difference of
the flow (tested for every catchment). The player sees the known terms; the rest of the measured difference stands as
"What remains" with the station or research that would tell more. Disease has no such split in the simulation: the page
lists conditions and does not call them causes.

Each number carries its source: measured, estimate, model (the operational hydrological model, a research node), records
(books of the administration) or not known. Snow has no station in the game, so only the model gives it.

Entry points: "Why?" under a story of the season report, in the Supply window for each unit and in the Budget window.

## 4. Water balance

More, Water balance. Scope: country, catchment above a place, one unit; season or the last four seasons; mm or m3. Water
use has a second picture at its own scale, because it is a small part of the water of most catchments.

With the hydrological model all terms are drawn. Two inner streams are not in the ledger and follow from the balance of
their box: net recharge (groundwater) and runoff (land). The balance of the rivers then closes exactly when the ledger
does. Its remainder is the residual; the window states it when it exceeds rounding.

Without the model only measured terms are drawn. With rain and outflow measured, their difference is one hatched stream
"evaporation and stores together". Without a rain or river gauge there is no picture, only the list of what to measure.

## 5. Advisors

Facts `fell_drought`, `fell_outbreak` and `fell_rivers` name a law that another government repealed or weakened in the last
five years (`Campaign::fell_against`, `Campaign::fell`); they fade from 1 to 0. The pages of shortage, disease and flood
name such a law in their text, unless the player has passed it again.

A hydrologist, a mayor, a farmers' spokesperson, a finance minister and an environmental advocate. A rule compares facts
with numbers; a fact exists only when the player may know it, so a rule on an unmeasured quantity stays silent. The test
`advice_never_uses_the_hidden_state` checks that the facts on river, rain and groundwater are absent without a station or the
model, and present with them.

Unasked, the most urgent rule above the threshold speaks, and with it the most urgent rule on the same topic by somebody
with another stance: at most two voices per season. A rule that has spoken is silent for six seasons. "Ask all five
advisors" in the season report shows all of them and the switch. The thresholds are game design, not results.

## 6. Guided tour

22 steps in five parts: the screen (figures, tools, map, docks), a season with its report and the question why, find and
fix (a search for regions, wells, the preview, the order), knowledge and laws, and what to look out for. It runs on every
map with player actions. A card at the top of the map explains one thing. Where there is something to do, the task
stands in a box of its own and the card goes on when the player has done it. A pen frame marks the part of the screen and
an arrow leads to it. No step blocks the interface; each step and the tour can be skipped, and Back returns.

The introduction offers the tour ("Show me around"). The start screen offers it as its first card once
(`user://settings.cfg`, section `tutorial`). Later it is in the tray Menu, where it runs on the present map. Steps and
texts are the table `STEPS`. The tour ends in the first goals (`docs/modules/analysis.md`, section 3).

## 7. Saves and texts

Saved with the campaign: the four ledgers, what the advisors said, when each rule spoke, and their switch. Saved with the
interface: the trail, the choices of the diagram and the step of the tour. All fields have defaults. A save from before
this module loads; it has no explanation until the next season is played.

The German text is in `frontend/lang/de` (`docs/modules/language.md`). Its sources here: `explain.toml`, `advisors.toml`, and the constants `TEXTS` (and `STEPS`, `TOUR_*`) at the head of the
scripts. The simulation writes a place as `<u12>`; `explain_words.gd` puts the name in.

## 8. Limits

- The usual flow has no water use. In a catchment with large withdrawals the river is therefore "below usual" every season;
  the page then names the withdrawals as a part.
- The effect of warming on evaporation and snow is the model's estimate and needs the hydrological model.
- Seasons of a year are the last four, not a hydrological year.
