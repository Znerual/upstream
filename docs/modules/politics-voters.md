# Voters and elections (shadow)

Status 2026-12-28: design (sections 1 to 6), first protocol and test (7 and 8), interface (9), limits (10), second round (11 to 13), rule on persons (14), third round (15: camps that enter and vanish; **tested once on 25 elections, failed K1 by 0.0009, sections 15.5 to 15.8**), fourth model round (15.9 and 15.10: **frozen, not tested, fails K6**), fifth round (23: **nothing frozen**), sixth round (24: **K8, K9 and K10 failed, nothing frozen or built**), seventh round (25: **the corrected K8 failed, K9 and K10 passed, nothing frozen or built**; parked, next step in 25.8), elections of the game by the model (16) and the player's party (17). **Off by default; by decision of the owner of 2026-12-28 until a model passes the long-run criterion K6** (sections 21 and 22). **Three models were tested. The first one lost against the last result. The second one, chosen and tested on other countries, beats the last result by 5 percent on countries never seen, but its range is too narrow: one of the five criteria failed (section 13).** The third one adds a rule for camps that enter and vanish; its range holds, but its gain of 2.9 percent was below the 3 percent asked for. By the protocol the switch `[coupling] elections` in `regions/<region>/voters.toml` stays off until a model passes. The switch `enabled` of the older shadow is off as well. Evidence and sources: `docs/research/politics.md`.

## 1. Decisions

Decided by the owner on 2026-12-27:

| Point | Decision |
|---|---|
| Names | real Austrian parties, in the record and after it. The names are a table (`[[party]]` in `regions/austria/voters.toml`); no switch for neutral names |
| Elections | National Council, nine state elections, and the election of the Federal President in two rounds. European elections stay data for the tide |
| Coupling | wanted: later the voter model drives the elections of the game in place of the single draw from approval. First the shadow and its test. The coupling is designed here (section 5) |
| The player's camp | no bonus. The player leads an existing party or founds a new one, which must be very hard. A split and a founding from outside are different things |
| Politicians | real politicians by name for what the record states; the rule for the time after it is in section 14 |

Decided here, with the reason:

| Point | Decision | Reason |
|---|---|---|
| Unit | the camp (party with its predecessors and offshoots): social democrats, people's party, third camp, Greens, liberals, communists, others | names change, camps have a record of 24 elections |
| Form | effects add up in the logarithm of the shares, then the shares are scaled to 100 | no share leaves the range 0 to 100, and the parts add up exactly |
| Strength of effects | estimated with a prior from the literature (ridge) | 20 elections cannot carry eight free effects |
| Climate as an issue | no effect on the Greens in the fit | no open series of attention before the test period |
| Polls | none | no open terms; the latent support is shown as a model value, never as a poll |

## 2. The model

**One election.** For camp `i` with last share `p0`, the new share is `p1_i = p0_i exp(x_i) / sum_j p0_j exp(x_j)`, with `x_i` the sum of the causes. A camp that did not stand stays at zero: a return is a new list (section 2.4). Shares below 0.5 percent count as 0.5 in logarithms.

| Cause | National Council | State election |
|---|---|---|
| Incumbency | constant loss of the chancellor's party and of its partners | constant for the governor's party; constant loss of the parties of the federal government |
| Economy | growth, change of unemployment, inflation above 2 percent over the last twelve months; full weight for the chancellor's party, half for partners | growth, same weights |
| Issues in the news | change of the logarithm of asylum applications since the last election, on the third camp | the same |
| Global tide | change of the logarithm of the mean share of the party family in 17 countries | none (it arrives through the national change) |
| National change | none | change of the camp's national share between the National Council elections before the last and before this state election |
| Return | pull towards the mean of the last four elections of the camp | the same |
| Chance | normal, deviation in points `sigma sqrt(p (1 - p))` | own `sigma` |

**Parts of a move.** With the logarithmic mean `L_i = (p1_i - p0_i) / ln(p1_i / p0_i)` the cause `k` gives camp `i` the part `L_i (x_ik - sum_j L_j x_jk / sum_j L_j)` (log-mean Divisia index, Ang 2004). The parts add up exactly to the change of each camp, and each cause adds up to zero over the camps.

**Turnout.** Logit of the last turnout plus the mean change per election in the fit period, half of it for safety against extrapolation, plus chance.

### 2.1 Between elections

Each season the causes build up by their change in the season; constants build up evenly over a term. Chance is a random walk whose variance reaches `sigma²` after a full term. This path is the *latent support*. After an election the path starts again from its result.

### 2.2 Inputs

| Input | In the record | After the record |
|---|---|---|
| Growth, unemployment, inflation | `drivers.csv` | the economic model (`economy2::Report`: `growth`, `unemployment`, `prices`) |
| Asylum applications | `drivers.csv` to 2025 | seeded process fitted on the record (yearly logarithm, return to the mean) |
| Families in Europe | `tide.csv` to mid-2023, then the last value | seeded random walk of the logarithms with the half-yearly deviation of the record |
| News | not used | weekly attention of stories on shortage, outage, failure and prices, against the governing parties. **An assumption, not fitted**, limited to 2 percent of the share per season |
| Results | `elections.csv`: every election of the record has its real result | drawn |

World events and scenarios of the game reach the voters through the economy and the news. No second channel is added, so nothing counts twice.

### 2.3 Groups of voters

State and size of the municipality (below 3,000, below 20,000, larger; by voters entitled in 2024). Each group starts from its result of 2024 and moves with the camp; the groups are scaled so that they add up to the state. The six interest groups of the game have no open voting data. For them a table of affinities is needed in phase 2 (section 5).

### 2.4 New lists

Three kinds: with **sitting deputies**, with a **founder known in the whole country**, and **others**. The first result is log-normal with a mean for each kind and one common deviation, estimated on `new_lists.csv`. A list that stays below 1 percent does not stand again.

A new list takes votes from the camps in proportion to their shares, except a split: a stated part comes from the origin. The record gives LIF 21, BZÖ 27 and Liste Pilz 54 percent of the joint share of both lists.

### 2.5 The Federal President

Share of the first round: logarithm of the last national share of the camp behind the candidate times a factor, plus a bonus for the sitting President, scaled over the candidates. The two leading candidates meet in a second round unless one has more than half. Fourteen elections with 51 candidates exist, so only the first factor and the bonus are estimated.

### 2.6 Seats

- **National Council:** 183 seats, divisor method of D'Hondt over all lists with at least 4 percent. *Simplification:* the third stage of the real procedure divides all seats this way and subtracts the seats already won below, so the result is the same unless a list wins more in the constituencies than its due, or enters by a constituency seat with less than 4 percent.
- **States:** the same method with the seats and the threshold of the state (4 or 5 percent). The real procedures use constituencies first and differ by a seat now and then.

## 3. What is shown

Latent support and turnout for the nation and the states; result, seats and parts of the move at each election; support by group; the fan at the next election. The text beside the fan must say: "The model does not know the winner. The last result is almost as good a guess." It is replaced only if the test of section 7 says otherwise.

## 4. Calendar

National Council every five years since 2008 (four before), states every five years, Upper Austria six, the Federal President six. Early elections of the record are in the table. After the record only regular dates are used; an early election comes with the coalition rules in phase 2.

**Next elections (after 2026-12-27; press and state pages):** Upper Austria autumn 2027 (26 September 2027 most probable), Tyrol by autumn 2027 (about 10 October); Lower Austria, Carinthia and Salzburg in the first months of 2028, Federal President autumn 2028; National Council by September 2029, Vorarlberg and Styria autumn 2029; Burgenland January 2030.

## 5. Coupling (first design, replaced by section 16)

| Today | With the coupling |
|---|---|
| `turn.rs`: win chance `logistic((mean approval - centre) / spread)`, one draw of `CountryState::rng` | the election is held by this module at the same season. The draw of `CountryState::rng` is still taken and thrown away, so that weather and events of a campaign stay the same |
| `coalition::seats`: 100 seats of four fictional camps from `own_share` and the discontent of the groups | 183 seats of the real lists; `Politics::seats` keeps its type (`name, seats`), `parliament.seats` and `majority` come from the region (183, 92) |
| "won" = approval above the centre | "won" = the player's party leads the government. It needs the most seats or a majority with partners (`others_government`, `agreement`) |
| camps want what their interest groups want (`politics.toml`, `[[camp]] groups`) | the same table for the real parties. It states positions of real parties, so each entry needs a source (programme or vote in the National Council) |
| approval of the groups | enters as a cause of its own, *water policy*: `k (approval - 50) / 50` on the governing parties, weighted by the affinity of the group. `k` is chosen so that the chance to stay in office at approval 45 is one half, as today. This is a rule of the game, not an estimate |
| `early election` (partner leaves) | `next_election_season` as today |

- **Switch:** `[coupling] elections` in `voters.toml`. By the owner's order it is on by default once the test is passed. If the test fails, the owner decides.
- **Old saves:** `CountryState::voters` is absent in a save of an older version. The state is then built from the last recorded or simulated election before the season, with the chance of a fixed seed. Seats of the four fictional camps in an old save are kept until the next election; a coalition of the old camps ends there.
- **State elections** change no office of the player in phase 2. They move the political capital a little (open, a scoring question).

## 6. The player's party (first design, replaced by section 17)

**Lead an existing party.** Chosen at the start of the campaign among the parties with seats. The player gets its share, its strongholds, its record in office and its positions. No bonus.

**Found a new party.** Conditions follow the table of section 2.4, not a price list:

| Way | Needs | Chance to pass 4 percent at first |
|---|---|---|
| Split from the player's or another party | a conflict with it (at least two laws passed against its position), and deputies who follow: a draw with a mean of 15 percent of the club for a split in opposition (LIF: 5 of 33), and most of the club only when the government team leaves (BZÖ: 12 of 18) | from the kind "sitting deputies" |
| From outside with a known founder | a high reputation of the player, money for a campaign, an issue with high attention in the news | from the kind "known founder" |
| From outside without one | signatures only | from the kind "others": almost none |

The origin loses voters by the share of section 2.4 and the deputies as a count. Politicians are roles ("a club chairman", "a former minister"). A new party starts in opposition; none in the record has led a government after its first election. Its share returns towards its own mean, so most fall out again after one or two terms (LIF, BZÖ, Team Stronach, Liste Pilz), as in the record.

**Real persons after the record:** decided, see section 14.

## 7. Protocol (fixed before any fit)

**Known beforehand.** All results up to 2025 are public and were known to the author, and the table was printed while it was built. The choice of causes was made with this knowledge. The test after the cut is therefore weaker than a real forecast. The only unseen test is on elections after 2026-12-27.

**Drivers.** The test gives the model the real economy, asylum applications and European families at the date of the election. It is a test of the voters given the world, not of a forecast of the world. The series are the revised ones of today.

1. **Fit:** elections to 2012-12-31. National Council from 1953 (18), states from the second election on, governments by `governments.csv`. Method: minimum of the squared errors in points over the camps plus the distance from the prior, by Gauss-Newton; deviation of the errors in the likelihood 3 points. `sigma` from the errors with each election left out.
2. **Priors** (mean, deviation, in logarithms): loss in office -0.05, 0.05 for both roles; growth +0.0175, 0.0175 a point; change of unemployment -0.03, 0.03 a point; inflation -0.01, 0.01 a point; asylum +0.15, 0.15; tide 0.5, 0.5; return 0.2, 0.2. States: national change 0.6, 0.3; federal government -0.04, 0.04; governor +0.02, 0.04; growth 0.01, 0.01; asylum 0.05, 0.1; return 0.2, 0.2.
3. **Frozen:** the values go into `regions/austria/voters.toml` and are committed before the test is run. The test is run once.
4. **Naive rules:** (a) the last result; (b) the last result plus the change of the mean share of the family in Europe in points, scaled to 100.
5. **Error:** mean absolute error in points over the five camps soc, chr, nat, eco, lib, then the mean over the elections. Two camps are left out because they hold many small lists.

| No. | Criterion | Threshold | Judged with at least |
|---|---|---|---|
| P1 | National Council 2013, 2017, 2019, 2024: error of the model | below both naive rules | 4 elections |
| P2 | State elections 2013 to 2025: error of the model | at most 0.97 times the better naive rule | 20 elections |
| P3 | Share of camp results within the 80 percent range, both kinds together | 65 to 92 percent | 100 values |
| P4 | State elections: right sign of the change of the largest five camps that change by at least 1 point | at least 60 percent | 60 values |
| P5 | Turnout of the National Council and the states: error | below that of the last turnout | 20 elections |
| P6 | Seat rule with the real votes of 2019 and 2024 | exact | 2 elections |
| P7 | New lists 2013 to 2024: squared error of the chance to pass 4 percent | below that of the plain rate of the fit period | 10 lists |
| P8 | The same lists: share within the 80 percent range | 60 to 95 percent | 10 lists |
| P9 | Federal President 2016 and 2022, first round: share within the 80 percent range | reported only | not judged: 2 elections |

**Decision.** The coupling may be on by default if P1, P2, P3 and P6 are passed. Entry of new lists is offered if P7 and P8 are passed. No criterion is loosened, and nothing is fitted again on the test elections. A fit on all elections for use in the game after the test is allowed only as a later, separately recorded step.

**Unseen test.** The first election is Upper Austria 2027. The fan is committed with the results of this round. Judged: how many of the five camps lie in the 80 percent range, and the error against both naive rules. One election proves little; the elections of 2027 to 2029 together (seven states and the National Council) give the first judgement by P1 to P4.

## 8. Results (test run once, 2026-12-27)

Protocol: commit `fe39dcdf`. Frozen values: commit `b04107e0`. The run is `voters_check test`.

**The model failed. It predicts elections worse than "everything stays as it was".**

| No. | Result | Model | Last result | Family abroad |
|---|---|---|---|---|
| P1 National Council, 4 elections | **failed** | 4.92 points | 4.59 | 4.78 |
| P2 States, 26 elections | **failed** | 5.16 points | 4.88 | 4.94 |
| P3 80 percent range | **failed**: 80 of 150 values = 53 % | | | |
| P4 Right sign | **failed**: 48 of 110 = 44 % | | | |
| P5 Turnout, 26 elections | passed, by a small margin | 3.75 points | 3.84 | |
| P6 Seat rule 2019 and 2024 | see 8.3 | | | |
| P7 New lists, 11 | passed | 0.106 | plain rate 0.199 | |
| P8 New lists, range | passed: 7 of 11 = 64 % | | | |
| P9 Federal President, 2 | not judged: 10 of 13 candidates in the range | | | |

By the decision rule the coupling may **not** be on by default. Whether and how it goes on is now the owner's decision (8.4).

### 8.1 Why it failed

- **The fit period itself holds little.** In the sample the model gains 0.08 points on the last result for the nation and 0.24 for the states. The effects of unemployment and inflation are zero.
- **Asylum applications have the wrong sign** (-0.21). In the fit period the peaks of 1992 and 2002 fell together with a split and with the collapse of the FPÖ after governing. In 2015 to 2017 the effect was the other way round.
- **Return to the mean pulled against real movements** in single elections: the FPÖ in 2024, the ÖVP under a new leader in 2017, the SPÖ in the states. Over all elections from 2013 it helped (corrected in section 11).
- **The four largest errors have causes outside the inputs:** Ibiza (2019), the pandemic (Vienna 2020), the change of leader (2017), the end of the camp's split in Carinthia (2013). NEOS did not exist in the fit period, so every first result of it counts as an error of all three rules.
- **The range is too narrow** because elections after 2012 moved more than those before.

### 8.2 The fan of the next elections (committed 2026-12-27, before the elections)

Judged camps, percent of the valid votes. Drivers: last known values (economy and asylum 2025, families abroad mid-2023). Known from P3: the range holds about half of the results and not 80 percent.

| Election | Camp | Last | 10 % | 50 % | 90 % |
|---|---|---|---|---|---|
| **Upper Austria, 2027-09** | soc | 18.6 | 14.1 | 18.6 | 24.3 |
| | chr | 37.6 | 28.7 | 34.5 | 40.8 |
| | nat | 19.8 | 18.4 | 23.5 | 29.4 |
| | eco | 12.3 | 7.9 | 11.7 | 17.1 |
| | lib | 4.2 | 1.4 | 3.0 | 6.5 |
| Tyrol, 2027-10 | soc | 17.5 | 10.5 | 14.8 | 20.4 |
| | chr | 34.7 | 25.0 | 30.7 | 36.9 |
| | nat | 18.8 | 17.7 | 22.7 | 28.7 |
| | eco | 9.2 | 6.0 | 9.4 | 14.5 |
| | lib | 6.3 | 2.2 | 4.3 | 8.3 |

Expected shares for the error (soc, chr, nat, eco, lib): Upper Austria 19.1, 35.4, 23.9, 12.0, 3.1; Tyrol 15.1, 31.5, 23.2, 9.5, 4.4. Largest camp by the model: chr with 91 percent in Upper Austria and 84 percent in Tyrol. A poll of September 2026 (M&R for the ÖVP, German Wikipedia) has chr 32 and nat 31 percent in Upper Austria. It was not used, and it suggests that the model underrates the third camp.

