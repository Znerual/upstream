# The effect of a planned work on the economy

Item 26 of `docs/design.md`. Measurements: validation entry 2026-12-27-12. Tool: `cargo run --release -p upstream-godot --example work_economy`.

Sections 1 to 7 describe the state before the correction of 2026-12-27; section 8 holds the evidence, the rules since then and the figures after it.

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

## 8. Evidence on the two doubts and the minimum flow (2026-12-27)

Written before any rule was changed. Sources marked *read* were read in the text itself; the others are named with what was seen.

### 8.1 Return on public water capital

**What the rule implies.** `potential x (K / K_2028) ^ 0.10` with `K` = 17,335 million EUR and an output of about 420,000: one more EUR of water works adds `0.10 x 420,000 / 17,335` = 2.4 EUR of output every year. At the rules of the federal water engineering administration (real interest 3.5 %, 40 years) that is a benefit of 52 EUR for every EUR.

**What the elasticity was estimated for.**

| Source | Estimate | For |
|---|---|---|
| Bom and Ligthart 2008, CESifo Working Paper 2206, table 1 (*read*) | 0.081 (0.053 to 0.109) after correction for publication bias; core infrastructure alone 0.083 (-0.046 to 0.211), not significant | whole public capital |
| Bom and Ligthart 2014, J. Econ. Surveys 28(5) (abstract only) | mean 0.106; central government 0.083 in the short and 0.122 in the long run | whole public capital |
| Munnell 1990, New England Economic Review, Sept./Oct., table 6 (*read*) | water and sewers 0.12, highways 0.06 | 48 states in levels, without effects of the states |
| Garcia-Mila, McGuire and Porter 1993/1996, UPF Working Paper 36, tables 1 and 2 (*read*) | water and sewers 0.064 in levels with state effects; -0.029 (t = 1.07) in first differences with state effects, the specification their tests select | the same 48 states, 1970 to 1983 |

Garcia-Mila et al. conclude that the earlier positive estimates "reflect spurious correlation". Bom and Ligthart (2008, section 2.4) use `theta x Y / G` as the return and cite Gramlich (1994), who found returns of 60 to 80 % a year too large to be credible; the rule gives 240 %.
Munnell's 0.12 is the only estimate that supports the present value for water capital alone, and it does not survive the control for differences between the states.

**The stock.** The net fixed assets of the Austrian general government were 203 billion EUR in 2021, about half of the GDP (Eurostat `nama_10_nfa_st`, sector S13). An elasticity of 0.106 on that stock is a return of 0.21 EUR a year for one EUR, a tenth of what the game gives. On the water capital alone it corresponds to an exponent of `0.106 x 17.3 / 203` = 0.009.

**Is a second return a double count?** Traced in the code:

| Work | Its service | Reaches the output through |
|---|---|---|
| Levees, retention | flood damage avoided | `flood_effects`, `closed_capacity` (season) and `links::step_capital` (lost capital) |
| Wells, reservoirs, pipelines, desalination | shortage avoided | `closed_capacity` (season) and `links::step_capital` (lasting) |
| Fish passes, river restoration | ecology | nothing, and no source gives them an output |
| Municipal renewal, connections, waterworks | keeps the supply that the water balance takes for granted | contained in the trend: the Ageing Report's potential growth includes the growth of all capital |

An estimated production function contains the avoided floods and shortages: they are how the capital produces. A return through the capital on top of the simulated ones counts them twice for the first two rows, and counts the ordinary investment of the municipalities a second time for the last one. For the third row it is an invention: a fish pass of 71 million EUR "yields" 167 million a year.
What is lost without it: better health through clean water, time saved, and the attraction of a safe supply. The game does not turn these into output, and no source found gives a figure for Austria.

**Austrian figures on flood protection.** The guideline for cost-benefit studies (KNU-Richtlinie, BMLFUW, July 2009, *read*) asks for a ratio above 1 at 3.5 % real interest, accepts less with other benefits, and wants cheaper variants below 0.5: ratios near 1 are the normal case. It counts avoided damage, not a return on capital.
Damage was about 3 billion EUR in 2002 and 0.87 in 2013, a flood of similar or greater size on the Danube (Zurich 2014 and the EU Solidarity Fund case study, *read*). The two floods hit different rivers, so the difference of 2.1 billion is more than protection can have saved. The federal government states 2.2 billion EUR of investment since 2002, about 0.1 a year (search result, page not read), hence 1.1 up to 2013.

