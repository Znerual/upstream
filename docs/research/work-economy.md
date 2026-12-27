# The effect of a planned work on the economy

Item 26 of `docs/design.md`. Measurements: validation entry 2026-12-27-11. Tool: `cargo run --release -p upstream-godot --example work_economy`.

## 1. What existed

Since 2026-12-25 the preview "with and without the work" (`docs/modules/actions.md`) plays four seasons of the whole game twice, the economic model included, and shows lost output and output. That is the second run of the season.
Missing were the largest way of a work into the output (section 2, public water capital), the reason of a difference, laws, and the seasons of the construction.

## 2. How a work or a law reaches the economy

| Way | Rule | Size, Austria 2029 |
|---|---|---|
| Public water capital | what is built joins the stock `K`; potential output `x (K / K_2028) ^ 0.10` (`[water_capital]`, estimated) | 2.4 million EUR a year for every million EUR built |
| Missing water in the season | the solver closes industries by the unserved share of their sector (`economy.md`, section 5) | 0.02 to 0.1 million EUR a year for wells of 20,000 m3 a day |
| Lasting loss of a shortage | a tenth of the national shortage gap above 0.1 % of GDP, fades in two years (`[capital_loss]`) | up to 41 million EUR a year after a dry spring for the same wells |
| Flood damage | lost output of the season, and destroyed capital until it is rebuilt | nothing in seasons without a flood at the place |
| Electricity | plants change the price index, which acts on firms and prices; the demand is not changed | not measured |
| Employment | follows the output of the industries with elasticity 0.17; the capital does not act on it | 1 to 3 jobs for the same wells |
| Construction spending | **no way**: the model has no demand from the water fund | see section 6 |
| Water charge | **no way**: it moves the fund only | exactly 0 |

The output of the game is a product of factors. The difference of two runs is therefore split without a remainder by the logarithmic mean (LMDI-I, additive; Ang 2005): the part of a factor is `(G1 - G0) / ln(G1 / G0) x ln(f1 / f0)` (`economy2/effect.rs`).
The parts are `capital`, `season` (losses of the season), `aftermath` (lasting losses) and `other`. No further run is needed.

## 3. Why the difference is not noise

- Both runs start from the same copy and get the same weather. Every stream of random numbers starts anew at the first day of every season, from the same number in both. A draw more in one run cannot move the seasons after it.
- The streams are those of the preview, not of the campaign: the preview does not show the luck of the campaign and does not use it up.
- Two campaigns that differ by a work alone agree in everything the work does not touch.
- What remains is a threshold in the solver: a slightly larger economy can move the losses of a season by up to 0.2 million EUR a year, although the work has nothing to do with them. The panel shows one digit; a part `season` of 0.2 or less can be nothing but this.

## 4. How many runs

The chance of the economic model (cycle, crises, firms) moves the difference by 1 to 2 %, because it is in both runs. The weather moves it by far more. More seeds of the economy therefore tell nothing; more courses of the weather would.
Three courses stay, at 6 to 9 s after the first on three cores: each further one costs about 3 s. The price is known: for the wells three courses give 5.8 to 8.2 million EUR a year, twelve give 5.9 to 18.0 (mean 11.5). The range in brackets is one of three possible courses, not a forecast, and too narrow
for whatever depends on dry seasons. What does not depend on the weather, the capital, is right to a few percent with one course.

## 5. Time

The four seasons were played before; the split and the capital are arithmetic on their results. A preview of a law is new: it costs what one of a work costs, on threads, and only when the player asks for it. A normal season runs nothing of this.

## 6. Limits

- **The return on public water capital is probably far too high.** An elasticity of about 0.1 is what Bom and Ligthart (2014, Journal of Economic Surveys 28(5), 889-916; mean 0.106, read in summaries only) give for the *whole* public capital. The game applies it to the water
  capital, about 4 % of the GDP. One EUR built then yields 2.4 EUR of output *a year*. The preview shows it, because the campaign does it, and names it in a row of its own. Changing the rule changes campaigns and scores: a decision of the owner.
- **The lasting loss still counts irrigation as all farming.** The solver has closed only the irrigated part of the farming since 2026-12-25; `economy::output_gap`, which feeds `[capital_loss]`, still takes the unserved share of the irrigation water for the whole sector. In summer 2030 two thirds of the irrigation water are
  missing and every household and factory is served: the rule sees a gap of 4.8 % of GDP, the solver a loss of 0.013 %. The lasting loss is then 0.4 to 0.8 % of GDP. Most of what the preview shows for wells comes from there. Also a decision of the owner.
- **Construction spending** is no demand in the model. By its own table one million EUR of construction needs 0.71 million EUR of value added and 8.6 jobs in Austria, through all suppliers. That is a gross figure: without a rule for what the fund would otherwise have financed it is no effect, and it is not shown.
- A finished work and the same work in the campaign meet different weather. In a dry year the campaign can lie far outside the three courses (validation entry).
- The minimum flow (`env_flow`) changes neither water nor output on Austria, in the preview and in the campaign alike. The reason was not looked for.
- A law is previewed in force and obeyed from the first day; its delay and the compromise of a coalition are not played.

## 7. Decisions

1. **The existing preview is extended; no second machinery.** It already runs the whole game, so the feedback of the economy on the water is in it.
2. **A finished work brings its capital.** Without it the preview contradicted the campaign: zero for levees, where the campaign gains output from the first season of their construction. Realism of the preview is agreement with the game.
3. **The capital has its own row**, so that a player can tell a rule on investment from the water that the work brings.
4. **"As if finished" stays the default; "as ordered" is an option of the accessor** (`as_ordered`). Four seasons are shorter than most building times, so a preview of the order would mostly show a building site.
5. **Three courses of the weather, one chance of the economy each** (section 4): short computation before a better range. `trial::COURSES` holds the number.
6. **No multiplier for construction spending** (section 6): the campaign has none, and a preview must not promise what the game does not do.
7. **Laws show the rows of the country only**, below their water preview, and only in games with the economic model.
8. **No rule was changed**, although two look wrong (section 6): that would change campaigns.