### 8.3 Seat rule

The rule gives the seats of the National Council of 2019 (71, 40, 31, 26, 15) and of 2024 (57, 51, 41, 18, 16) exactly from the votes: test `seats_of_two_real_elections`. **P6 passed.**

### 8.4 Choices for the owner

1. **Recommended:** couple the *mechanism* and not the claim. In place of the estimated effects the game takes the last result as the expectation, a wide chance measured on the whole record, and the effect of the player's water policy as a rule of the game. The causes of the shadow stay as a view only.
2. Couple the model as it is, with the text that it is a rule of the game.
3. Leave the single draw of today and keep the shadow.
4. Try a new model with open data on the salience of issues (Eurobarometer, needs a registration). It can then only be judged on elections from 2027 on.

The owner chose on 2026-12-27 to improve the model: sections 11 to 13. The tables of the Eurobarometer turned out to be open without a registration, and other countries give a test before 2027.

## 9. Code and interface

`sim/upstream-game/src/voters/`: `model.rs` (effects, parts, seats), `rules.rs` (tables), `fit.rs` (estimation, not called by the game), `lists.rs` (new lists, President), `mod.rs` (season, fan). State: `CountryState::voters`, absent when off. Report: `TurnResult::voters`. Example: `cargo run --release -p upstream-game --example voters_check -- regions/common regions/austria fit|test|fan|season`. **Time:** 0.008 ms a season, 1.4 ms a fan of 400 paths (release build).

For a view (`sim/upstream-godot/src/voters_api.rs`; no view is built):

| Accessor | Gives |
|---|---|
| `voters_on()` | whether the game runs the model |
| `voters_season()` | `camps` (`id`, `short`, `name`); `areas` with `support` in percent, `parts` in points by cause, `last`, `next`, `turnout`, `groups` by size of the municipality; `held`, the elections of the season with `recorded`, `before`, `result`, `parts`, `turnout`, `seats` |
| `voters_fan(area)` | `time` of the next regular election and `p10` to `p90` by camp in percent |

Causes in `parts`: `incumbency`, `economy`, `issues`, `tide`, `nation`, `return`, `chance`. The view must print: "A value of the model, not a poll. The model did not beat the last result in its test."

Tests (`voters/tests.rs`): off by default; a campaign with the shadow equals one without it; a saved state continues its path; parts add up; no cause, no move; seats of two real elections; states and groups add up.

## 10. Limits

- **No predictive skill** (section 8). The range is too narrow.
- **Not simulated in a campaign:** new lists and the election of the President. Their rules are estimated and tested only (`lists.rs`). A camp at zero stays at zero.
- After the record the largest camp governs, in the nation with the next largest ones up to a majority. The rules of `coalition.rs` replace this in phase 2.
- Elections after the record come on regular dates. Turnout has no effect on the shares; switching and staying at home are not told apart.
- Settlement groups all move alike. Age, education and the interest groups have no open data.
- The effect of the game's news on the governing parties is an assumption. It needs the news to be on.
- The European families are known to mid-2023 and simulated from autumn 2023 on. Asylum applications are simulated from 2026.
- State seats ignore the constituencies. In Styria no threshold is set, because a seat in a constituency is needed there.
- Turnout is missing for 10 state elections in the source.

## 11. Second round: why the first model lost (2026-12-27)

The owner chose to improve the model until it can drive the elections of the game. **All Austrian results to 2025 are spent**: they were used for the fit, for the test or for this diagnosis. Nothing in this section is evidence that a new model works. The frozen values were taken apart; no effect was estimated.

Mean error in points of the frozen model with one cause switched off:

| | Nation to 2012 (18) | Nation from 2013 (4) | States to 2012 (122) | States from 2013 (26) |
|---|---|---|---|---|
| Last result | 2.46 | 4.59 | 2.73 | 4.88 |
| Model | 2.38 | 4.92 | 2.49 | 5.19 |
| without asylum | 2.47 | **4.44** | 2.54 | **4.66** |
| without the pull to the mean | 2.37 | 5.00 | 2.60 | 5.25 |
| without the economy | 2.37 | 4.94 | 2.53 | 5.20 |
| without incumbency | 2.45 | 5.10 | 2.69 | 5.42 |
| without the families abroad | 2.39 | 4.94 | 2.49 | 5.19 |

(The states differ by 0.03 from section 8 because of one election: the federal government of January 2020 counts for Burgenland, which voted 19 days later. The first model compares dates by month and still takes the government before it.)

1. **The term for asylum applications lost the test.** Without it the frozen model beats the last result in both kinds of election. Its sign comes from two elections: 1994 (applications -1.5 in logarithms, third camp +5.9 points) and 2002 (+0.7, -16.9 points). In 2002 and 2019 the third camp governed and collapsed, whatever the applications did. An issue can only help a party that is not blamed for it, so the term needs the question who governs.
2. **The pull to the mean was not the cause.** Without it the model is worse in both test columns. This corrects section 8.1.
3. **The economy adds nothing** once incumbency is in: 0.01 to 0.04 points either way.
4. **The national change in the states is far too small** (0.05). To 1985 the states did not follow the nation, from 1986 they do. The last result plus *half* of the national change *in points* has 3.33 against 3.98 points in 1986 to 2012, and 4.62 against 4.88 from 2013; with a pull of 0.2 to the mean of four elections 3.24 and 4.56. **This simple benchmark beats both the last result and the first model.**
5. **The range:** the deviation of the last result, in units of `sqrt(p (1 - p))`, was 0.04 to 0.07 in the nation from 1950 to 1979, 0.10 in the 1980s and 1990s, and 0.14 to 0.21 since 2000. One value for all decades is too narrow today and too wide for 1970.

## 12. Second round: protocol (fixed before any new fit)

**New evidence.** The same structure is fitted and tested on the parliaments of 36 other democracies. Source: ParlGov (Döring and Manow), development copy of 2023-11-04, **provisional**: the CC0 release cannot be downloaded until January 2027, and the numbers are to be computed again with it. The table made from it stays in `data/politics` and is not shipped.

**Known beforehand.** All results are public. The author has general knowledge of many of them, as anybody has. No result of these countries was printed or evaluated in this project before this commit; seen were the number and the dates of the elections. Phase 1 used 17 Western countries for the mean of the party families (`tide.csv`), so their results went into one number a half-year.

| Set | Countries | Use |
|---|---|---|
| Choice | Western, in the mean of phase 1: DNK, FIN, NOR, ISL, DEU, CHE, FRA, ITA, IRL, GBR, LUX, ESP, PRT, GRC; not touched before: AUS, JPN, MLT, BGR, CZE, EST, SVN; **AUT to 2012** | form, hyper-parameters, effects |
| Hold-out A, never touched, **decides** | CAN, NZL, ISR, TUR, CYP, HRV, HUN, LVA, LTU, POL, ROU, SVK | tested once |
| Hold-out B, only in the mean of phase 1, close to Austria | BEL, NLD, SWE | tested once, second condition |

**Unit.** The camps of section 2 by the family of the party in ParlGov: soc; chr with con; nat (right); eco; lib; com; all else is `other` (agrarian, regional and single-issue parties, and what is missing to 100 percent). A case is an election to the national parliament from the third one after 1944 on. An election whose listed parties have less than 80 percent of the votes is left out, before and after.

**Causes.** Effects add up in logarithms as in section 2. A cause given in points, `d`, enters as `ln((p0 + d) / p0)`, so the parts of a move stay exact. A camp at zero stays at zero. `H` and `P` are the parts of the votes of a camp that belong to the party of the head of government and to its partners in the last cabinet before the election that was no caretaker. Incumbency and pull count in full after four years and in proportion before.

| Group | Effect | Prior (mean, deviation) |
|---|---|---|
| Pull | share of the distance to the own mean, elections weighted by half for every `h` elections of age | 0.2, 0.2 |
| Incumbency | `H` and `P` | -0.05, 0.05 each |
| Economy, on `H + P / 2` | growth less the own mean of five years; change of unemployment; inflation above 2 percent | 0.0175, 0.0175; -0.03, 0.03; -0.01, 0.01 |
| Families abroad | change of the mean share over the 14 Western countries of the choice set without the own one | 0.5, 0.5 |
| Migration | change of the logarithm of the share of people who name immigration as one of the two most important issues (Standard Eurobarometer), on nat, in proportion to the part of the camp that does not govern | 0.1, 0.1 |
| Environment | the same for the environment, on eco | 0.1, 0.1 |
| Asylum | change of the logarithm of applications (Eurostat), as migration | 0.15, 0.15 |

An input that is missing has no effect. Economic series: AMECO only (Israel has none). Issues: volumes A of the Standard Eurobarometer 57 to 106 on data.europa.eu, licence CC BY 4.0 or Commission reuse by file; member states and candidates only, from 2002.

**Hyper-parameters:** `h` in 1, 2, 4, 8; pull and families in logarithms or in points; incumbency equal everywhere or in proportion to the past volatility of the country.

**Fit.** Pseudo-Huber loss of the errors in points over the seven camps, with the bend at 3 points and a deviation of 3 points, plus the distance from the prior. Every election has the same weight.

**Choice.** Mean absolute error with each country left out. Begin with the last result. Add the group, with its best hyper-parameters, that lowers the error most; stop when the gain is below 0.3 percent of the error of the last result. No other form is tried.

**Range.** The chance has the deviation `s sqrt(p (1 - p))`, where `s²` is a mean of the prior value `s0²` with weight `k` and of the squares of the earlier errors of the model in the same country, weighted by half for every `g` elections of age. Its distribution is Student's with `n` degrees of freedom and one common scale for an election. `k` in 5, 10, 20, 40 (values), `g` in 2, 4, 8, none, `n` in 3, 5, 10, normal: the lowest mean interval score of the 80 percent range with each country left out.

**Error of an election:** mean absolute error in points over the camps soc, chr, nat, eco, lib and com that had votes before or have them now. **Naive rules:** the last result; the last result plus the change of the families abroad in points, scaled to 100. "Better naive rule" is the one with the lower mean on the same set.

| No. | Criterion | Threshold |
|---|---|---|
| H1 | Hold-out A: error of the model | at most 0.97 times the better naive rule |
| H2 | Hold-out A, 10,000 samples of countries with replacement: share in which the model beats the better naive rule | at least 90 percent |
| H3 | Hold-out A: share of results within the 80 percent range | 70 to 90 percent |
| H4 | Hold-out B: error of the model | below both naive rules |
| H5 | Hold-out B: share of results within the 80 percent range | 70 to 90 percent |
| H6 | Both: right sign of moves of 1 point and more | 60 percent, reported, does not decide (as P4) |

The values counted in H3 and H5 are those in the error, so a camp that enters from zero counts as a miss.

**Decision.** The coupling is built only if H1 to H5 are all passed. Otherwise the shadow stays, and the owner gets the result. The values are frozen by a commit before the test; the test is run once.

**Austria from 2013** is reported with the frozen values and decides nothing.

**State elections.** No open record of regions elsewhere is at hand, so nothing unspent can judge them before 2027. Causes: pull (with the same `h`), national change in points (prior 0.5, 0.3), governor (0.02, 0.04), parties of the federal government (-0.04, 0.04). Fit on 1986 to 2012 and reported from 2013. This choice of form and period comes from section 11 and is therefore spent evidence.

**Fans.** The fans of section 8.2 stay. After the test, and whatever its outcome, the improved model is fitted on all elections of the choice set and all Austrian ones to 2025, as a step of its own, and commits its fans for Upper Austria and Tyrol beside them. The elections of 2027 judge both by the mean error and by the number of the five camps in the 80 percent range.

### 12.1 Choice and frozen values (committed before the test)

Two notes on the data. ParlGov gives the votes of some alliances (CDU/CSU) to an entry that the cabinets do not name; a cabinet party without votes of its own gets its part of the seats of the camp. This was found on the choice set and applied to all countries by one rule before the choice was run again. The Eurobarometer has the question on the most important issues in one layout from wave 63 (June 2005) on; the older volumes were not read.

Mean error with each country left out, 381 elections of 22 countries: last result 3.647 points, last result with the families abroad 3.799. Added in this order: incumbency 3.560, economy 3.536, pull (half-life 8 elections, in points) 3.517, families abroad (logarithms) 3.503. **Not added:** environment (3.495, gain below the threshold), migration (3.502), asylum (3.502). The error is 0.961 of that of the last result, so the threshold of H1 (0.97) is close.

**Issues.** With open data of 44 waves, attention to migration has almost no use for the third camp across countries. The model therefore has no issue term.

State elections 1986 to 2012, each state left out (spent): 2.92 points against 3.98.

The values are in `regions/common/voters_panel.toml`. Hashes (SHA-256, first 16 digits) of the tables: choice `c25bf7471cfec8d7`, hold-out `5c4b45a14ef19219`.

## 13. Second round: results (test run once, 2026-12-27)

Protocol: commit `298bd5fc`. Frozen values: commit `be48ee1c`. The run is `voters_panel test`.

| No. | Result | Model | Last result | Families abroad |
|---|---|---|---|---|
| H1 Hold-out A, 12 countries, 137 elections | **passed**: 0.950 of the better rule (limit 0.97) | 4.97 points | 5.23 | 5.34 |
| H2 The same, samples of countries | **passed**: better in 99.9 % (limit 90) | | | |
| H3 The same, 80 percent range | **failed**: holds 62.3 % (70 to 90) | | | |
| H4 Hold-out B, BEL, NLD, SWE, 63 elections | **passed**: 0.951 | 2.80 points | 2.94 | 3.04 |
| H5 The same, 80 percent range | **passed**: 81.6 % | | | |
| H6 Right sign, reported | A 56.7 % of 457, B 61.3 % of 238 | | | |

**Decision by the protocol: no coupling.** The five criteria were needed together. The game keeps its single draw, and the shadow stays off. No criterion was changed after the test.

**What the model can do.** It is better than the last result in nine of the twelve countries of A (worse in Cyprus and Slovakia, equal in Israel) and in all three of B. The gain is small: 0.26 and 0.14 points of a camp. Governing costs votes (about 7 percent of the own votes for the party of the head of government, 12 percent for a partner), and rising unemployment costs more (5 percent for each point). Growth and inflation have almost no effect. It does not know who wins a close election.

**Why H3 failed (made after the test, no evidence).** The range has no rule for camps that come from zero or vanish. That is 87 of the 592 values in A (45 enter, 42 vanish), and none of them can lie in the range. Of the camps that stood in both elections it holds 73.1 % in A and 85.0 % in B. The errors in A are also larger than in the choice set (deviation 0.194 against 0.166), most of all since 1990 in the young democracies.

### 13.1 Austria from 2013 (spent, decides nothing)

| | Second model | First model | Last result |
|---|---|---|---|
| National Council, 4 elections | 4.47 points | 4.92 | 4.59 |
| States, 26 elections | 4.42 points | 5.16 | 4.88 |
| 80 percent range, 150 values | 59 % | 53 % | |
| Right sign in the states, 110 values | 60 % | 44 % | |

The largest gain is in the states. It comes from the change of the nation in points, and that form was chosen in section 11 with these same elections in view. The range is too narrow here as well.

### 13.2 Second fan for 2027 (committed 2026-12-27)

A step of its own after the test: the frozen form fitted on the choice set and all elections of Austria to 2025 (`voters_panel refit`). State elections: pull 0.202, nation 0.357, governor 0.013, federal government -0.182; deviation 0.131. Percent of the valid votes; the fan of section 8.2 stays.

| Election | Camp | Last | 10 % | 50 % | 90 % | Expected | Expected by the first model |
|---|---|---|---|---|---|---|---|
| **Upper Austria, 2027-09** | soc | 18.6 | 14.4 | 19.2 | 24.6 | 19.7 | 19.1 |
| | chr | 37.6 | 26.4 | 32.4 | 38.3 | 33.1 | 35.4 |
| | nat | 19.8 | 20.0 | 25.4 | 31.1 | 25.9 | 23.9 |
| | eco | 12.3 | 5.7 | 9.0 | 13.7 | 9.2 | 12.0 |
| | lib | 4.2 | 1.7 | 3.6 | 7.3 | 3.7 | 3.1 |
| **Tyrol, 2027-10** | soc | 17.5 | 12.1 | 16.7 | 22.2 | 17.1 | 15.1 |
| | chr | 34.7 | 24.9 | 30.9 | 37.0 | 31.7 | 31.5 |
| | nat | 18.8 | 18.4 | 23.9 | 29.7 | 24.4 | 23.2 |
| | eco | 9.2 | 3.7 | 6.6 | 11.0 | 6.7 | 9.5 |
| | lib | 6.3 | 2.8 | 5.2 | 9.3 | 5.2 | 4.4 |

