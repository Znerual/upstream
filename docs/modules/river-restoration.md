# River restoration

Code: `sim/upstream-sim/src/ecology/restoration.rs` (what a work changes in the surveyed pressures),
`sim/upstream-godot/src/actions/restoration.rs` (order, limits, price, growth, approval, the status to expect); rules and sources in
`[restoration]` of `regions/common/landscape.toml`, project `river_restoration` in `regions/common/projects.toml`; build tool
"River restoration" in `frontend/scripts/flood_tool.gd`. The measurement is the validation entry "River levers: what limits the
rivers, restoration, and the reference script".

## 1. Why

The combined pressure index (`ecology.md`, section 1) weighs straightened, built and built-up banks, but no decision of the player
changed them. The breakdown of the limiting elements (`UPSTREAM_RUNS_REACHES=1` of `modes_run`) shows what holds the rivers back:

| Share of the river length, without decisions to 2000 | Opponitz | Greimpersdorf | Austria (to 1991) |
|---|---:|---:|---:|
| good, held by the diked floodplain alone | 47.5 % | 19.2 % | 3.8 % |
| good, held by the pressure index (with or without the floodplain) | 15.8 % | 24.8 % | |
| moderate, held by the pressure index alone | 36.7 % | 53.2 % | 35.2 % |
| moderate, held by water temperature or nutrients | 0 | 0 | 27.1 % |

Fish passes and laws lift the index of many reaches from good to high, but the diked floodplain then keeps the class at good:
the existing levers moved little because they were never used together.

## 2. Model

A work restores `km` of the river of a unit. In open country it is the widening of the concept report: a bed half as wide again to three times as
wide, no bank protection, gravel bars and side arms. In a town it is structure (groynes, dead wood, stones) inside the old
profile.

- **Altered length** `A`: river length times the sum (at most 1) of the straightened share, the share with built banks and bed (classes 3 and 4
  of the regional survey) and the built-up share of the corridor. The sum ignores overlaps, so it is an upper bound.
- **Restorable length**: `0.77 * (1 - impounded share) * A`. The concept for the lower Ybbs finds no room on 2.3 of 20.3 km and on 4.2
  of 7.5 km in the next section.
- **Effect**: with `c = response_share * km / A`, the straightened length, the length of the classes 3 and 4 and, by a third
  (`town_bank_share`), the built-up corridor fall by the share `c`. Classes 3 and 4 move to class 2. Reaches above a weir and piped
  reaches (class 5) stay.
- **Land given back**: the hectares of the widened bed and of the reconnected floodplain and the width of the buffer strips, as a share of
  the surveyed corridor (100 m on both sides), take the same share times `response_share` off its fields.
- **Response**: `response_share` is 0.56, shown to the player as the range 0.46 to 0.67. It is derived, not measured: fish answered
  in 11 of 24 German sections (Haase et al. 2013), and about a third of the projects of a meta-analysis had no or a negative effect
  (Kail et al. 2015).
- **Delay**: a straight line over six years from the end of the works (`age_seasons` of the project), times the condition. On the Lippe
  the number of fish species and the abundance stabilised after 5 to 7 years (Hoeckendorff et al. 2017). The share of the reconnected floodplain in
  the floodplain element follows the same line since this change; before, it counted at once.

The weights and limits of the index and of the classes are unchanged.

| Quantity | Value | Source and status |
|---|---|---|
| Price, open country | 0.85 to 1.70 million EUR per km by fish region | means of the middle measure type, BMLRT 2021, tables 7 and 8; verified, wide spread |
| Price, town | 0.33 to 0.93 million EUR per km | means of the small type, same tables; verified |
| Land, open country | 3 ha/km, 6 ha/km on middle and large rivers | same report, sections 6.1 to 6.3; verified for the case rivers, price includes it |
| Upkeep | 0.75 % of the price a year | 0.5 % widened, 1 % structures (BMLFUW, Massnahmenkatalog Hydromorphologie); verified |
| Build time | 8 seasons | estimate, as the floodplain works |
| Lifetime, decay | 100 years, 0.2 % a season without upkeep | estimates, as the floodplain works |
| Approval per percent of the altered river restored | environment +0.10, rural +0.04, farmers -0.05 | game design |

The full texts of Haase, Kail, Hoeckendorff and Schmutz (2016) were not read: the values come from abstracts, highlights or search
records, as the comments of the table say.

## 3. In the game

- **Order**: `Action::RiverRestoration { unit, km, units }`, kind `river_restoration`, parameter `km` (0: all that is left). Refused
  without a survey, below 0.5 km (unless less is left), and above the restorable length left.
- **Quote**: the length in open country and in towns, the land, the delay, the status of the main river to expect, and the approval. The status
  to expect ("outlook") compares the reach with everything built or ordered before and after the order, both grown in, and names two classes
  where the range of the response gives two. It adds the share of rivers with such pressures that miss good status. The quotes of fish
  passes, floodplains and buffer strips name it too.
- **Preview**: as for the fish passes, the ensemble of the water model shows no change, because the model has no effect of the bed on
  floods or groundwater (order a floodplain for that). The quote carries the expected effect and its range.
- **Inspector** (Ecology view): the row "Restoration" gives the restored and restorable length and how far the animals have followed. The pressures, the two
  likeliest classes and the chance to miss good now read the survey as the season was scored, with the laws and works; before, they
  read the survey without them.
- **Season report**: the brief on reaches that changed their class covers the works. The approval cause is "rivers restored".
- **Save and removal**: the effect follows from the project (age, condition), so a save holds nothing new. A removed work loses its effect
  at the next season; the status follows over the four seasons of its average.

## 4. What has no lever, and why

- **Still water above weirs**: 85 % of the length of the significant impoundments in Austria belongs to hydropower (NGP 2021 layers),
  on the Ybbs all but one. To remove them means to end water rights, which the game has no process for.
- **Diversions that keep the residual flow**: the index weighs them even when the law is met; the river stays diverted.
- **The town itself** and built-up land upstream: only the banks can change.
- **Piped reaches** are left out; the survey does not say what lies above them.

The floodplain element counts every reach with a restorable strip as diked, also forested headwater brooks. This favours reconnection on
brooks and is left as it was (`ecology.md`).

## 5. Tests

`ecology/restoration.rs`: limits, effect, land, growth. `actions/restoration_tests.rs`: price and refusals, the status follows over years
and falls back after the removal, a save keeps the work. `frontend/scripts/landscape_checks.gd`: an order through the budget into the unit
facts.
