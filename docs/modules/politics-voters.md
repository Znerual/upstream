# Voters and elections (shadow)

Status 2026-12-27: design (sections 1 to 6), protocol (section 7, committed before any fit), results (section 8). **Phase 1: the model is computed and shown, and it moves nothing.** The switch `enabled` in `regions/<region>/voters.toml` is off. Evidence and sources: `docs/research/politics.md`.

## 1. Decisions

Decided by the owner on 2026-12-27:

| Point | Decision |
|---|---|
| Names | real Austrian parties, in the record and after it. The names are a table (`[[party]]` in `regions/austria/voters.toml`); no switch for neutral names |
| Elections | National Council, nine state elections, and the election of the Federal President in two rounds. European elections stay data for the tide |
| Coupling | wanted: later the voter model drives the elections of the game in place of the single draw from approval. First the shadow and its test. The coupling is designed here (section 5) |
| The player's camp | no bonus. The player leads an existing party or founds a new one, which must be very hard. A split and a founding from outside are different things |
| Politicians | counts and roles, no names of living persons beyond the record |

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

## 5. Coupling (phase 2, designed, not built)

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

## 6. The player's party (phase 2, designed, not built)

**Lead an existing party.** Chosen at the start of the campaign among the parties with seats. The player gets its share, its strongholds, its record in office and its positions. No bonus.

**Found a new party.** Conditions follow the table of section 2.4, not a price list:

| Way | Needs | Chance to pass 4 percent at first |
|---|---|---|
| Split from the player's or another party | a conflict with it (at least two laws passed against its position), and deputies who follow: a draw with a mean of 15 percent of the club for a split in opposition (LIF: 5 of 33), and most of the club only when the government team leaves (BZÖ: 12 of 18) | from the kind "sitting deputies" |
| From outside with a known founder | a high reputation of the player, money for a campaign, an issue with high attention in the news | from the kind "known founder" |
| From outside without one | signatures only | from the kind "others": almost none |

The origin loses voters by the share of section 2.4 and the deputies as a count. Politicians are roles ("a club chairman", "a former minister"). A new party starts in opposition; none in the record has led a government after its first election. Its share returns towards its own mean, so most fall out again after one or two terms (LIF, BZÖ, Team Stronach, Liste Pilz), as in the record.

**Open question: real persons after the record.** Recommendation: none. Offices are named by role, and the record keeps the names of past candidates only in the table of the Presidents. The reason is the right of personality of living persons and the wrong statements a simulation would make about them.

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