Judged for both models: mean error of the expected shares of the five camps against the last result, and the number of camps within 10 to 90 percent. Section 13 warns that the range is probably too narrow.

### 13.3 What could be tried next

The hold-out is spent. A range with a rule for entering and vanishing camps is a new model part and needs new evidence. The elections after 2023-11-04 in the 36 countries are in no table of this project. The CC0 release of ParlGov, expected to be available again in the week of 2027-01-04, should hold them, probably 30 to 40 elections. A third round could fix the rule on the 581 elections used so far and test the range on those alone, with the same limit of 70 to 90 percent. That release also allows the numbers of this section to be computed again without the provisional copy. **This is for the owner to decide; nothing of it is built.**

### 13.4 Code

`voters/panel.rs` (parliaments of many countries), `voters/regions.rs` (state elections), `examples/voters_panel.rs` with `choose`, `states`, `test`, `austria`, `why`, `refit`; table `regions/common/voters_panel.toml`. The game reads none of them. Tables: `pipeline/politics_panel.py` writes `data/politics/panel`, which is not in the repository, because the page of the development copy of ParlGov states no licence.

## 14. Rule on real persons

Decided on 2026-12-27: real politicians by name (owner); how (coordinator), binding:

1. **The record:** real names for what the record states: party leaders, lead candidates, holders of an office, candidates for the presidency, each with dates and a source.
2. **After the record** a named living person appears only in a neutral role that continues the record: leads a party, stands as a candidate, holds an office. The model replaces the person by rule (age, lost election, end of the term).
3. **Events that the simulation invents** (a scandal, a defection, a split, a quote, a resignation in disgrace) are **never** attached to a named living person. They use a role ("a deputy of the party", "a regional leader") or an invented name that is marked as invented.
4. **Persons are a table with sources, not code.**

State: the table is `persons.csv` (party leaders and chancellors, 95 rows, each with a source) beside `president.csv`. The game shows names only with the switch of section 16 on. A named person appears as party leader (start of a game), chancellor (accessor) or winner of a presidential election, and only while the game continues the record. Since 2026-12-28 the game uses less than rule 2 allows for the President: a term carries a name only if the record has that same term, so neither a second term that the game invents nor any term after 2022 names a person. Until then a sitting President who won again kept the name.

**How it is enforced** (`voters/persons.rs`, `coupling_tests.rs`, test `an_invented_event_never_names_a_person`): the sentences of invented events stand in one table (`INVENTED`). They are filled through the type `Part`, which has a variant for a number and one for the name of a party and none for a person. The test fails if a sentence has a placeholder outside the allowed list, or if a name of the persons tables stands in the texts of the news, the camps, the interest groups or the laws. The name of a new party is refused if it contains the family name of a person of the tables as a word ("a real person has this name"). Limits: the test sees these tables only, so a new sentence about an invented event has to be written into `INVENTED`, and a `Part::Party` filled with a person in new code would not be noticed. Names outside the tables are not known to the game.

The legal and editorial check is in flag 33 of `CREDITS.md`, deferred to the end of the project with the names of companies.

## 15. Third round: camps that enter and vanish, wider ranges. Protocol (fixed before any fit)

Decided by the owner on 2026-12-27: improve the model until it can drive the elections of the game. This round adds what section 13 found missing and changes nothing else.

**Evidence.** Development on the choice set of section 12 only (381 elections of 22 countries, hash `c25bf7471cfec8d7`). Hold-outs A and B are spent: they are reported again and decide nothing. That their ranges failed, and why (section 13), was known when this protocol was written, so a good value there is no evidence.

**The unspent test:** elections to the national parliament after 2023-11-04, the date of the ParlGov copy in use, in the 36 countries of section 12, from the CC0 release of ParlGov. The release cannot be downloaded before the week of 2027-01-04. None of these results is in a table of the project, and none was looked up for this round. The author knows some of them in outline from the news, as anybody does. Austria is left out of the judgement: its election of 2024 was used in the fans of section 13.2. It is reported apart.

**What stays frozen:** the effects, the form and the volatility of `regions/common/voters_panel.toml` (commit `be48ee1c`).

**New parts.** Unit is one of the six camps at one election.

| Part | Form | Causes |
|---|---|---|
| Entry of a camp that had no votes at the last election | logistic | logarithm of the mean share of the family abroad (floor 0.5 percent); whether the camp had votes at an earlier election |
| Size at the entry | normal in the logarithm of the share, one deviation, at most 60 percent | the same two |
| Exit of a camp that had votes | logistic | logarithm of its last share; logarithm of the number of elections in a row at which it has stood |
| Volatility of the country (logarithm of its past volatility over the usual one) | added to entry and to exit | each only if it raises the log score with each country left out |

The constants are free; each slope has a prior with mean 0 and deviation 1. An exit removes the camp, an entry takes its share, and the other camps are scaled to the rest, with the chance of section 12.

**Point forecast.** Two candidates: (a) as in section 12, nobody enters or vanishes; (b) a camp with a chance of 50 percent or more to vanish is set to zero, and one with such a chance to enter to its median size. The one with the lower error on the choice set, each country left out; (a) on a tie.

**Range.** The prior deviation `s0` of the chance is estimated from the errors of the camps that stood before and stand now. Three forms: one value; a constant growth per decade; the same and a factor for countries whose first election in the table is of 1989 or later. Earlier errors of a country are taken in units of the `s0` of their own time. Then the grid of section 12 for `k`, `g` and `n`. The lowest mean interval score of the 80 percent range decides, each country left out, over **all six camps** of each election. (Scoring only the camps that had or have votes would reward a model for the outcome.) The 10 and 90 percent quantiles are those of the whole mixture, with its mass at zero.

**Criteria of the test**

| No. | Criterion | Threshold |
|---|---|---|
| K1 | Error of section 12 against the better naive rule | at most 0.97 times (the margin of H1) |
| K2 | Share of results within the 80 percent range, over the camps that had votes before or have them now (as H3, the strict count: a camp that enters counts only when it does) | 70 to 90 percent |
| K3 | Number of entries | within the central 95 percent of the number that the chances give |
| K4 | Number of exits | the same |

Reported, without a decision: K2 over all six camps; the range by entry, exit and rest; the log score of the chances against the plain rates of the choice set; the right sign; the share of samples of countries in which the model wins; Austria 2024.

**Judged only with** at least 20 elections of at least 15 countries and 80 counted values. With fewer the result is "not judged", nothing is decided, and the test waits for the next release. It is run once on the first release that meets this. No criterion is changed and nothing is fitted again before.

**Decision.** With K1 to K4 passed, the default of the coupling (`[coupling] elections`) may be turned on. Until then it stays off.

**State elections** (nothing unspent before autumn 2027). The effects stay those of section 12. Entry and exit take the values of the parliaments, with the share of the camp in the nation in the place of the family abroad. The deviation of the chance grows by the same factor per decade as in the parliaments. Reported for 1986 to 2025, spent.

**Third fan.** After the freeze the form is fitted on the choice set and all Austrian elections to 2025, as in section 13.2, and its ranges for Upper Austria and Tyrol 2027 stand beside the two older ones.

### 15.1 Choice and frozen values (committed before the test)

Protocol: commit `9458240b`. **Freeze: commit `4ce32ecd`**, table `regions/common/voters_entry.toml` with `voters_panel.toml` unchanged. Choice set, each country left out:

| Part | Result |
|---|---|
| Entry | 82 in 682 empty places (12.0 %). Log score 0.3576 against 0.3674 for the plain rate. More likely where the family is strong abroad and for a camp that had votes before; less likely in a volatile country |
| Size at the entry | median 1.8 % with a family of 5 % abroad (2.0 % for a camp that returns), deviation 1.09 in the logarithm: about one entry in four passes 4 % |
| Exit | 57 of 1604 camps (3.6 %). Log score 0.1065 against 0.1535. A camp with 5 % at its first election vanishes with 11 %, one with 20 % after ten elections with 0.6 %; more likely in a volatile country |
| Point forecast | nobody enters or vanishes (3.5030 points against 3.5047 with the threshold) |
| Deviation | 0.143 in 1990, 9 % more per decade, 1.65 times as large in the young democracies |
| Range, `k` 20, `g` 2, `n` 5 | holds 79.0 % of 1,686 counted values (enter 21 of 82, vanish 38 of 57, stand 1,273 of 1,547), 84.5 % of all six camps |

Entry is close to chance: the fundamentals say little about it. Exit is not.

### 15.2 Spent sets (reported again, they decide nothing)

| | A, 137 elections | B, 63 elections |
|---|---|---|
| Error over the better naive rule | 0.950 | 0.951 |
| 80 % range, counted values | **70.9 %** (62.3 in round 2) | 82.5 % (81.6) |
| of these: enter, vanish, stand | 6 of 45, 27 of 42, 387 of 505 | 3 of 9, 3 of 4, 268 of 319 |
| Entries: seen, expected, central 95 % | 45, 33.7, 24 to 44 | 9, 4.4, 1 to 9 |
| Exits: seen, expected, central 95 % | 42, 32.7, 24 to 42 | 4, 6.9, 2 to 12 |

**Warning for the test.** In A the range only just reaches 70 percent, and there was one entry more than the central 95 percent allow. K2 and K3 can fail.

**State elections of Austria (spent).** The range holds 70.6 percent of 211 values in 1986 to 2012 and 64.3 percent of 126 from 2013 on. The entry chance of the parliaments is far too low there: 24 entries were seen and 5.2 expected. The protocol fixed this transfer, so it stays; it needs a rule of its own.

### 15.3 Third fan for 2027 (committed 2026-12-27)

`voters_entry refit`: the form fitted on the choice set and all elections of Austria to 2025. Percent of the valid votes. The fans of sections 8.2 and 13.2 stay. The expected shares are those of the second fan; the ranges are new, with the chance to vanish.

| Election | Camp | Last | 10 % | 50 % | 90 % | Expected | Chance to vanish |
|---|---|---|---|---|---|---|---|
| **Upper Austria, 2027-09** | soc | 18.6 | 13.5 | 19.1 | 25.7 | 19.7 | 0.5 % |
| | chr | 37.6 | 25.2 | 32.3 | 39.2 | 33.1 | 0.3 % |
| | nat | 19.8 | 18.8 | 25.1 | 31.9 | 25.9 | 0.5 % |
| | eco | 12.3 | 5.0 | 8.9 | 14.6 | 9.2 | 1.3 % |
| | lib | 4.2 | 0.7 | 3.4 | 7.7 | 3.7 | 8.2 % |
| **Tyrol, 2027-10** | soc | 17.5 | 11.3 | 16.5 | 23.1 | 17.1 | 0.5 % |
| | chr | 34.7 | 24.1 | 30.7 | 37.8 | 31.7 | 0.2 % |
| | nat | 18.8 | 17.6 | 23.7 | 30.5 | 24.4 | 0.5 % |
| | eco | 9.2 | 3.3 | 6.5 | 11.8 | 6.7 | 1.6 % |
| | lib | 6.3 | 1.8 | 4.9 | 9.9 | 5.2 | 5.6 % |

By section 15.2 the range of a state election probably holds about 65 percent of the results and not 80.

### 15.4 How to run the test

Once, when the CC0 release of ParlGov can be downloaded (Harvard Dataverse, week of 2027-01-04). It needs `data/politics` (AMECO, Eurostat, `panel/`).

1. Put the files of the release (`view_election`, `view_cabinet`, `view_party` as `.csv` or `.tab`, or the `.xlsx` or `.db`) into a new folder, for example `data/politics/release`.
2. Check that the frozen files are untouched: `git diff 4ce32ecd -- regions/common/voters_panel.toml regions/common/voters_entry.toml` prints nothing.
3. `uv run --no-project --with openpyxl --with xlrd python -I pipeline/politics_panel.py --release data/politics/release` writes `data/politics/panel/test.csv` and prints the number of elections after 2023-11-04, no result.
4. `cargo run --release -p upstream-game --example voters_entry -- regions/common data/politics/panel test | tee data/logs/voters-entry-test.log` prints K1 to K4, or "NOT JUDGED". In that case nothing is decided and the test waits.
5. Record the output here and in a validation entry, whatever it says. With K1 to K4 passed, set `elections = true` under `[coupling]` in `regions/austria/voters.toml`.

### 15.5 Amendment: the test elections come from another source (2026-12-28, committed before any result was collected)

**Why.** The first release of ParlGov with elections after 2023-11-04 is the release of 2026 (doi:10.7910/DVN/CZFMNF, CC0, in the archive since 2026-12-15, data to 2026-12-11). Harvard Dataverse answers programs with a check for robots, which this project does not go round. (The release of 2024, which section 15.4 also had in mind, ends in June 2023 and holds no test election.) The owner asked for other sources.

**What does not change.** The frozen files (`git diff 4ce32ecd -- regions/common/voters_panel.toml regions/common/voters_entry.toml` prints nothing), the program `voters_entry test`, the criteria K1 to K4, the least numbers of a judgement (20 elections, 15 countries, 80 values), the 36 countries, Austria reported apart, one run. Only the source of the elections after June 2023 changes.

**What the author knew.** The dates of the elections were looked up. No result was collected, and none was compared with an output of the model. As before, the author knows results in outline from general knowledge, so the rules below follow the published coding rules of ParlGov wherever there is one, and leave no choice by hand where possible.

**Second check.** The test on the ParlGov release of 2026 may still be run, once, when somebody has downloaded it. It is reported beside this one. This test decides the switch; if the second one fails a criterion that this one passed, the owner is told and decides.

**Period and elections.** National parliament (lower house), after 2023-11-04, to 2026-12-28. 32 elections of 27 countries are expected, and Austria 2024. The date is the last day of the vote (France: of the second round, with the votes of the first; Lithuania: of the first round), as in ParlGov.

| Source: the authority that publishes the official result | Elections |
|---|---|
| Netherlands, Kiesraad | 2023-11-22, 2025-10-29 |
| Portugal, Ministry of the Interior (SGMAI) or National Election Commission | 2024-03-10, 2025-05-18 |
| Croatia, State Electoral Commission | 2024-04-17 |
| Belgium, Federal Public Service Interior | 2024-06-09 |
| Bulgaria, Central Election Commission | 2024-06-09, 2024-10-27, 2026-04-19 |
| France, Ministry of the Interior (data.gouv.fr) | 2024-07-07 |
| United Kingdom, House of Commons Library or Electoral Commission | 2024-07-04 |
| Lithuania, Central Electoral Commission | 2024-10-13 |
| Japan, Ministry of Internal Affairs and Communications | 2024-10-27, 2026-02-08 |
| Ireland, Houses of the Oireachtas or Department of Housing | 2024-11-29 |
| Iceland, Statistics Iceland or National Electoral Commission | 2024-11-30 |
| Romania, Permanent Electoral Authority or Central Electoral Bureau | 2024-12-01 |
| Germany, Federal Returning Officer | 2025-02-23 |
| Canada, Elections Canada | 2025-04-28 |
| Australia, Australian Electoral Commission | 2025-05-03 |
| Norway, Directorate of Elections | 2025-09-08 |
| Czechia, Czech Statistical Office | 2025-10-04 |
| Slovenia, State Election Commission | 2026-03-22 |
| Denmark, Statistics Denmark or Ministry of the Interior | 2026-03-24 |
| Hungary, National Election Office | 2026-04-12 |
| Cyprus, Ministry of the Interior | 2026-05-24 |
| Malta, Electoral Commission | 2026-05-30 |
| Sweden, Election Authority | 2026-09-13 |
| Latvia, Central Election Commission | 2026-10-03 |
| Israel, Central Elections Committee | 2026-10-27 |
| New Zealand, Electoral Commission | 2026-11-07 |
| Spain, Ministry of the Interior or Central Electoral Board | 2026-11-29 |

**History.** The elections, cabinets, parties and families to June 2023 come from the ParlGov release of 2024 (CC0; the files of the repository `datasets/parlgov` with their checksums). Four elections between it and 2023-11-04 are needed as last results or for the families abroad and are collected in the same way: Spain 2023-07-23, Luxembourg 2023-10-08, New Zealand 2023-10-14, Switzerland 2023-10-22. They are not judged. Slovakia and Poland 2023 are left out, because no value of the test depends on them. Austria comes from the table of the game.

**Licence.** A source is used when it states an open licence that allows commercial use, or when the result is an official text that the law of the country leaves free, or from Wikidata (CC0). If the authority cannot be reached or refuses programs, another official body of the country or Wikidata is used for the same official figures. An election without such a source is left out, and so is the next one of its country, whose last result would be missing. The licence decides this, never the result. Wikipedia is used to find sources only.

**Rules for the votes** (codebook of ParlGov 2024, "Elections"):