**Rule proposed.** `[water_capital] elasticity = 0`. The stock stays in the state and the interface; the return of a work is the damage and the shortage it avoids. The alternative, 0.009, is right for public capital as a whole and still counts twice here.

### 8.2 Lasting loss from missing irrigation water

**Where the factor arises.** `economy::output_gap` multiplies the unserved share of the sector agriculture by its share of GDP and a sensitivity: `0.10 x 0.7 x 0.68` = 4.8 %. The solver multiplies the same unserved share by the sensitivity, by the irrigated share of the farming and by the value added of the farming.

| | `output_gap` | Solver | Factor |
|---|---:|---:|---:|
| Farming in the output | 10 % ("10 to 15 % of GDP around 1950", recollection) | 0.94 % | 11 |
| Part that depends on irrigation | 100 % | 2.3 % of the area | 43 |
| Sensitivity | 0.7 | 0.7 | 1 |

Together 460; the measured 4.8 against 0.013 % is 370, because the solver adds the losses of the customers of farming.

**Records** (Eurostat, supplied by Statistik Austria, read from the data service). Gross value added of agriculture over GDP: 1.08 % in 2003, 0.80 % in 2015, 0.99, 0.90 and 0.86 % in 2022 to 2024. Irrigated: 65,338 ha or 2.3 % in 2009 (BML study of INVEKOS data, *read*), 67,840 ha in 2023 (`ef_mp_irri`). Irrigable is more, 155,084 ha or 6 % in 2022; what is not watered cannot miss water.

**Yield response.** The FAO-56 and FAO-33 field model (`irrigation-seasons.csv`, 1991 to 2020): without irrigation the yield of the irrigated crops is lower by 7 (potatoes) to 12 % (spring cereals, sunflower) of the full yield on average, and by 8 to 18 % in 2003 and 2015; vines 3 and 9 %.
With the areas of 2009 and rough values per hectare (2,000 EUR for cereals and maize, 3,000 for beet, 6,000 for potatoes, 10,000 for wine, 20,000 for vegetables and strawberries; estimated) the loss without any irrigation is about 44 million EUR a year. The rule `0.009 x 0.023 x 0.7` gives 0.0145 % of GDP, 70 million. The sensitivity of 0.7 on a share of the *area* is therefore about right, because irrigated crops are worth more than the average hectare and lose less than 70 % of their yield.

**Rule proposed.** The share of agriculture in GDP becomes 0.009, and the sector gets a second number, the part of it that depends on the water it asks for (`water_share`, 0.023; 1 where a sector does not give it). Sensitivity, threshold and recovery stay. The same function gives the season's gap in games without the economic model; it is corrected with it, because the fault is the same.
Limit: the share is that of today. In 1950 farming was 10 to 15 % of the output, but hardly irrigated; neither product is large.

### 8.3 Minimum flow

A fault. The law keeps `level x mean flow` in a river (`EnvFlow::FractionOfMean`, `Source::mean_flow_m3d`), and the game builds every river source with a mean flow of 0 (`water.rs`, `big_source`) and never sets it. The law therefore keeps `level x 0` = nothing, in every package and since the first version of the player's actions. The law reaches the simulation and the allocation is right: its own tests give the mean flow by hand, which hid the fault.
It is neither a missing diversion reach nor a threshold.

**Rule proposed.** `Campaign::set_season`, which runs every season and in every preview, gives each river source the mean outflow of its unit, which the campaign already has for the reservoirs. Old saves are repaired by their next season. Without the law nothing changes but this number in the save.

### 8.4 What the rules would give on the examples