1. Percent of the valid votes. Mixed systems: votes for lists. Constituency systems: votes for the candidates of a party; first preferences; first round. Where the authority gives votes only, the share is computed.
2. A list is recorded with at least 1.0 percent of the votes, or with two seats, or with one seat if it had an earlier result in ParlGov, or if it is the largest list without a seat and had an earlier result. Everything else, blank options and independent candidates included, falls to `other`.
3. A party keeps its entry in ParlGov under a new name or as legal successor. After a merger or a split the largest predecessor's entry goes on when that party had at least 75 percent of the votes of all predecessors at the last election (merger), or with the part that keeps the organisation (split). Every other part is a new party.
4. An alliance or joint list is one entry with all its votes, as in ParlGov. If it continues an alliance of the last election in ParlGov (most of the same parties), it keeps that entry. Else it takes the entry of its strongest member: the most seats won at this election, or, where the seats of the members are not published, the most votes at the last election. Votes are never divided by hand.
5. France: the labels of the ministry are the lists. A label that existed in 2022 keeps the entry it has in ParlGov; a new label goes by rule 4.

**Rules for the family.** An entry of ParlGov keeps its family. A new party gets the family of the largest predecessor under rule 3, if it comes from a merger. Else, in this order, the first that applies:

1. Its European party, or without one its group in the European Parliament: PES soc; EPP chr; ALDE, EDP and Renew lib; Greens eco; PEL, ELA and The Left com; ID, Patriots, ESN nat; ECR nat if step 2 gives nat, else chr. EFA and the Christian movement ECPM: other and chr.
2. The statements "political ideology" and "political alignment" in Wikidata on the day of collection. Each counts for one family by the words in its English label, in this order: *green, ecolog, environment* eco; *communis, marx, trotsky, socialis, left-wing populis, anti-capital, far-left* com, but *democratic socialism* soc; *social democra, labour, centre-left* soc; *nationalis, right-wing populis, national conserv, far-right, radical right, anti-immigration, identitarian, fascis* nat, but *left-wing nationalism* com and *civic nationalism* none; *christian, conservati, centre-right* chr; *liberal, libertarian* lib. The family with the most statements counts; on a tie the first in the order nat, com, eco, soc, chr, lib. *National liberalism* counts as nat by its word, *liberal conservatism* as chr.
3. None: `other`.

Agrarian, regional, ethnic and single-issue parties are `other` as in ParlGov when no step above gives a family.

**Rules for the cabinets** (codebook, "Cabinets"): a new cabinet begins with an election, a new head of government or a change of the parties. Caretakers (resigned, dismissed, technical until an election) do not count, as in section 12. Parties that only support a cabinet are not in it. A head of government without a party has no camp. Source: Wikidata or the page of the government.

**Data problems.** Errors of the table that are found before the run are corrected and written down. After the run nothing is corrected without saying so, with both results.

### 15.6 The table (committed before the test)

`pipeline/politics_test/`: `election.csv` (the lists of 28 elections with votes, shares, seats and entry), `cabinet.csv`, `new.csv` and `party.csv` (38 parties that ParlGov does not know, with family and reason), `statements.csv` (the statements of Wikidata behind them, 2026-12-28), `sources.csv` (publisher, address and licence of every source, used or not). `politics_panel.py --release data/politics/release-2024 --more pipeline/politics_test` makes `test.csv` from it.

**25 elections of 20 countries** are judged, and Austria is reported apart: more than the 20 and 15 that a judgement needs. The seven others of section 15.5 are left out, each for its source alone:

| Election | Reason |
|---|---|
| Canada 2025 | Elections Canada allows non-commercial use only |
| Australia 2025 | the pages of the Commission with the votes and data.gov.au were out of service (announced until 2027-01-04) |
| New Zealand 2026 | the sites of the Commission, the parliament and the gazette refuse programs, for 2023 too |
| Romania 2024 | the sites of the authority and the gazette refuse programs |
| Cyprus 2026 | no licence stated, and the law of Cyprus gives the government copyright |
| Malta 2026 | the site of the Commission refuses programs |
| Spain 2026 | the final result was not in the official gazette yet |

Decisions under the rules, and corrections, all before the test:

- Two faults in the words of step 2 for the families: "anti-communism" counted as communist, and Wikidata calls "far-right" *right-wing extremism* and "anti-immigration" *opposition to immigration*. Corrected in `politics_families.py`. This changes two parties: Sinya Balgariya (com to chr) and Sanseito (chr to nat).
- 19 of the 38 new parties have no statement that names a family and are `other`, among them BSW (Germany), Yashar (Israel) and Demokrati (Slovenia). Nothing was filled in by hand.
- Alliances whose seats by member are not published go to the member with the most votes at the last election: GroenLinks and PvdA (soc), AD of Portugal (PSD, which ParlGov counts as lib), Stačilo (KSČM, com), NSi with SLS and Fokus (chr), Levica and Vesna (com), Beyachad (Yesh Atid, lib). The New Popular Front of France continues the alliance of 2022, which ParlGov has under La France Insoumise (com); the United List of Latvia continues the one that ParlGov has under the Green Party (eco).
- The label UXD of France goes to the National Rally as its strongest member. DPS of Bulgaria keeps its entry with the part that kept the name.
- Seats by list in Lithuania are computed. The changes of the parties in the cabinet of Israel in 2025 rest on the press.
- Two judged elections touch an unverified point of the licence: the figures of Israel are free as facts by section 5 of its copyright act, and those of Lithuania are free of charge with the source named. Those of Ireland are under CC BY-SA 4.0, so `election.csv` keeps its rows of Ireland under that licence.

### 15.7 Result (test run once, 2026-12-28): not passed, the coupling stays off

Table: commit `cc1ee6dc`, `test.csv` with hash `5a6becbfcbc39616`. The frozen files were unchanged since `4ce32ecd`. The program had four lines changed since then for the linter (loops written with iterators, no change of meaning).

| No. | Criterion | Result | Verdict |
|---|---|---|---|
| K1 | Error at most 0.97 of the better naive rule | **0.9709** (model 5.187 points, last result 5.342, families abroad 5.356) | **failed** |
| K2 | 70 to 90 percent of the counted values in the range | 81.5 percent of 130 | passed |
| K3 | Entries within the central 95 percent | 3 seen, 3.5 expected, 1 to 7 | passed |
| K4 | Exits within the central 95 percent | 6 seen, 3.6 expected, 1 to 7 | passed |

25 elections of 20 countries, so the test is judged. K1 misses its threshold by 0.0009. A threshold fixed in advance is not moved afterwards, so the test is **not passed** and `elections` stays `false`.

Reported: range over all six camps 84.0 percent, 50 percent range 56.9 percent; within the range are 20 of 20 camps that stay away, 0 of 3 that enter, 3 of 6 that vanish, 103 of 121 that stand; log score of the entries 0.357 (plain rate 0.388), of the exits 0.139 (0.192); right sign 58 of 103; better than the naive rule in 89.8 percent of the samples of countries. Austria 2024 alone: model 4.81 points, last result 5.69, families abroad 4.79.

### 15.8 Why K1 failed (made after the test, no evidence for a new rule)

`voters_diagnosis` prints these numbers; it fits nothing.

- **A few large upheavals weigh as much as all the rest.** Hungary 2026 alone costs 1.66 points against the last result, spread over 25 elections 0.07 points; the threshold was missed by 0.005 points. The model took votes from the camp of the government, but the winner is of the same camp (a new party of the family chr), so the camp grew from 54 to 92 percent. Camps cannot show a change inside a family. Without Hungary the ratio would be 0.965. That is no result: nobody may take out an election after the test.
- **The third camp rose by 5.5 points on average, the model gave it 0.9.** In the choice set the mean change was 0.8. The effect of the families abroad has the right sign (without it the ratio is 0.995), but it is small.
- **The camp com goes the wrong way**: right sign in 28 percent of 18 cases, and a larger error than the last result, as in the hold-outs (49 percent of 120). In the choice set the model moves it up by 0.4 points on average, and in fact it fell by 0.2. That is the upward drift of small camps known from section 19 (the KPÖ in long campaigns), here in the point forecast. The pull towards the own mean does it. Without the pull the ratio of the test is 0.970, so the pull was of no use here.
- **Incumbency and the economy held**: without them the ratio is 0.988 and 0.975.
- **The test is weak.** The model has 0.954 on the choice set (without Austria) and 0.950 on the hold-outs. If 25 elections are drawn from these sets, only 58 and 68 percent of the draws stay at or below 0.97. A failure therefore does not show that the model has become useless, and a pass would not have shown much either. This was not worked out before the protocol was fixed; it should have been.

### 15.9 Fourth round: protocol (2026-12-28, committed before any new fit)

**What is spent.** The 25 elections of section 15.7 and hold-outs A and B. They now belong to the fitting set. The candidates below were chosen with section 15.8 in view, so no number on this set is evidence for them.

**Fitting set.** All elections of `test.csv` (hash `5a6becbfcbc39616`): 36 countries to 2026-10-27, from the CC0 release of ParlGov 2024 and `pipeline/politics_test`. The provisional copy is not used any more. Austria is in it with all its elections.

**Start:** the form of section 12.1 (pull in points with half-life 8, incumbency, economy, families abroad in logarithms), fitted again. **Candidates**, a closed list:

| Candidate | Form | Prior | Reason |
|---|---|---|---|
| Small camps | the pull has a second slope for camps with a last share below 5 percent | 0.2, 0.2 | the camp com |
| New camps | an effect on a camp that has stood at one or two elections in a row | 0, 0.1 | they have no own mean yet |
| Third camp abroad | a second slope of the families abroad for the camp nat | 0.5, 0.5 | the third camp |
| Age of the evidence | weight of an election in the fit halved every 40 or every 20 years | | voters move more today |

**Choice.** As in section 12: mean error with each country left out; the candidate with the largest gain is added; stop when the gain is below 0.3 percent of the error of the last result.

**Chance.** The form with its mean kept, `exp(d z - d^2 / 2)`, by section 19. This is set, not chosen. The rule for entry and exit and the grid of the range are those of section 15, fitted again on this set.

**Criteria.** K1 to K4 are unchanged, 0.97 included. New is

| No. | Criterion | Threshold |
|---|---|---|
| K5 | Long runs, no unseen data needed: from the last result of every country 25 elections in a row (200 draws; the largest camp governs alone for full terms; no change of the economy or abroad). Mean share of each of the six camps over all countries at the end | between the lowest and the highest mean of a decade (1950s to 2020s) in the table, with 2 points on either side |

K5 is computed once at the freeze. If it fails, that is reported, the test still takes place, and the coupling may not be switched on with this form.

**The unspent test.** Elections of the 36 countries that are not in the fitting set: the seven of section 15.6 without a usable source (Canada and Australia 2025, Romania 2024, Cyprus, Malta, New Zealand and Spain 2026), and every one after 2026-12-28. The ParlGov release of 2026 should have the first seven under CC0. No output of a model was compared with any of them. (Raw figures of the votes in Cyprus and the seats in Australia lie in a scratch folder outside the repository, from the collection for section 15.6.) New Zealand and Spain need their elections of 2023 as last results.

**Judged** once, with the first 20 elections of 15 countries and 80 values, as before. Seven are there; the rest are the elections of 2027 and, by the usual terms, some of 2028. Austria is reported apart. A model that is as good as on the older sets passes K1 with a chance of about 60 percent only (section 15.8). The protocol accepts that; the threshold is not lowered after a failure.

**Second check of the third round.** The run of the model of section 15 on the ParlGov release of 2026 (section 15.5) is still open. It cannot switch the coupling on: section 15.5 says that the test of 15.7 decides.

### 15.10 Fourth round: choice and frozen values (2026-12-28, committed before any test)

Protocol: commit `67a2508a`. Program: `voters_entry fourth`. Table: `regions/common/voters_fourth.toml`, frozen with the commit that adds this section. 614 elections of 36 countries, each country left out:

| Form | Mean error, points |
|---|---|
| Last result | 3.998 |
| Form of section 12.1, fitted again | **3.827** (0.957 of it) |
| with a pull of its own for small camps | 3.827 |
| with an effect on new camps | 3.832 |
| with families abroad of its own for the third camp | 3.829 |
| with older elections at half weight after 40 years, 20 years | 3.828, 3.830 |

**None of the candidates helps**, so the form stays. The three weak points that section 15.8 names are not cured by these terms. The effects are close to the old ones: pull 0.159, head of government -0.084, partner -0.149, unemployment -0.046 a point, families abroad 0.292; growth and inflation almost nothing.

Entry and exit: 138 entries seen and 140 expected, 110 exits seen and 116 expected. The range holds 78.0 percent of 2,785 counted values and 83.4 percent of all six camps (stand 2,056 of 2,537, enter 42 of 138, vanish 74 of 110). Deviation 0.140 in 1990, 9.6 percent more per decade, 1.62 times as large in the young democracies.

**K5, long runs: passed.** Mean share after 25 elections over all countries, percent, and the lowest and highest mean of a decade (2 points allowed on either side):

| | soc | chr | nat | eco | lib | com |
|---|---|---|---|---|---|---|
| After 25 elections | 22.4 | 29.0 | 10.7 | 5.9 | 13.3 | 8.3 |
| Record by decade | 19.7 to 34.9 | 27.3 to 41.7 | 1.3 to 16.4 | 0.0 to 4.6 | 10.7 to 14.8 | 4.7 to 7.5 |

eco and com still end above the record, within the allowance. Whether the KPÖ in long campaigns of the game stays small was not measured: the game reads the third model, and only behind the switch.

**What this means.** With these causes the gain over the last result is about 4 percent, and K1 asks for 3. Two rounds of additions have not raised it. A test with 20 to 30 elections therefore stays close to a coin toss, whatever is tuned. More elections or a new kind of evidence would change that, not another form of the same causes.

**How to run the test** (once, when section 15.9 allows it):

1. Download the ParlGov release of 2026 by hand (doi:10.7910/DVN/CZFMNF) or a later one into a new folder, and keep `data/politics/panel/test.csv` as it is (hash `5a6becbfcbc39616`).
2. `git log --oneline -- regions/common/voters_fourth.toml` shows one commit.
3. Write the new table as `data/politics/panel/next.csv`: run `politics_panel.py --release <folder>` on a copy of `data/politics` and take its `test.csv`.
4. `cargo run --release -p upstream-game --example voters_entry -- regions/common data/politics/panel next | tee data/logs/voters-next-test.log`. It takes only the elections that are not in `test.csv` by country and date, and prints K1 to K4. With fewer than 20 elections, 15 countries or 80 values it prints only these numbers and stops, so nothing is spent.
5. A pass allows the switch only after `coupling.rs` reads `voters_fourth.toml` and the campaigns are measured again.

## 16. Elections of the game by the model (built 2026-12-27, behind a switch that is off)

Switch: `[coupling] elections` in `regions/<region>/voters.toml`. Rules: `regions/common/voters_coupling.toml`. Code: `voters/coupling.rs`, `voters/president.rs`, `politics/formation.rs`. State: `CountryState::elections`, absent when off. Report: `TurnResult::elections`.

**When it runs.** Only in a campaign or scenario with camps. "Simple elections", the sandbox, free play and the levers `UPSTREAM_DEV_*` of `docs/modules/society.md` keep their meaning: with simple elections or a kept office the old draw decides. A save without the field keeps the old draw to its end.

| Question | Rule | Kind |
|---|---|---|
| Result of an election | the frozen model of section 15 (`voters_panel.toml`, `voters_entry.toml`): prediction, entries and exits, chance with heavy tails. The states use their own rule (section 15). Nothing is fitted here | model |
| Economy | growth, unemployment and inflation of the game once it has a year of them, before that the record | model |
| Water policy | the share of the player's party is multiplied by `exp(0.10 x (approval - 50) / 50)`, approval as the mean of the interest groups | rule of the game, no estimate |
| Seats | D'Hondt with the threshold of 4 percent; 165 seats before 1971, 183 after. The start has the real seats of the record (`seats.csv`) | law, record |
| Who leads the next government | the party with the most seats, with a chance of 92 percent (22 of 24 elections), else the second | record |
| Partners | agreement on the water laws, plus a bonus for parties that governed together in the record; two partners when one does not suffice | rule of the game |
| "Won" | the player's party leads the government. A smaller party can join as junior partner through the offers of `coalition.rs` | rule of the game |
| Federal President | the office holder may stand once more; candidates of the parties from 5 percent; two rounds. **The model for it could not be judged** (four second rounds in the record), and the window says so | estimate |
| Random numbers | a stream of its own. The old draw is still taken and thrown away, so weather and events stay as they were | |

**How much water decides.** The player sees the part of the water policy in points after every election. Measured over 1,800 elections for each row (300 seeds, six elections from 1995, approval held constant):

| Approval | Effect of water, points | Typical move of the party, points | Part of the variance |
|---|---|---|---|
| 45 or 55 | 0.2 | 6.5 | 0.1 % |
| 40 or 60 | 0.4 | 6.5 | 0.4 % |
| 30 or 70 | 0.9 | 6.5 | 2 % |
| 0 or 100 | 2.0 to 2.3 | 6.5 | 10 to 12 % |

There is no open estimate for water policy in a national vote. The upper bound is the flood relief of 2002 in Germany, worth about 7 points in the flooded constituencies alone (Bechtel and Hainmueller 2011). The consequence is wanted: a good water policy does not keep the player in office, and a bad one rarely costs it.

**Positions of the parties** (`positions.toml`) are derived: a party wants what the interest groups that vote for it want. The shares come from the election of 2024 and from the elections to the chambers. The table quotes no programme and states no party's opinion on a law.

**Time.** 0.3 ms for each season in the debug build, elections included (240,000 seasons in 73 s).

**Losing office** (six campaigns to 2100, three passive and three steady, validation 2026-12-27-19-voter): the player's party loses the lead in 60 percent of the elections, against 24 percent with today's draw, and spends 51 percent of the seasons in opposition, against 13 percent. The score of 2100 moves by +0.1 to -2.8 points. No score, grade or target was changed.

### 16.1 Decisions

| Decision | Reason |
|---|---|
| Off by default | the protocol of section 15 asks for a passed test, the decision of section 21 also for K6 |
| The effect of water is far smaller than in today's draw | realism before scores: today approval alone decides whether the player stays |
| A draw that moves more than 45 percent of the votes is drawn again | no election of the record moved more; the heavy tail of the fitted chance has no end |
| The deviation stops growing in 2023 | the growth was fitted to 2023; carried on to 2100 it gives nonsense |
| Simulated errors do not feed the deviation of a camp | they are draws of the same rule and would let the range run away |
| State elections change no office and no capital | the player governs the nation; their results feed the model of the states and are news |
| The term is the one of the time (four years until 2007) | the election of 1949 was followed by one after four years |
| No rule excludes a coalition (no "cordon sanitaire") | such a rule would state something about real parties that no table supports |

### 16.2 Limits

- The model failed one of the four criteria of its test (section 15.7), and a campaign to 2100 leaves every record.
- Camps contain their offshoots, so a party of the game can stand for two lists of the record.
- Small camps drift upwards in long runs: the communists reach 9 to 10 percent (median) in runs of a century from 1961, against 0.5 percent in reality. The cause is the form of the frozen chance (section 19).
- The positions of one time stand for all years. The mayors by party are known from a search result only; the shares of the environmental group are set.
- The seats ignore the regional constituencies.

## 17. The player's party (built 2026-12-27, with the switch of section 16)

At the start of a campaign the player chooses (`RunSetup::party`): the party of the head of government (default), another party with seats, a split from one, or a party founded outside parliament. **No bonus anywhere.** The own list stands in national elections only.

**A split.** Ten splits and new lists with sitting deputies are in `splits.csv`, 1966 to 2020, each with its source: DFP, LIF, BZÖ (nation, Styria, Vienna, Carinthia), Liste Pilz, FLÖ, FPS and Team HC. Line of the logarithm of (share of the split / last share of the origin): `-2.67 + 2.20 x (part of the deputies who left)`, deviation 1.15. The part of the deputies is drawn from the seven splits without the party leadership (1 to 43 percent). The part of the votes that the origin alone loses has no open estimate for all splits: **marked range, 30 to 80 percent**. The rest comes from all lists in proportion.

**From outside.** The entry rule for lists without a known founder (section 2.4).

| Chance to win seats at the first election | 1950 | 1975 | 1992 | 2010 | 2025 |
|---|---|---|---|---|---|
| Split from the largest party | 53 % | 57 % | 56 % | 39 % | 37 % |
| Split from a party below 10 percent | 5 % | 7 % | 9 % | | 10 to 12 % |
| Founded outside | 0.7 % | 1.8 % | 1.0 % | 1.3 % | 1.8 % |

Three of the five national splits of the record won seats. The founding is an invented event: its sentence names parties and a number of deputies, never a person (section 14). A new party cannot take the name of a real one, nor the family name of a person of the tables; a common word that is also such a name ("Klima" as a word of its own) is refused too.

### 17.1 Interface for a view

`sim/upstream-godot/src/elections_api.rs`. Every dictionary is empty when the switch is off or the run has simple elections.

| Accessor | Gives |
|---|---|
| `party_choices(regions, region, year)` | `parties` by seats (`id`, `name`, `long`, `share`, `seats`, `governs`, `leader`, `split`), `outside`, `error` |
| `party_refused(regions, region, party, name)` | why the choice cannot stand, else "" |
| `election_names()` | proper names for `Language.add_names` |
| `elections()` | `party` (`id`, `name`, `founded`), `last` (national: `year`, `season`, `lists` with `share`, `before`, `expected`, `seats`, `own`; `water` in points), `states`, `president` (`text`, `year`, `name`, `rounds`), `chancellor` |
| `election_outlook()` | `year`, `season`, `lead` (chance to lead the next government), `lists` with `p10` to `p90` |
| `state_elections()` | per state `id`, `name`, `year`, `season`, `next_year`, `next_season`, `head`, `lists` with `share`, `seats` (-1: unknown), `p10` to `p90` |

| `politics()` | with real parties also `office`: `player`, `holder`, `since`, `handover`, `own_seasons`, `seasons`, `when`, `works` (`name`, `count`, `meur`, `reason`), `with_offer`, `campaign` (`capital`, `now`, `after`, `votes`, `planned`, `refused`) |
| `plan_politics({kind = "election"})`, `unplan_politics` | the election campaign of the own party |
| `quote_policy(id, level, choice)` | for a proposal also `blocks` (`name`, `seats`, `chance`, `governs`, `veto`), `own_votes`, `petition` |
| `treasury()`, `run_status()` | `administers`: the player runs the water administration (always true without real parties) |
| `debrief()` | `office`: `yours`, `seasons`, `safe_percent`, `ecology`, `debt_percent` for the seasons with and without the administration |

`configure_run` takes `party` ("" , a camp, `split:CAMP`, `outside`) and `party_name`.

Screens built: the choice under New game (`party_choice.gd`), the last result, the spread of the next election and the President in the window Politics (`election_result.gd`). Shots 71 to 82 of `frontend/tools/design_shots.sh`, with `UPSTREAM_REGIONS` on a copy of `regions/` with the switch on. Not built: a map of the state elections and an own screen on election day.

Tests: `voters/coupling_tests.rs` (rules, saves, persons), `actions/elections_tests.rs` (start, names, messages in German, free play).

## 18. Names of the parties by date (built 2026-12-27)

`regions/austria/politics/names.csv`: 26 rows with camp, kind, first day, day after the last, short and long name, how exact the date is, source. Code: `voters/names.rs`, `Voters::party_at`. The rows of kind `party` follow each other without a gap in every camp and give the name that the game shows; rows of kind `list` record offshoots, joint lists and names on a ballot. The game does not show those, except that no new party can take one of these names.

| Camp | Names shown |
|---|---|
| soc | SPÖ, Sozialistische Partei Österreichs; from 1991 SPÖ, Sozialdemokratische Partei Österreichs |
| chr | ÖVP throughout ("Die neue Volkspartei" of 2017 to 2022 was an appearance, not the official name) |
| nat | from March 1949 VdU; from April 1956 FPÖ |
| eco | from March 1982 VGÖ/ALÖ (two lists); from November 1986 GA; from 1993 GRÜNE |
| lib | from February 1993 LIF; from October 2012 NEOS (both stood together in 2013 and merged in January 2014) |
| com | KPÖ throughout. The names on the ballot of 1949, 1953, 1956 to 1966 and 2017 are rows of kind `list` |

| Decision | Reason |
|---|---|
| Before its first row a camp is called "Independent list", "Green list" or "Liberal list" | the model can let a camp enter before its party existed; the name of a later party would be wrong, an invented one would look real |
| Every election keeps the name of its own time, a spread of the next election has the name of today | the player must not read a change of name in advance |
| The names of the texts are set when a season ends and when a save is loaded, not stored | a save holds camps only, so old saves get the right names |
| After the record the last name stays | the game invents no change of name |
| Only names of kind `party` are shown | two offshoots carry the family name of a person ("Liste Peter Pilz", "Jetzt – Liste Pilz"); section 14 |

Gaps: the day of the renaming of the SPÖ in 1991 and of the Greens in 1993 was not found (the table takes 1 July). BZÖ, FPK and Team Stronach are in the table; the camp `nat` keeps the name FPÖ while its votes contain those of the BZÖ, and Team Stronach is among the small lists.

A test holds that every leader in `persons.csv` led a party that has a name at that time, and that no name the game shows contains the family name of such a person.

## 19. State elections, the drift of small camps, positions by date (2026-12-27)

**State elections in the window Politics.** One row for each of the nine states: year of the last election, its three strongest parties, year of the next. The open state shows all its parties with the last result, the seats (only for elections of the campaign: the record has no seats of the states) and the spread of the next election from 200 draws of the frozen rule of section 15. The spread takes the nation as it stands today; a national election before that of the state is not simulated. It draws nothing from the campaign.

**Why small camps drift upwards.** Measured with 150 seeds from 1961, the share of the camp `com` at the 27th national election (median):

| Variant (experiment, not in the game) | Share |
|---|---|
| as frozen | 10.1 % |
| no random walk of the families abroad | 9.4 % |
| no chance at all | 6.6 % |
| the same chance with its mean kept: `exp(d z - d^2 / 2)` | 1.0 % |

The chance multiplies a share by `exp(d z)` with `d` proportional to `sqrt((1 - p) / p)`. That form keeps the median of one election and raises the mean, by 1 to 1.5 points for a small camp. In one election this does not matter, and the tests of sections 8 to 15 judge one election. In the game each result is the start of the next, so the surplus adds up over 28 elections. The rest comes from the losses of governing parties and from the pull towards the mean, which both feed small camps.

The adapter of section 16 has no part in it, and the model is frozen until its test. It stays as it is. **Proposal for the next freeze:** the chance with its mean kept, fitted again, and a check of iterated runs in the protocol (share of each camp after 25 elections within the range of the record). The correction alone, without a new fit, is not enough: it moves the median of the third camp to 2 percent.

**Positions by date: not built.** No source was found that says what the parties wanted on water laws at a time and that can be shipped. The Manifesto Project (share of the environment in programmes since 1945) allows no redistribution without written consent. For the Chapel Hill Expert Survey (environment, since 1999) and ParlGov no licence text was found on their pages. V-Party (from 1970) asks only whether the environment matters to a party; its codebook reserves all rights, and the licence of the parent project (CC BY-SA 4.0) is not stated for it. `positions.toml` therefore keeps the positions of one time.

## 20. Play in opposition (design and build, 2026-12-27, behind the switch of section 16)

Decision of the owner: the player runs the water administration only while the player's party is in government. Until now the player kept works, research, treaties and enforcement at all times and only lost the laws. With real parties and the frozen model a party is out of office for about half of a campaign, so this is half of the game.

### 20.1 Who holds the water administration

| Role of the player's party | Water administration |
|---|---|
| leads the government | the player. The party that forms the government claims the portfolio (decision of the owner) |
| junior partner | the player only if the party holds the water portfolio by the rule below; else laws by proposal, with the bonus of a partner, and no works |
| opposition | the government |

**Rule of the portfolio.** The party of the coalition for which water law matters most to its voters holds it: the largest sum of its shares among the farmers and among the utilities (`positions.toml`). Portfolios go to the parties that stress their subject (Bäck, Debus and Dumont 2011, European Journal of Political Research 50). Checked against the ministers of agriculture and water since 1945 (`water_ministers.csv`): the rule names the party of every minister who had one. One case departs from the record: a head of government from the SPÖ with the ÖVP as partner left the portfolio to the ÖVP (1987 to 2000, 2007 to 2017). Where the player leads, the decision of the owner comes first; the player would otherwise lead a government and have no part in the game.

### 20.2 What the government does

It runs a default policy that is cheap to compute and explains itself:

- **Laws:** the programme of the governing parties, as before (`agenda.rs`). A government answers a debt of the fund by a change of its programme (drop the repeal of a levy, cut spending, bring a levy or a tariff to a vote), until now once in a term. When the fund owes more than the limit below, it does so every year. Without this it stopped building at its limit and let the debt grow to a multiple of it (first measurement of the six campaigns: 13 billion EUR in 2094 in one run).
- **Works:** once a year, in spring, from the budget rule of the steady strategy: 48 percent of the distance between the debt and the limit of 0.3 percent of the output (the strategy takes 15 percent every season). First the duties of any government (treatment where there is none, wells or a reservoir where the supply fails more than 3 percent of the demand, wastewater plants), by people per euro as in the steady strategy; buffer strips beside them. The weight of rivers follows the governing parties: 1 plus a tenth of the points that the minimum flow of rivers would bring their voters, between 0.5 and 2.
- **Upkeep** in full. Enforcement, treaties and running research go on. Each year it may start one piece of research that the world has known for five years (`start.knowledge_lag_years` of `modes.toml`).
- **Climate summits:** it pledges nine tenths of the cut that the trend of the last five years gives, as the steady strategy does.
- River restoration is left out: the search for the best set of works for a reach takes most of the time of the steady strategy.

The window Politics lists what it ordered, by kind, with the sum and the reason.

### 20.3 What the player does in opposition

| Means | Rule | Reason |
|---|---|---|
| Propose a law | any law, half of the capital of a law, one vote. The parties vote as blocks: the government as one, each other party for itself. The chance of a block is that of a motion before (`opposition.rs`), from what its voters and the country want; a partner that would lose more than the tolerance of the programme blocks the government. The law passes when the blocks that agree have a majority of the seats with the player's. What passes is the compromise of 60 percent, as before | the game shows how each party would vote, and a government without a majority can be outvoted |
| Too few seats | below the number of members that a motion needs (five, eight before 1988: rules of procedure of the National Council, section 26) the proposal is a petition of the people: full capital, same vote, without own votes | a new party needs something to do; the petition is Article 41 of the constitution (recalled, not read) |
| Fight a bill, trade votes, campaign in a group | as before | |
| Election campaign | in the last four seasons before an election, once a season: 10 capital for 5 points of approval on the path of section 16 (water policy to votes), half of it lost each season, at most 10 points. Ten points are 2 percent of the share, 0.4 to 0.6 points for a party with 20 to 30 percent. Open to a player in government too | **rule of the game.** Persuasion by campaigns in general elections is near zero (Kalla and Broockman 2018, American Political Science Review 112: 49 field experiments, mean effect zero) and what there is fades. The ceiling stays inside what section 16 allows water policy as a whole |

**Capital.** In opposition the capital grows with what the country holds against the government's water policy: the mirrored approval, 100 minus the mean, at the half rate that applied before. A government whose water policy is liked leaves the opposition little weight.

**Votes.** The effect of the water policy (section 16) goes to the party that holds the administration at the election, not to the player: voters judge who governed (retrospective voting, Healy and Malhotra 2009, recalled). A party in opposition moves by its campaign only.

What the proposals can reach (`report_proposals`, approval 50, 26 changes of laws to their lowest or highest level, parties out of office between 1950 and 2024): against a government with a majority 10 to 15 changes have a chance above 10 percent and 11 or 12 one above 30 percent (one case of 1971 with six seats only 2); against a single party without a majority all 26 have a chance above 10 percent. Cheap water passes most easily, laws against the farmers fail while their party governs. The ceiling of 0.7 for a block is the old rule of the game; a share of adopted opposition motions of the record was not found, so the level of these chances is a game rule and no estimate.

### 20.4 Change of office

- Works under construction go on: the contracts bind the state. Reserve, debt, stations, knowledge and treaties belong to the country and stay. Open orders of the player lapse.
- The handover is an event with a message and a story in the newspaper: who takes over, debt or reserve, works under construction.
- The player gets everything back in the season after an election that brings the party into government, or on joining as junior partner with the portfolio, and finds what the government left.
- An offer to join a government is open for one season, as before. During it the old administration has ended and the government acts, unless the player has ordered to accept.

### 20.5 Score and defeat

**The score stays as it is: the water of the country over the whole run.** Reasons: the river does not know who governs; a score of the own seasons alone would reward leaving office before a drought; and scores, grades and targets are not to change. The debrief says how many seasons the player ran the water administration and gives the means of safe water, ecology and debt for both parts, so the player sees the difference.

A disaster under another government (unrest, Day Zero, a long epidemic) does not end the run: that government falls and an early election follows within a year. Under the player it ends the run as before.

### 20.6 Code

`politics/office.rs` (who administers, portfolio, vote, campaign, change of office, fall of a government; state in `voters::coupling::State::office`, absent in older saves), `actions/government.rs` (refusal of orders, works of the government, view, texts, stories), rules `[campaign]`, `[motion]` and `[government]` in `regions/common/voters_coupling.toml`. All orders of the administration pass `Campaign::need_office`. Without `CountryState::elections` every function returns what held before. Shots 78 to 82 of `frontend/tools/design_shots.sh`.

Limits: the government builds no river restoration, signs no new treaties and changes no enforcement; its works do not differ between parties except by the weight of the rivers; the petition of the people has no threshold of signatures; a government falls by a disaster only, or by the rules for coalitions of the player.