| Example | Now, million EUR a year | Expected |
|---|---|---|
| Levees, no flood | 65 to 67, all capital | 0; with a flood the avoided loss |
| Wells of 20,000 m3 a day | 5.8 to 8.2 | the losses of the season alone, 0.04 to 0.08; the lasting part only where other sectors are short |
| Reservoir | 147 to 153 | about 0.1 to 0.2 |
| Pumping quota 0.5 | -2,591 to -5,440 | smaller, but still in the thousands: households and industry are short |
| Gap of summer 2030 | 4.8 % of GDP | 0.010 % (solver 0.013 %), below the threshold of 0.1 %, so nothing lasts |

### 8.5 Checks fixed in advance, run once

**A. Irrigation, drought years 2003, 2015, 2018 and 2022.** Record: value of the crops times the shortfall of their volume below the mean of the years before and after, over GDP (Eurostat `aact_eaa01`, `aact_eaa05`): 0.119, 0.048, -0.001 and -0.012 %. This is the loss of *all* crops, rain-fed ones included, so it is an upper bound for the irrigated ones. Its scatter over 1996 to 2024 is 0.058 %.
Model: mean over the four seasons of the year of the agricultural term of `output_gap`, from a passive campaign from 2002. The rule passes if
1. in each of the four years the model lies at or below the record (0 where it is negative) plus one scatter, and
2. the mean of the four years lies at or below that of the record with negative years as 0, 0.042 %.

The check can show a rule that is too large. It cannot show one that is too small: the irrigated part is below the scatter. For that stands the comparison with the field model in 8.2.

**B. Capital, floods of 2002 and 2013.** Upper bound from the record: 2.1 billion EUR avoided in one event for 1.1 billion invested, two such events in twelve years, 0.3 EUR a year for one EUR. The rule passes if its return without any flood or shortage is at or below that. The check separates 2.4 from the proposals; it does not separate 0.009 from 0. For that stands the argument of the double count.

**C. Minimum flow.** With the law at 0.4 no governed river source may be drawn below 40 % of its mean flow by the allocation, and a campaign with the law must differ from one without it.

### 8.6 Result (package and commands: validation entry of the correction, 2026-12-27)

| Check | Old rule | New rule |
|---|---|---|
| A, loss of 2003, 2015, 2018, 2022, % of GDP (bounds 0.177, 0.106, 0.058, 0.058) | 1.76, 1.60, 1.75, 1.82: fails | 0.0036, 0.0033, 0.0036, 0.0038: passes |
| A, mean (bound 0.042) | 1.73: fails | 0.0036: passes |
| B, return without flood or shortage, EUR a year for one EUR (bound 0.3) | 2.4: fails | 0: passes |
| C, minimum flow | nothing kept, no difference: fails | 40 % kept (test), campaign differs from its first season in force: passes |

Mean of four seasons, difference in the output, million EUR a year, three courses of the weather:

| Work or law | Before | After |
|---|---|---|
| Levees, no flood at the place | 65.1, 65.2, 66.7 | 0, 0, 0 |
| Wells of 20,000 m3 a day | 5.8, 8.2, 7.1 | 0.02, 0.07, 0.04 |
| Reservoir | 147, 148, 153 | 0.09, 0.12, 0.11 |
| Pumping quota 0.5 | -2,591, -4,769, -5,440 | -1,095, -1,515, -2,072 |
| Minimum flow 0.4 | 0, 0, 0 | -30, -20, -34 |

- The gap of summer 2030 falls from 4.79 to 0.0099 % of GDP; the solver loses 0.013 %.
- The quota still leaves a lasting loss of 48 to 199 million, because industry and households are short.
- The minimum flow costs output because industry draws on rivers; it also asks for a little more irrigation, as less water is there for the fields.
- **Not settled.** The game leaves 49 to 70 % of the irrigation demand of every summer from 2002 to 2023 unserved, wet ones included, and delivers 6 to 18 million m3 in a summer; Eurostat reports 54 million m3 of irrigation for the year 2023. It hardly moves the output now, but it is a question for the water side: capacity of the farm wells against the demand of the crop model. Settled on 27 December in `irrigation-record.md`: most of it was the same refill counted several times.
- **Too small?** Check A cannot tell. The comparison with the field model (44 against 70 million EUR a year if nothing is watered) says the size is right within a factor of two.
- A player no longer sees a gain in output for building where nothing is short and nothing floods. What works do for health and nature is in the score and in the approval, not in the output.