## 21. The switch stays off until a model passes K6 (decisions of the owner, 2026-12-28)

**The test result is unchanged: not passed.** On 25 elections of 20 countries that no table of the project had contained, the model frozen at `4ce32ecd` missed K1 (error 0.9709 of the better naive rule, at most 0.97 allowed, so by 0.0009) and passed K2 (81.5 percent of the results in the 80 percent range), K3 (3 entries, 3.5 expected) and K4 (6 exits, 3.6 expected). See section 15.7.

**Two decisions on the same day.** First the owner decided to switch the coupling on all the same, because ranges, entries and exits matter for play and those held. Six campaigns with the switch on then showed a drift over the decades: after 2075 the camp eco lay above the 90 percent quantile of the record in 60 percent of the elections, com above the 75 percent quantile in 57 percent, and chr far below its usual level (section 22). As accuracy of the simulation comes before play, the owner then decided: **off by default until a model passes K6.** No criterion was changed.

| Question | Answer |
|---|---|
| Which model holds the elections when the switch is on | the one that was tested: `voters_panel.toml` and `voters_entry.toml` as frozen at `4ce32ecd` |
| What of the fourth round (section 15.10) | `voters_fourth.toml` is untested and still read by no part of the game. K1 to K5 stay its bar, 0.97 included |
| What the player reads with the switch on | the window Politics says that the ranges held on 25 unseen elections, that the forecast was not better than a simple rule by the margin asked for, that the model failed its test, and that small parties grow too large over many decades. With the switch off none of it appears |
| Why an election went as it did | the window Politics splits the last national result by party into office, economy, families abroad, return to the usual level, water policy and chance (`Held::causes`). The parts add up to the change. The news of the day are not a cause in the model: they are part of chance, and the window says so |
| What the news report with the switch on | which party forms the government (`election_held`), without a person |
| How offices are filled after the record | by party: heads of government after the first national election of a campaign, party leaders after the start and Presidents of a term that the record does not have carry no name |
| Which runs | with the switch on: new campaigns and scenarios with elections. "Simple elections", the sandbox, free play and `UPSTREAM_DEV_KEEP_OFFICE` work as before |
| A save of a run begun with the coupling off | keeps the single draw and the camps without real names to its end, whatever the switch says now. The save decides (`CountryState::elections` is absent), not the table |
| A save of a run begun with it on | goes on with the model, also if the switch is off later |

**Known limits.** The forecast knows little more than the last result. Small camps drift upwards in long campaigns (section 19). A new party of a family that already stands cannot be told from it: the camp holds both, so a change like that of Hungary in 2026, where a new party beat the governing one of its own family, cannot happen in the game except through the party of the player.

## 22. Long runs of the frozen model against the record (2026-12-28)

Priority of the owner: accuracy of the simulation comes first, play second. A camp that drifts out of the record in a long campaign is therefore a defect of the model. No frozen value is changed here; this section measures the drift and fixes a criterion for the next freeze.

### 22.1 Protocol for the next freeze: criteria on long runs

Written after the six campaigns with the frozen third model had been seen and before any long run of the fourth model was compared with these limits. The statistic was chosen by its power on the record alone.

**Record.** `test.csv` (hash `5a6becbfcbc39616`): 688 elections of 37 countries, 1945 to 2026, all with equal weight.

**K6, all countries, judged.** From the last result of every country 38 elections in a row (about 150 years), 200 draws each, the largest camp governing alone, no change of the economy or abroad, as in K5. Statistic: the mean share of each of the six camps over the elections 20 to 38. It must lie in the band below for **every** camp. The band is the mean of the record with the quantiles 0.42 and 99.58 percent of 2,000 samples of whole countries, so the chance of a false alarm is at most 5 percent over the six camps.

| | soc | chr | nat | eco | lib | com |
|---|---|---|---|---|---|---|
| Mean of the record, percent | 29.3 | 36.5 | 5.2 | 2.5 | 12.5 | 6.4 |
| Band | 24.7 to 33.9 | 30.5 to 42.4 | 3.0 to 8.2 | 1.5 to 3.6 | 8.1 to 18.2 | 3.7 to 9.5 |
| Power: odds of the camp halved | 1.00 | 1.00 | 0.24 | 0.55 | 0.40 | 0.42 |
| Power: odds times 1.5 | 0.98 | 0.87 | 0.40 | 0.60 | 0.44 | 0.41 |
| Power: odds doubled | 1.00 | 1.00 | 0.91 | 0.99 | 0.93 | 0.95 |

So K6 finds a camp that doubles, and misses a small camp that grows by half more often than not. The record of 37 countries allows no sharper test: the Kolmogorov distance of the two distributions finds a doubled camp com in 59 percent of the samples, the share of elections above the 75 percent quantile a doubled camp eco in 20 percent.

**K7, Austria in the engine of the game, judged.** 300 seeds from 1950 to 2100. The mean share of each camp from 2025 on must lie between the 5 and the 95 percent quantile of the means of the countries of the record since 2000. One country may differ from the mean of all, so this band is wide and its power is low; it finds only gross drift.

**Reported beside them:** the share of elections above the 50, 75 and 90 percent quantiles of the record by camp and quarter century.

**Limit of both.** They ask whether the future of the model looks like the record of 1945 to 2026. The record has trends of its own (soc and chr fall, nat and eco rise), and a future that goes on with them would leave the band for good reasons. A failure is a reason to look, and a new form may not be tuned until it passes K6 and then be judged by K6 alone: K1 to K5 stay.

### 22.2 Results: both models fail K6, both pass K7

The limits of section 22.1 were not altered. `voters_entry long` for K6, the report test `report_every_election_of_long_runs` (300 seeds from 1950, the engine of the game) for K7.

| Mean share, percent | soc | chr | nat | eco | lib | com | Result |
|---|---|---|---|---|---|---|---|
| K6 band | 24.7 to 33.9 | 30.5 to 42.4 | 3.0 to 8.2 | 1.5 to 3.6 | 8.1 to 18.2 | 3.7 to 9.5 | |
| K6 third model | **17.3** | **19.0** | **11.9** | **9.6** | 13.2 | **11.1** | **failed** |
| K6 fourth model | **22.2** | **28.5** | **10.8** | **6.1** | 13.2 | 8.6 | **failed** |
| K7 band | 11.4 to 38.2 | 9.5 to 57.6 | 0.0 to 18.7 | 0.1 to 11.7 | 0.3 to 32.9 | 0.0 to 18.1 | |
| K7 third model, Austria 2025 to 2100 | 24.3 | 26.7 | 14.7 | 6.2 | 6.9 | 12.0 | passed |
| K7 fourth model, Austria 2025 to 2100 | 33.9 | 37.0 | 13.1 | 3.3 | 5.8 | 6.5 | passed |

K7 says little: its band is wide, as section 22.1 states.

**Share of elections above the 75 and the 90 percent quantile of the record** (25 and 10 percent expected), Austria, 300 seeds, by quarter century:

| | | soc | chr | nat | eco | lib | com |
|---|---|---|---|---|---|---|---|
| Third model | 1950 to 1974 | 35, 9 | 27, 4 | 80, 24 | 2, 1 | 1, 0 | 16, 2 |
| | 1975 to 1999 | 34, 11 | 15, 3 | 64, 32 | 15, 7 | 3, 0 | 33, 8 |
| | 2000 to 2024 | 21, 7 | 10, 3 | 67, 40 | 32, 18 | 4, 1 | 42, 16 |
| | 2025 to 2049 | 17, 6 | 7, 2 | 67, 41 | 36, 23 | 8, 2 | 49, 23 |
| | 2050 to 2074 | 14, 5 | 7, 2 | 67, 40 | 43, 29 | 8, 2 | 52, 27 |
| | 2075 to 2100 | 9, 3 | 6, 1 | 66, 41 | 46, 31 | 10, 3 | 52, 27 |
| Fourth model | 1950 to 1974 | 43, 11 | 31, 5 | 74, 25 | 2, 0 | 1, 0 | 11, 1 |
| | 1975 to 1999 | 50, 22 | 26, 4 | 59, 28 | 8, 3 | 2, 1 | 19, 6 |
| | 2000 to 2024 | 42, 20 | 27, 8 | 58, 34 | 15, 8 | 5, 2 | 21, 8 |
| | 2025 to 2049 | 40, 22 | 26, 10 | 53, 34 | 20, 12 | 8, 3 | 25, 12 |
| | 2050 to 2074 | 39, 22 | 28, 11 | 49, 33 | 21, 14 | 9, 3 | 26, 12 |
| | 2075 to 2100 | 38, 21 | 27, 10 | 49, 33 | 24, 16 | 11, 4 | 25, 11 |

- The drift of the third model is real: com and eco rise and soc and chr fall in every quarter century.
- **The fourth model removes the drift of com and chr in Austria and nearly that of eco.** nat stays high in both, but the record of Austria itself has a strong third camp from the start.
- The six campaigns had shown eco above the 90 percent quantile in 60 percent of the late elections. 300 seeds give 31 percent: the direction was right, the size came from six runs.

### 22.3 Why the camps drift

Austria, mean share from 2075 on, percent, one cause taken out at a time:

| | soc | chr | nat | eco | lib | com |
|---|---|---|---|---|---|---|
| Third model | 22.4 | 25.8 | 14.7 | 6.9 | 7.6 | 12.3 |
| chance with its mean kept | 35.3 | 38.9 | 11.8 | 4.0 | 3.7 | 6.0 |
| no wear of office | 24.8 | 27.0 | 13.9 | 6.7 | 8.1 | 11.4 |
| families abroad stand still after the record | 22.3 | 25.5 | 15.1 | 7.2 | 7.6 | 11.8 |
| no entries | 29.8 | 33.6 | 14.8 | 0.0 | 0.0 | 9.3 |
| no exits | 20.6 | 23.9 | 14.8 | 7.9 | 9.9 | 13.5 |
| no pull to the own mean | 17.5 | 19.4 | 15.4 | 10.2 | 11.1 | 13.5 |
| Fourth model | 33.2 | 36.7 | 13.0 | 3.8 | 6.6 | 6.4 |
| no pull to the own mean | 23.6 | 28.5 | 17.3 | 7.7 | 9.8 | 12.1 |

1. **The main cause is the form of the chance**, which keeps the median of a share and so raises its mean (section 19). With its mean kept, the third model ends almost where the fourth does.
2. **The pull is what holds the camps**, and it is weak: 15 to 16 percent of the distance at an election, and only to the camp's own mean, which wanders with the camp.
3. Entries feed eco and lib, which start at zero in Austria. Wear of office adds little. The random walk of the families abroad after the record adds next to nothing, against what was expected.
4. No term in the model is a trend of time that runs on for 150 years, except the deviation, which grows by 9 percent per decade.

**A pull that both models lack.** In the record the change of a standing camp follows the distance to its own mean with 0.08 and, beside it, the distance to the usual level of its family in all countries with 0.09 (5 to 95 percent of samples of countries: 0.07 to 0.12). Least squares on `test.csv`, made after the results above.

### 22.4 A weakness of K6, found after the measurement

The mean of the last result of the 37 countries is soc 20.9, chr 29.7, nat 14.4, eco 5.3, lib 13.6, com 6.0. **Four of the six lie outside the band of K6 already.** The band is the mean of 1945 to 2026, while the runs start from today. A model in which nothing drifts would fail K6; a model passes only if the camps return to the level of the whole period. Against today's results the fourth model moves by +1.3, -1.2, -3.6, +0.8, -0.4 and +2.6 points, the third by -3.6, -10.7, -2.5, +4.3, -0.4 and +5.1.

K6 was fixed before the measurement and stays as it is. Whether the future should look like the whole record or like today is a question about the world and not about the model, so it is put to the owner. A band around the last results would be the other choice; it is not adopted here, because it was thought of with the results in view.

### 22.5 Time out of government against the record

Record: `view_cabinet.csv` of ParlGov 2024, June 1945 to June 2023, parties with a mean of 25 to 50 percent of the votes; CDU, the British Conservatives and Fidesz are joined with the entries of their alliances. Game: 300 seeds from 1950, windows of 75 years in which the camp has such a mean, so that length and strength are alike. In the rows "by the rules" the player leads a small new party, and both large camps form governments by the rules of the game. In the row "player" the player holds the camp chr and answers no offer, as the passive strategy does, so the camp never joins a government.

| | Parties or windows | Share of time out of government: quartiles, median, 90 percent quantile | Finished spells, years: quartiles, median, 90 percent quantile |
|---|---|---|---|
| Record, all countries | 49 | 32, **44**, 57, 66 % | 2.6, **4.3**, 8.0, 12.0 |
| Record, Austria (SPÖ, ÖVP) | 2 | 21 and 22 % | 0.6, 4.0, 6.9, 16.8 (all four) |
| Third model by the rules, chr | 405 | 14, **29**, 45, 57 % | 4.0, **5.0**, 12.0, 20.0 |
| Third model by the rules, soc | 342 | 22, **36**, 52, 66 % | 4.0, **8.0**, 12.0, 20.0 |
| Fourth model by the rules, chr | 475 | 18, **34**, 50, 64 % | 4.0, **5.0**, 10.0, 20.0 |
| Fourth model by the rules, soc | 443 | 24, **42**, 57, 72 % | 4.0, **8.0**, 13.0, 20.0 |
| Third model, player, chr | 463 | 31, **46**, 61, 72 % | 4.0, **5.0**, 12.0, 20.0 |

- **By the rules of the game a large party is out of government for a realistic share of the time**: 29 to 42 percent, between Austria (21 and 22) and the median of all countries (44).
- **A player who refuses every offer** is out for 46 percent of the time. That is the median of the record, but it comes from the refusal and not from the voters.
- **Single spells are too long.** The game has no change of government between elections, so hardly a spell is shorter than a term, and one in four lasts longer than 10 to 13 years, against 8 in the record.
- **SPÖ and ÖVP govern together too seldom**: after 22 to 25 percent of the elections, in the record after 12 of the 22 from 1949 to 2019.
- The 18 campaigns with the switch on have 84 to 468 of 603 seasons in opposition, median 335 (55 percent). The 360 seasons (60 percent) of one of them lie above the upper quartile of the record and below its 90 percent quantile; the 468 seasons (78 percent), a passive run, lie above that quantile. The scripted runs, which accept offers, have a median of 333. These runs span 150 years, in which the camp also falls below 25 percent, and they share three seeds, so the 300 seeds count for more.

### 22.6 The switch on against off

References of `modes.md`, 18 campaigns to 2100 each (`campaign_cache.sh set references`, tables with the switch on and off, the same program). **Off equals the current references in every value**, so no reference and no target of a scenario changes.

| Seeds 1, 2, 3 | Elections lost, off | on | Seasons in opposition, off | on | Points to 2100, off | on |
|---|---|---|---|---|---|---|
| Austria, passive | 3, 3, 3 | 26, 19, 14 | 48, 52, 56 | 468, 352, 256 | 50.3, 50.3, 50.4 | 52.3, 51.3, 51.0 |
| Austria, scripted | 10, 10, 7 | 27, 12, 21 | 72, 72, 36 | 336, 152, 352 | 57.4, 57.8, 58.2 | 55.9, 54.9, 55.3 |
| Greimpersdorf, passive | 1, 2, 1 | 22, 13, 13 | 16, 36, 20 | 404, 252, 240 | 63.0, 63.0, 63.0 | 66.8, 66.4, 65.8 |
| Greimpersdorf, scripted | 3, 5, 1 | 26, 8, 19 | 0, 40, 20 | 360, 140, 333 | 73.7, 74.1, 72.6 | 71.7, 72.9, 71.7 |
| Opponitz, passive | 1, 2, 1 | 21, 18, 13 | 16, 36, 20 | 384, 336, 240 | 68.7, 68.8, 68.8 | 69.8, 70.0, 69.1 |
| Opponitz, scripted | 4, 5, 2 | 26, 5, 12 | 0, 40, 20 | 376, 84, 132 | 78.4, 78.5, 78.1 | 75.9, 78.3, 78.0 |

**The gap between passive and scripted play shrinks** to 2100 from 7.5 to 3.8 points on Austria, from 10.5 to 5.8 on Greimpersdorf and from 9.6 to 7.8 on Opponitz. A government without the player builds and passes laws, which lifts the passive run, and the script loses the office for half of the time, which lowers the other.

**Proposals, second to accuracy and not built.** None of them touches the voter model:

1. **Water in the states.** The state elections are simulated already. Where the party of the player governs a state, the player could run works and permits there. That is how water is governed in Austria, so it adds accuracy as well.
2. **Motions that build up.** A motion that failed could come back with evidence from stations and floods, so that measuring in opposition pays.
3. **Control.** Questions in parliament and reports of the court of audit could show the works and the debt of the government and speed up enforcement.
4. **A record of what the player caused.** The debrief could show points in office and out of it, and the laws of the government that came from a motion of the player.
5. **Governments that fall between elections**, by rates from the record. It shortens the spells of section 22.5 and is a matter of accuracy first.

## 23. Fifth round: protocol (2026-12-29, committed before any fit)

**Aim.** A model that passes K6 and is not worse at the next election than the fourth.

**Fitting set.** `test.csv` (hash `5a6becbfcbc39616`), as in section 15.9. All of it is spent. Section 22.3 was in view when the candidates were chosen, so no number on this set is evidence for them.

**Start:** the fourth model, chance with its mean kept. **New term:** a pull of a standing camp to the usual level of its family, `b (level - last)` in points, beside the pull to its own mean. The level is the mean share of the camp over all elections of the fitting countries at which it stood.

**Candidates**, a closed list:

| Candidate | `b` |
|---|---|
| F0 | 0 (the fourth model) |
| F1 | fitted with the other effects, prior 0 with deviation 0.1 |
| F2 | fixed at 0.05, 0.10, 0.15, 0.20, 0.25 or 0.30, the other effects fitted |

**K6 is a constraint of the fit.** The entry and exit rule and the range are fitted again for each candidate as in section 15. Among the candidates that pass K6 the one with the smallest error with each country left out is taken. It is frozen only if that error is at most that of F0 plus 0.3 percent of the error of the last result. If no candidate passes K6 within that limit, nothing is frozen, and the result is reported.

**What K6 then proves:** nothing more, since the choice uses it. Reported in its place: K6 for each half of the countries (by alphabet, every second one) with level and effects from the other half. K7 and the share above the quantiles are reported too.

**Evidence:** K1 to K4 of section 15, unchanged, 0.97 included, **once**, on elections that no table of the project contains, judged with the first 20 elections of 15 countries and 80 values:

1. The seven without a usable source so far: Romania 2024, Canada and Australia 2025, Cyprus, Malta, New Zealand and Spain 2026.
2. Every election to the national parliament of the 37 countries after 2026-12-28, in the order of their dates. By the usual terms 13 or more are needed; the list below is by term, not looked up.

| Expected by the usual term | Countries |
|---|---|
| 2027 | Estonia, Finland, Greece, Italy, Poland, Slovakia, Switzerland |
| 2028 | Croatia, Iceland, Lithuania, Luxembourg, Romania, Türkiye, Australia |

With the seven above these are 21 elections of 19 countries, so the test falls into 2028 unless parliaments are dissolved early. Poland, Slovakia and New Zealand need their elections of 2023 as last results; these are not in the table.

The fourth model is not tested on them: it fails K6, so a pass could not switch it on, and two models on one test would be two tries. K1 is passed with a chance of about 60 percent by a model as good as the older ones (section 15.8); that is accepted.

**The game reads nothing of this round** until a model has passed K1 to K4 on those elections and K6.

### 23.1 Result of the fit (2026-12-29): no candidate passes K6, nothing is frozen

`voters_entry fifth`, 614 elections, error with each country left out; allowed at most 0.0120 points more than F0.

| `b` | Error, points | Share of the last result | soc | chr | nat | eco | lib | com | K6 |
|---|---|---|---|---|---|---|---|---|---|
| 0 (F0, fourth model) | 3.8271 | 0.957 | **22.2** | **28.5** | **10.8** | **6.1** | 13.2 | 8.6 | failed |
| **0.05** | **3.8220** | 0.956 | 24.9 | 30.9 | **9.6** | **5.2** | 13.4 | 7.7 | failed |
| 0.063 (F1, fitted) | 3.8284 | 0.958 | 25.4 | 31.2 | **9.5** | **5.0** | 13.6 | 7.5 | failed |
| 0.10 | 3.8482 | 0.963 | 26.3 | 32.1 | **9.2** | **4.7** | 14.0 | 7.3 | failed |
| 0.15 | 3.9060 | 0.977 | 27.1 | 33.1 | **9.1** | **4.4** | 14.4 | 7.1 | failed |
| 0.20 | 3.9884 | 0.998 | 27.7 | 34.1 | **8.9** | **4.2** | 14.6 | 6.9 | failed |
| 0.25 | 4.0906 | 1.023 | 28.1 | 35.0 | **8.8** | **4.1** | 14.7 | 6.8 | failed |
| 0.30 | 4.2069 | 1.052 | 28.4 | 35.8 | **8.6** | **4.0** | 14.6 | 6.7 | failed |
| Band of K6 | | | 24.7 to 33.9 | 30.5 to 42.4 | 3.0 to 8.2 | 1.5 to 3.6 | 8.1 to 18.2 | 3.7 to 9.5 | |

- **The pull to the level of the family is worth having.** At 0.05 it brings soc and chr into the band, lowers com, ends the drift between the elections 20 and 38, and costs nothing at the next election. The gain there is small (0.005 points) and below the 0.3 percent that section 15.9 asked of a new term.
- **nat and eco stay above the band at every strength.** They end at 8.6 to 9.6 and 4.0 to 5.2 percent, below today's 14.4 and 5.3. The band is the mean of 80 years, for most of which these families hardly existed. A stronger pull only makes the next election worse.
- By the protocol nothing is frozen, no unseen election is spent, and the switch stays off.

**What would decide it.** Within K6 as fixed, nat and eco can only come into the band if both families decline from today to the mean since 1945. That is a forecast for which no evidence was found, and to build it in only to pass would not be more accurate. The next step is therefore a decision of the owner on K6 (section 22.4): keep the band of the whole record, or judge the drift against the results of today. After it a sixth protocol, with `b` near 0.05, governments that fall between elections, and more frequent grand coalitions (section 22.5).

## 24. Sixth round: protocol (2026-12-29, committed before any fit)

**Aim.** Repair the causes of the drift (section 22.3), let governments fall between elections, and bring the coalitions to the frequencies of the record. The failures of K6 in sections 22.2 and 23.1 stand and are not read again.

**The idea of K8 arose after the results of K6 had been seen.** It is therefore no independent evidence that the older models are better than K6 says. It judges only models of this round and later ones.

**Data.** `test.csv` (hash `5a6becbfcbc39616`, 688 elections, 37 countries) and the cabinets of ParlGov 2024 to June 2023 (`view_cabinet.csv`). Both are spent, so everything below is development. The numbers of the record in this section were computed before the protocol; no model of this round has been fitted. The mean changes, the shares and rates of the record were in view when the candidates were listed.

### 24.1 Candidates for the voter model

The form of the causes is that of the fourth model. Twelve candidates, a closed list:

| Part | Values |
|---|---|
| Chance | **L**: as in the fourth model, `share x exp(d z - d^2/2)`, then scaled to one. **P**: on the scale of shares, a Dirichlet draw whose mean is the forecast and whose deviation is `d sqrt(p (1 - p))`, with the same factor for heavy tails; a camp that survives is first divided by its chance to survive, so exits do not lower the expected share |
| Entry, size and exit | **C**: one constant for all camps, as before. **F**: a constant for each family beside the common one, prior 0 with deviation 1 (logit) or 0.5 (logarithm of the size) |
| Pull to the usual level of the family | `b` = 0, 0.05 or 0.10 |

Weight, half-life and degrees of freedom of the range stay those of the fourth model; its deviation, growth per decade and addition for young democracies are fitted for each candidate.

**Choice.** The smallest mean CRPS (continuous ranked probability score, points) over the six camps of all elections, each country left out in turn, 400 draws an election. The CRPS judges the whole range with entries and exits, so it needs no second rule. K6, K7 and K8 are not used for the choice. The pull is kept only if the chosen candidate has it.

**Only the chosen candidate is judged by K7 and K8.** If it fails one of them, nothing is frozen, no unseen election is spent, and the results of the other candidates are reported as a finding, not as a second try.

### 24.2 K8: change over long times

`pipeline/politics_change.py` computes the record, the limits, their power and the verdict.

**Record.** All pairs of an election and the one nearest to 25, 50 or 75 years later, at most 2.5 years off. Every country weighs the same at a horizon. 25 years are covered by 37 countries, 50 by 23, 75 by 21. **No country covers 100 years**, because the panel starts in 1945. 75 years is the longest of the asked horizons that at least 15 countries cover, and it replaces 100. The pairs of one country overlap; independent are only the countries.

Mean change of a camp, percentage points, and its deviation, by share at the start:

| Horizon | none | below 5 % | 5 to 15 % | 15 to 30 % | above 30 % |
|---|---|---|---|---|---|
| 25 years | +3.1, 6.0 | +4.7, 11.2 | +3.1, 10.8 | +0.2, 14.4 | -9.4, 13.0 |
| 50 years | +5.5, 6.8 | +4.5, 6.5 | +3.5, 9.8 | -5.0, 10.5 | -10.6, 11.6 |
| 75 years | +8.3, 7.8 | +6.7, 10.2 | +2.1, 9.2 | -7.0, 9.0 | -15.4, 13.1 |

**Runs.** From the last result of each of the 37 countries, 200 draws, as many elections as the mean interval of the country puts into the horizon, the largest camp governing alone, no change of the economy or abroad.

**Statistic.** For each of the five groups: (1) mean over the horizons of (mean change of the model - record) / sampling error; (2) mean over the horizons of the logarithm of the ratio of the deviations. Each is divided by its deviation over 20,000 samples of whole countries. **Passed** when all five values of (1) are within 2.389 and all five of (2) within 3.184.

| Power, share of the samples | none | below 5 % | 5 to 15 % | 15 to 30 % | above 30 % |
|---|---|---|---|---|---|
| Mean change doubled: fails | 1.00 | 1.00 | 0.86 | 1.00 | 1.00 |
| Deviation doubled: fails | 1.00 | 0.86 | 1.00 | 1.00 | 1.00 |

The change process of the panel itself passes in 90.8 percent. Both conditions of the task (90 and 80 percent) are met.

**Limits of K8.** It compares camps of like size and not of one family; the mean change of each camp is reported. The record holds one stretch of history in which old camps shrank and new ones rose. A model that passes repeats this process from today; whether it goes on is not proven. Camps that had no votes in 1950 often had no party yet, which may be rarer today.

**K6** is reported beside it with its old band and decides nothing. **K7** stays: Austria in the engine of the game, 300 seeds.

### 24.3 Governments that fall: K9

An election is early when it comes more than half a year before the end of the legal term. Legal terms are recalled, not read (Austria 4 years, 5 from 2008); with the 85 percent quantile of the terms of a country in their place the record gives the same share within 0.5 points.

**Record.** 624 terms of 37 countries: 35.3 percent end early (mean of the countries), 0.109 a year; Austria 45 percent (10 of 22). The 242 early elections fall after 42, **61** and 78 percent of the term (quartiles). A change of the parties in government without an election is not built: in Austria it happened once between elections (1947).

**Rule, two candidates:** the chance of an early election per quarter is (R0) constant; (R1) logistic in: government without a majority, number of camps in government less one, part of the term that has passed. The smaller minus logarithm of the likelihood with each country left out decides. The election follows two quarters after the fall. It holds for every government except one in which the player's party has the majority alone, because its chancellor decides that himself.

**K9, two conditions.** The share of terms that end early lies within 35.3 +/- 6.3 percent (90 percent of the samples of countries) (a) over the 37 countries, each by the rule fitted without it, and (b) for Austria in the engine from 2025 to 2100, 300 seeds, player outside. Half and double the rate fail in 100 percent of the samples.

### 24.4 Coalitions: K10

**Record**, by camp, first regular cabinet after each election, mean of the countries: the two largest camps govern together after 25.7 percent of the elections, one camp alone after 39.6 percent, 1.93 camps on average. Austria: soc and chr together after 13 of 23 elections.

**Rule.** The camp of the head of government is given (largest camp with the measured chance, else the second). The government is drawn among all sets of camps with seats that contain it, with a chance proportional to `exp(sum of effects)` (conditional logit). Three nested candidates:

| Candidate | Effects |
|---|---|
| G1 | majority of the seats; number of camps; camps that are not needed for the majority; the largest camp is in |
| G2 | G1 and: distance between the outermost camps from left to right (mean position of the family in ParlGov); nat is in; com is in |
| G3 | G2 and: share of the pairs that have governed together before in this country; the same camps as in the last government |

The smaller minus logarithm of the likelihood with each country left out decides. The rule replaces the agreement on laws only where the voter model holds the elections.

**K10, two conditions.** In runs through the recorded elections of a country in which each government follows from the governments the rule itself formed before (200 draws, the rule fitted without the country): (a) the means of the countries lie within 25.7 +/- 6.9 percent (two largest together), 39.6 +/- 10.6 percent (alone) and 1.93 +/- 0.22 (camps), 1.93 sampling errors each, 90 percent for all three; half or double of one of them fails in at least 96 percent of the samples. (b) The recorded 13 of 23 for Austria lie within the 5 to 95 percent range of the runs. **(b) is weak:** governments repeat (correlation 0.54), so a rule with half the frequency of the record passes, one with 40 percent of it fails.

A rule that passes its criterion is built into the coupling, which stays off. One that fails is not built. Neither depends on the freeze of a voter model.

### 24.5 Realism checks, reported

Time out of government and length of the finished spells for parties with a mean of 25 to 50 percent, as in section 22.5, with the rules that passed. Share of the elections after which soc and chr govern together in the engine.

### 24.6 Evidence and switch

The unseen elections, K1 to K4 and the minimum of 20 elections of 15 countries with 80 values are those of section 23, unchanged. They are used **once**, for a model that is frozen after K7 and K8. Only seven of them have been held, so the test cannot be judged before about 2028. Until then the switch stays off, whatever K7 to K10 say.

### 24.7 Results (2026-12-29): K8, K9 and K10 fail, nothing is frozen or built

The limits above were not altered. No unseen election was used. The switch stays off and the game reads nothing of this round.

**Choice by CRPS** (`voters_entry sixth`, 614 elections, points; difference from the best with its sampling error over the countries):

| Chance | Entries | `b` = 0 | `b` = 0.05 | `b` = 0.10 |
|---|---|---|---|---|
| L (lognormal, mean kept) | common | 2.2223, +0.045 +/- 0.011 | 2.1922, +0.015 +/- 0.006 | 2.1820, +0.005 +/- 0.003 |
| L | by family | 2.2172, +0.040 +/- 0.010 | 2.1873, +0.010 +/- 0.004 | **2.1774, chosen** |
| P (scale of shares) | common | 2.2163, +0.039 +/- 0.012 | 2.1951, +0.018 +/- 0.009 | 2.1928, +0.015 +/- 0.009 |
| P | by family | 2.2185, +0.041 +/- 0.013 | 2.1896, +0.012 +/- 0.009 | 2.1836, +0.006 +/- 0.008 |

- The pull to the level of the family helps the range at every form, more than any other change. Its mean absolute error is a little larger (3.8482 against 3.8271 at `b` = 0).
- The new chance on the scale of shares is not better than the lognormal one with its mean kept; the difference is within the sampling error. Constants by family help a little.

**The chosen candidate against the criteria:**

| Criterion | Result |
|---|---|
| K7, Austria in the engine, 300 seeds | **passed**: soc 31.0, chr 36.8, nat 11.4, eco 4.6, lib 8.6, com 7.1 percent from 2025 |
| K8, mean change (limit 2.39) | **failed**: -0.2, -0.1, -1.3, **5.4**, 0.0 (none, below 5, 5 to 15, 15 to 30, above 30 percent) |
| K8, deviation (limit 3.18) | **failed**: **4.8**, 1.7, **4.0**, **3.4**, **5.0** |
| K6, reported only | failed: nat 9.6 and eco 5.3 above the band, the other four inside |

All twelve candidates fail K8, each in the mean change of the group from 15 to 30 percent and in the deviation.

Mean change, model against record, points:

| Horizon | none | below 5 % | 5 to 15 % | 15 to 30 % | above 30 % |
|---|---|---|---|---|---|
| 25 years | 3.8 / 3.1 | 3.8 / 4.7 | 1.4 / 3.0 | 0.2 / 0.2 | -9.3 / -9.4 |
| 50 years | 5.4 / 5.5 | 5.2 / 4.5 | 1.9 / 3.4 | **0.0 / -5.0** | -11.8 / -10.6 |
| 75 years | 6.2 / 8.3 | 6.1 / 6.7 | 2.4 / 2.1 | **0.0 / -7.0** | -13.4 / -15.4 |

**Why it fails** (looked up after the verdict, no evidence for a new form):

1. **Camps from 15 to 30 percent.** Today these are mostly soc and chr parties that have shrunk (21 and 13 countries) and nat (10). The model lifts soc by 4.6 and chr by 6.6 points in 75 years, because the level it pulls to is the mean since 1945 (29.5 and 36.7 percent). In the record soc camps of this size lost 8.3 and chr camps 1.7 points. The level of a family should be that of recent years and move, instead of the mean of all.
2. **Deviation: partly a fault of K8 itself.** At 50 and 75 years the record holds only the 21 to 23 old democracies, but section 24.2 runs all 37 countries, the young and volatile ones included. With the countries of the record alone at each horizon the values are 2.2, 0.8, 2.5, 2.5 and 2.3, all within the limit; the mean change of the group from 15 to 30 percent stays at 5.4. K8 fails either way. A later protocol should compare the same countries.

**K9, early elections** (`pipeline/politics_governments.py`):

| | Result |
|---|---|
| Choice | R1 (minus logarithm of the likelihood 940.8 against 1013.3): -5.10, +0.36 without a majority, -0.20 for each camp after the first, +3.49 over the term |
| (a) 37 countries, each left out | **passed**: 37.0 percent, band 29.0 to 41.6 |
| (b) Austria in the engine, 2025 to 2100 | **failed**: 43.5 percent with the model of the game, 44.0 with the candidate |

Austria has a term of 5 years since 2008 and most countries one of 4, and a longer term leaves more time to break up. The recorded share of Austria is 45 percent, so the rule is near the country and outside the band of the mean of all countries. The band did not allow for the length of the term. The rule is not built; it is kept in the report test `report_long_runs_of_the_seventh_round` (until round seven `report_long_runs_of_the_sixth_round`). One flaw of the run: the same runs were made twice, first with the random numbers of the elections (42.4 and 44.0 percent), then with a stream of their own (43.5 and 44.0); both fail.

**K10, coalitions:**

| Candidate | Minus log likelihood | (a) two largest, alone, camps | (b) soc and chr, range, record 56.5 % |
|---|---|---|---|
| G1 | 1081.8 | 32.6 %, 38.7 %, 1.84: at the limit | 26 to 52 %, failed |
| G2 | 1030.5 | 28.9 %, 42.0 %, 1.84: passed | 17 to 43 %, failed |
| **G3, chosen** | **905.1** | **33.2 %**, 35.8 %, 1.89: **failed** | 22 to 61 %, mean 41 %: passed |

The limit for the two largest camps is 32.6 percent. G3 misses it by 0.6 points, with two other seeds by 0.4 and 0.6. Parties that have governed together and governments that go on are by far the strongest causes, and the same causes bring the grand coalition of Austria into the range. The rule is not built.

**Realism checks**, player outside, 300 seeds, camps with a mean of 25 to 50 percent in windows of 75 years:

| | Time out of government: quartiles, median, 90 % | Finished spells, years: quartiles, median, 90 % |
|---|---|---|
| Record, 49 parties | 32, **44**, 57, 66 % | 2.6, **4.3**, 8.0, 12.0 |
| Model of the game: chr | 14, **29**, 45, 57 % | 4.0, **5.0**, 12.0, 20.0 |
| Model of the game: soc | 22, **36**, 52, 66 % | 4.0, **8.0**, 12.0, 20.0 |
| with governments that break up: chr | 14, **30**, 45, 59 % | 4.0, **5.0**, 10.0, 16.0 |
| with governments that break up: soc | 20, **36**, 51, 69 % | 4.0, **5.0**, 11.2, 17.0 |
| Candidate, governments that break up: chr | 14, **27**, 42, 57 % | 4.0, **5.0**, 10.0, 16.0 |
| Candidate, governments that break up: soc | 26, **41**, 55, 69 % | 4.0, **6.0**, 11.5, 18.2 |

Early elections shorten the long spells and leave the time out of government as it is. The shortest quarter of the record (below 2.6 years) needs changes of government without an election. soc and chr govern together after 25 percent of the elections from 2025 with the model of the game and 35 percent with the candidate, with the present rule of coalitions.

**What is missing for the switch:** a model that passes K7 and K8 and then K1 to K4 on 20 unseen elections, of which seven exist (about 2028).

**Open for the coordinator, before a seventh protocol:** (1) K8 on the same countries at each horizon; (2) a level of the family that moves with recent elections abroad; (3) for K9 a band by the length of the term, or the record of Austria; (4) for K10 whether 0.6 points above a 90 percent limit should keep out a rule that is far better by likelihood and nearer to Austria than the present one. All four were thought of with these results in view.

## 25. Seventh round: protocol (2026-12-29, committed before any fit)

**Every change of this round arose after the results of round six had been seen** (section 24.7): the pairing of K8, the moving level of the families, the band of K9 by the length of the term, and the change of the coalition rule. The coordinator decided them on 2026-12-29. The failed results of round six stand. All data are the development data of section 24 and are spent. The elections named in section 25.7 are not looked at.

Computed before this protocol and in view: the levels of the families in the record, the early elections by legal term, the limits below, and the chosen model of round six under the new pairing of K8 (mean change 5.4 in the group from 15 to 30 percent: still failed). No model of this round has been fitted.

### 25.1 Candidates for the voter model

Fixed from round six: the causes, the lognormal chance with its mean kept, constants by family for entry, size and exit. **New: the level of a family moves.** For an election at time `t` the level of camp `i` is the weighted mean of its shares at all elections before `t` in the other countries, weight `0.5^(age / h)`. It holds only what was known then. Without an earlier election there is no pull.

| Part | Values |
|---|---|
| Half-life `h` | 10, 20 or 40 years |
| Elections that count | **S**: those at which the camp stood. **A**: all, a missing camp counts as zero |
| Pull `b` | 0.05, 0.10 or 0.15 |

18 candidates. The choice is that of section 24.1: smallest mean CRPS, each country left out, 400 draws. Only the choice is judged. The model of round six (constant level, `b` = 0.10) is reported beside them and cannot be chosen.

**After the record the level stands still at its last value.** 75 and 150 years ahead it is that of the end of the record:

| Level, percent | soc | chr | nat | eco | lib | com |
|---|---|---|---|---|---|---|
| S, `h` = 10, 1960 | 33.3 | 40.7 | 5.6 | 0 | 16.1 | 9.2 |
| S, `h` = 10, now | 24.5 | 32.5 | 14.8 | 7.0 | 16.8 | 9.4 |
| S, `h` = 40, now | 28.0 | 35.4 | 12.0 | 6.3 | 17.0 | 9.1 |
| A, `h` = 10, now | 24.3 | 32.3 | 10.5 | 4.2 | 13.3 | 6.2 |

The recorded trends are not extended. The levels of soc, chr and nat are at the edge of what the panel has shown (soc and chr lowest, nat highest), so a bound by the panel would stop a further trend at once; the form with a trend and that bound is the same as the one that stands still. **Consequence, stated beforehand:** the level no longer lifts soc and chr as far, but it does not make them fall either. K8 asks for a loss of 5 to 7 points in the group from 15 to 30 percent after 50 and 75 years, so a failure there is likely.

### 25.2 K8, corrected

Statistic, groups and horizons of section 24.2. **New:** at each horizon only those countries run that the record has there (37, 23 and 21). Limits and power were computed again with `pipeline/politics_change.py`. The pairing changes the runs and not the record, so they come out as before: **2.389** for the mean change and **3.184** for the deviation; the process of the panel passes in 90.8 percent; a doubled mean change fails in 100, 100, 86, 100 and 100 percent of the samples by group, a doubled deviation in 100, 86, 100, 100 and 100.

The old K8 (all countries at every horizon) is reported and decides nothing. So is K6. K7 stays.

### 25.3 K9 by the length of the term

Terms of the record, 90 percent of 20,000 samples of countries:

| Legal term | Countries | Terms | Early, mean of the countries | Alone | 4 and 5 years together |
|---|---|---|---|---|---|
| 3 years | 5 | 68 | 13.0 % | 1.6 to 24.4 | too few countries, reported |
| 4 years | 27 | 399 | 32.8 % | 26.3 to 39.4 | 25.0 to 40.6 |
| 5 years | 11 | 157 | 47.4 % | **32.9 to 61.9** | 30.2 to 64.6 |

The assumed legal terms agree with the longest recorded ones in every country (single terms run longer by law or by war-time rules, among them Malta before 1966).

**The rule of round six (R1, section 24.7) is judged again, unchanged and once:** (a) over the 37 countries, each by the rule fitted without it, the shares for 4 and for 5 years lie in the last column; (b) for Austria in the engine from 2025 to 2100, 300 seeds, player outside, one stream of random numbers, with the voter model chosen in this round, the share lies within **32.9 to 61.9 percent**. Half the rate fails (b) in 85 percent of the samples and double in 100; in (a) half the rate for 5 years fails in 77 and for 4 years in 98 percent. In round six the rule gave 43.5 and 44.0 percent in Austria, so **the outcome of (b) is foreseeable**: it corrects the yardstick and is no new evidence.

### 25.4 K10 for a changed rule

**What the panel shows:** the two largest camps govern together after 25.7 percent of the elections (mean of 37 countries), sampling error 3.7 points, 90 percent range of this number alone 19.6 to 31.7. **Limits**, 1.93 sampling errors for each of the three numbers, 90 percent for all three: 18.8 to 32.6 percent (two largest together), 29.0 to 50.2 (one camp alone), 1.71 to 2.15 (camps). They are those of section 24.4 and are not widened. Half or double of a value fails in at least 96 percent of the samples. The recorded share of Austria must lie in the 5 to 95 percent range of the runs, as before; that part is weak.

**The changed rule G4** has the effects of G3 with two changes:

1. **Memory fades.** In G3 two camps that once governed together count as partners for ever. In a long run nearly all pairs become partners. In G4 only governments formed in the last 20 years count.
2. **Rivals.** New effect: both of the two largest camps are in. They compete for the head of the government, which the size of the partners alone does not express.

G3 is not judged again. G4 is one candidate: it is judged by K10 if its likelihood with each country left out is better than that of G3; otherwise the round has no coalition rule.

### 25.5 What follows

- The chosen model passes K7 and K8: it is frozen in `regions/common/voters_seventh.toml`, and the rules that pass are built into the coupling, which stays off.
- It fails: nothing is frozen and no rule is built; a rule that passed is recorded as ready.
- In both cases the switch stays off until the test of section 25.7 has been run and passed, and no unseen election is used now.

### 25.6 Reported

K6, the old K8, time out of government and spells, share of soc and chr together, all as in section 24.5.

### 25.7 Short-range test

K1 to K4 of section 15 (0.97 included), once, on the first 20 unseen elections of at least 15 countries with 80 values, in the order of their dates. Held and not looked at: Romania 2024, Canada and Australia 2025, Cyprus, Malta, New Zealand and Spain 2026. Due, from the lists of Wikipedia (elections in 2027; next general elections) and the CRS report R46858, read on 2026-12-29:

| | Date or latest date | Fixed |
|---|---|---|
| 8 Estonia | 7 March 2027 | yes |
| 9 Finland | 18 April 2027 | yes |
| 10 Greece | by 25 July 2027 | no |
| 11 Slovakia | 25 September 2027 | one source |
| 12 Switzerland | 24 October 2027 | yes |
| 13 Poland | by 11 November 2027 | no |
| 14 Italy | by 22 December 2027 | no |
| 15 Croatia | by 30 April 2028 | no |
| 16 Türkiye | 7 May 2028 | by term |
| 17 Australia | by 20 May 2028 with half of the Senate, House alone by 23 September | no |
| 18, 19 Lithuania, Luxembourg | 8 October 2028 | by term |
| **20 Romania** | **by 30 November 2028** | no |
| 21 Iceland | by 2 December 2028 | no |

So the test can be run in December 2028, earlier only if parliaments are dissolved early. Poland, Slovakia, New Zealand and the others need their last results as past values; those of 2023 are missing in the table for Poland, Slovakia and New Zealand.

### 25.8 Results (2026-12-29): the model fails the corrected K8, nothing is frozen, no rule is built

The limits were not altered and no unseen election was used. The switch stays off.

**Choice by CRPS** (`voters_entry seventh`, points; `b` = 0.10 shown; with S the values 0.05 and 0.15 are 0.008 to 0.010 worse):

| Level | `h` = 10 | `h` = 20 | `h` = 40 |
|---|---|---|---|
| S, elections at which the camp stood | **2.1789, chosen** | 2.1804 | 2.1814 |
| A, a missing camp counts as zero | 2.1932 | 2.1964 | 2.1988 |
| Model of round six, constant level (compared only) | 2.1774 | | |

The moving level is no better at the next election than the constant one: +0.0015 +/- 0.0014.

| Criterion | Limit | Chosen model |
|---|---|---|
| K7, Austria 2025 to 2100, 300 seeds | range of the countries | **passed**: soc 30.2, chr 36.3, nat 12.0, eco 4.6, lib 9.0, com 7.1 percent |
| **K8, mean change** (none, below 5, 5 to 15, 15 to 30, above 30 percent) | 2.39 | 0.1, 0.0, -1.3, **4.5**, 0.8: **failed** |
| **K8, deviation** | 3.18 | 2.7, 0.7, 2.2, 2.1, 2.1: passed |
| Old K8, reported | 2.39, 3.18 | failed: 4.6 in the group from 15 to 30 percent; deviation 5.0, 3.7 and 4.9 in three groups |
| K6, reported | band of section 22.1 | failed: nat 12.4 and eco 5.9 percent above it, the other four inside |
| K9 (a), 4 and 5 years | 25.0 to 40.6, 30.2 to 64.6 percent | 34.7 and 46.4: **passed** (3 years, reported: 26.0, record 13.0) |
| K9 (b), Austria in the engine | 32.9 to 61.9 percent | 44.0 (43.5 with the model of the game): **passed**, as foreseen |
| K10 (a), G4 | 18.8 to 32.6; 29.0 to 50.2 percent; 1.71 to 2.15 | 30.7, 36.3, 1.88: **passed** |
| K10 (b), Austria since 1945 | record 56.5 percent in the range of the runs | 13 to 61, mean 37: **passed** |

- All 18 candidates fail K8, all in the group from 15 to 30 percent (4.3 to 6.2). The moving level lowers the value from 5.4 to 4.5. The correction of the pairing removes the failure in the deviation, for the model of round six too.
- **G4** has a minus logarithm of the likelihood of 902.1 against 905.1 of G3, a small gain. It passes because the two largest camps meet less often (30.7 against 33.2 percent). That it was changed after G3 had missed the limit by 0.6 points makes this pass weak evidence.
- By section 25.5 no rule is built, because no model is frozen. **R1 and G4 are ready**: values from `pipeline/politics_governments.py`.

**What is still wrong.** The model keeps camps of 15 to 30 percent where they are; the record has them lose 5 points in 50 and 7 in 75 years. Two readings, looked up after the verdict:

1. *The model lacks a cause.* Large and middle parties lost votes to new families after 1970, and nothing says that this has ended.
2. *The record cannot be carried over to today.* Its starts of 75 years ago had 2.3 empty and 1.4 very large camps in a country; today there are 0.7 and 0.8, and 1.7 camps between 15 and 30 percent instead of 0.9. If every camp of today changed as the record says for its size, the six camps together would lose 8.4 points in 75 years to the small lists, which gained 3.6 in the record. So K8 asks in part for a history that today's party systems have no room for. It is hard to meet and not impossible.

The panel since 1945 holds one such history and cannot tell the two readings apart. **More forms fitted on it will not help**, and to add a trend only to pass K8 would be tuning. My estimate, not a calculation: less than one in ten that another round on the same data gives a model that passes for a good reason.

**The elections of 2027 and 2028 do not settle it either.** They test the next election (K1 to K4) and say nothing about 50 years, and as long as K8 stops every model there is no frozen model to test on them.

**One concrete next step.** The release of ParlGov on disk also holds elections before 1945 with lists for at least 80 percent of the votes: 181 of 17 countries of the panel, from 1900 on. No round has used them, and only their number was looked up here. They give horizons up to 100 years and a second stretch of history, with party systems that broke up and closed again. First only the record: do camps of 15 to 30 percent lose as much in the pairs that start before 1945? If they do, the model lacks a cause. If not, K8 rests on one episode and needs new limits from both. Limits, as ever, before any fit. Work of about one round. Estimated chance, a judgement, that a model then passes a K8 with limits from both stretches: about one in three. Caution: the war, new borders and the classification of old parties make these pairs less comparable, and Germany and Austria have gaps.

**Realism checks**, player outside, 300 seeds, as in section 24.7:

| Chosen model | Time out of government: quartiles, median, 90 % | Finished spells, years: quartiles, median, 90 % |
|---|---|---|
| Record, 49 parties | 32, **44**, 57, 66 % | 2.6, **4.3**, 8.0, 12.0 |
| chr | 12, **22**, 36, 50 % | 4.0, **5.0**, 10.0, 16.0 |
| soc | 24, **40**, 55, 69 % | 4.0, **8.0**, 12.0, 24.0 |
| chr, governments that break up | 12, **25**, 41, 58 % | 4.0, **5.0**, 10.0, 16.0 |
| soc, governments that break up | 23, **38**, 53, 71 % | 4.0, **6.2**, 11.5, 18.5 |

soc and chr govern together after 32 percent of the elections from 2025 (31 with governments that break up), by the present rule of coalitions. G4 was not run in the engine.
