# How voters move: evidence for a voter model of Austria

Status 2026-12-27: research note for the module in `docs/modules/politics-voters.md`, which holds the design, the protocol and the results. Marks: **read** = the paper or table was read; **abstract** = only an abstract, a press text or a search summary was seen, so the number must be checked before anything rests on it; **memory** = known to the author, not looked up in this round.

## 1. Summary

1. **Parties in government lose.** This is the most regular finding, and the model must have it. The economy moves votes less, and its measured effect is unstable between countries and periods.
2. **The big changes of the Austrian record come from elsewhere:** new lists, splits, scandals, changes of leader, and the attention given to one issue (migration in 2015 to 2017, climate in 2019, prices in 2022 to 2024). None of these can be known years ahead.
3. **Without polls a forecast of a single party in a single election misses by about 3 to 6 points.** The best published structural model for Austria misses the *sum* of the two old major parties by about 2 points in its own sample, and by 3 points in its one published forecast. Polls of the last weeks bring the error to about 2 points per party.
4. **European trends help little for one election.** They help over decades (decline of the major parties, rise of the radical right and of the Greens).
5. A game should therefore show one path and its fan, name the causes, and leave a large part to chance.

## 2. The economy

- **Size.** About 0.7 points for the parties in government for each point of growth in Western Europe (Dassonneville and Lewis-Beck 2014, abstract). Lewis-Beck and Stegmaier (2013, Public Choice 157:367-385, abstract) review several hundred studies: the state of the national economy counts more than the voter's own purse, and past conditions more than expected ones.
- **Clarity of responsibility.** The effect is strong where one party clearly governs, and weak in coalitions and with a divided parliament (Powell and Whitten 1993, abstract). In a coalition the party of the head of government carries more of it. SPÖ and ÖVP governed together for about 46 of the 80 years since 1945, so a weak effect is expected.
- **Asymmetry.** Bad news weighs more than good news of the same size (abstract; the sizes differ widely). The record of one country is too short to estimate it, so the model has no separate term. This is a named limit.
- **Austria.** Popularity functions exist since the 1980s (Neck and Karbuz 1997; Schneider, Neck and Strugl 2017; Neck and Schneider 2024, abstracts): unemployment and inflation have the expected signs, but the coefficients change with the period. The poll series behind them are rarely public.
- **Cost of ruling.** An average government loses about 2 to 3 points per term, whatever the economy does (Nannestad and Paldam, memory).

## 3. News and issues

- **Ownership of issues.** A party gains when the issue it is known for is discussed. In 15 countries from 2005 to 2018 the support of parties against immigration follows the share of people who name immigration as an important issue, more than the attitude to it, which hardly changed (Dennison and Geddes 2019, abstract).
- **Migration in Austria.** Immigration explains about a tenth of the regional variation in the change of the FPÖ's share (Halla, Wagner and Zweimüller 2017, JEEA 15:1341-1385, abstract). In Upper Austria in 2015, municipalities that housed refugees moved about 4 points away from the FPÖ, while those only passed through moved about 1.5 points towards it (Steinmayr 2021, REStat 103:310-327, abstract).
- **Climate.** Unusually warm days raise the vote of Green parties a little, about 0.8 points per additional warm day and month (Hoffmann et al. 2022, NCC 12:148-155, press text). Other studies find nothing.
- **Disasters.** The federal response to the Elbe flood of August 2002 gave the governing party about 7 points in the affected areas; a quarter of it was left in 2005 and nothing in 2009 (Bechtel and Hainmueller 2011, AJPS 55:852-868, abstract). The gain came from the response, not from the flood.
- **Scandals.** A meta-analysis (Praino and Stockemer 2022, abstract) finds losses of a few points for the persons concerned. After the Ibiza video of May 2019 the FPÖ fell from 26.0 to 16.2 percent, and it stood at 28.8 percent five years later. A scandal is deep and does not last.
- **Attention fades quickly.** The news module already holds two half-lives, 2.2 and 17 days (`docs/modules/news.md`).

## 4. Long trends

- **Dealignment and volatility.** Net change between elections grew in most Western European countries from 1950 to 2013 (Dassonneville and Hooghe 2015, abstract). In Austria SPÖ and ÖVP together held 93 percent in 1975 and 47 percent in 2024 (record of the ministry, read).
- **Turnout** at National Council elections fell from 97 percent (1949) to 75 percent (2013) and then rose to 80 (2017), 76 (2019) and 78 percent (2024). Compulsory voting ended state by state until 1992, and it distorts older values.
- **Age, education, town and country.** Exit polls (memory) show the Greens and NEOS strong among the young and the graduates, the ÖVP among the old, the FPÖ among people with an apprenticeship. The microdata are not open for this use (section 8). What open data carry is the size of the municipality: `regions/austria/politics/settlement.csv`.

## 5. How far do world and European events reach?

- **State elections** follow the national tide and punish the parties of the federal government (second-order elections, Reif and Schmitt 1980; Schakel and Jeffery 2013, abstracts).
- **Party families** move together over decades. The table `tide.csv` gives the mean share over 17 countries. From the start of 1985 to the middle of 2023 the social democrats lost about 11 points and the radical right gained about 9. Within one term the family moves by one or two points, a single party by five to ten.
- **New parties** enter more often where their family has just succeeded abroad (Van de Wardt et al. 2024, 2,191 new parties in 17 systems, abstract).
- **Shocks** (oil 1973 and 1979, asylum 1992, 2015 and 2022, banks 2008, pandemic 2020, prices 2022) reach all countries at once. Their effect depends on who governs. The pandemic first raised governments, then produced a protest list in Austria (MFG, 6.2 percent in Upper Austria in 2021, 0.4 percent nationally in 2024).

## 6. Austria

### 6.1 The record

`regions/austria/politics/elections.csv` holds 24 National Council elections and 157 state elections from 1945 to 2025, by camp and with turnout. Regularities that are visible in it:

- **Four periods:** two parties and a small third camp (to 1983); the rise of the third camp and the Greens (1986 to 1999); collapse and recovery of the FPÖ after governing (2002 to 2013); three parties of similar size (since 2017).
- **The junior partner suffers:** the FPÖ fell from 26.9 to 10.0 percent (2002) and from 26.0 to 16.2 (2019), the Greens from 13.9 to 8.2 (2024, after governing).
- **State governors have a lasting bonus:** the governor's party holds its state for decades. The change of the office has been rare: 10 changes of the party in nine states since 1949.

### 6.2 Splits and new lists

| List | Origin | Politicians that moved | First national result | Origin before and after | What it had |
|---|---|---|---|---|---|
| DFP 1966 | SPÖ | one deputy, a former minister who had been expelled | 3.3 %, no seat | 44.0 to 42.6 % | a prominent founder |
| LIF 1994 | FPÖ | 5 of 33 deputies (February 1993) | 6.0 %, 11 seats | 16.6 to 22.5 % | a club in parliament, a known founder; out in 1999 with 3.65 % |
| BZÖ 2006 | FPÖ | government team; 12 of 18 seats by ParlGov; almost the whole branch of Carinthia, elsewhere few | 4.1 %, 7 seats | 10.0 to 11.0 % | one stronghold (about 25 % in Carinthia); 10.7 % in 2008, out in 2013 |
| Team Stronach 2013 | none (founder with money) | deputies from the BZÖ and the SPÖ | 5.7 %, 11 seats | BZÖ 10.7 to 3.5 % | about 13.5 million EUR for the campaign; dissolved in 2017 |
| Liste Pilz 2017 | Greens | one prominent deputy, three members of the club in the term | 4.4 %, 8 seats | 12.4 to 3.8 %, all seats lost | a known founder; 1.9 % in 2019 |

**Share of the origin's voters.** Transition estimates were not found under open terms. What the record gives is the share of the split in the sum of both lists: LIF 21 %, BZÖ 27 %, Liste Pilz 54 %. These are not flows: the FPÖ *grew* by 5.9 points beside the LIF. Two of the four true splits cost the origin votes, and only one of them destroyed it.

**Founded outside:** VdU 1949 (11.7 %, first vote of former members of the NSDAP), the Greens 1986 (4.8 %), NEOS 2013 (5.0 %, together with the former LIF), Liste Martin 2006 (2.8 %), Die Unabhängigen 1999 (1.0 %), Bierpartei 2024 (2.0 %).

**How hard is it?** `new_lists.csv` holds 14 new lists from 1949 to 2008 that stood in most of the country. Four passed 4 percent, two of them with sitting deputies. Small lists were left out, so the true rate is lower. Nobody without either deputies or a founder known in the whole country has ever passed 4 percent; the best such list had 1.4 percent. No list that entered this way has led a government.

### 6.3 Known failures of forecasts

- 2006: the ÖVP led in the late polls and the SPÖ won (memory).
- Aichholzer and Willmann (2014, Int. J. Forecasting 30:55-64, CC BY 4.0, **read**) explain the sum of SPÖ and ÖVP by the number of the election and by unemployment: R² 0.97, mean error 1.8 points in the sample and about 2.2 points when each election is left out. Forecast for 2013: 53.7 percent, result 50.8. The steady decline in the model then met 58.3 percent in 2017 and 58.6 in 2019, and 47.4 in 2024. **A trend that fits 60 years can break in one term.**

## 7. What accuracy is possible

| Kind of model | Error | Source |
|---|---|---|
| Polls of the last week | about 2 points per party, no growth of errors since 1942 | Jennings and Wlezien 2018, NHB 2:276-283, 351 elections, abstract |
| Structural model, months ahead, one large party or the government | about 2 to 4 points | Aichholzer and Willmann (read); other countries, abstracts |
| Polls and structure combined | better than structure alone, equal to polls near the day | Stoetzer et al. 2019, Political Analysis 27:255-262, abstract |
| Regression with post-stratification for small areas | needs large surveys by person | not possible with open Austrian data |

**Plain statement.** A model without polls can say who tends to lose and how wide the range is. It cannot say who wins a close election. For all camps together a mean error of 3 to 4 points is a good result, and the last result is a strong rival.

## 8. Data: used, and not usable

Used, with terms: `CREDITS.md`, rows 105 to 109 and flag 32. Not used:

| Source | Why |
|---|---|
| Eurobarometer microdata (most important issue) | registration at GESIS; not needed since the tables by country are open (section 9) |
| ParlGov release 2026 (CC0) | Harvard Dataverse refuses scripts; a download by hand is enough. Extends the European tide beyond June 2023. **For the owner** |
| AUTNES voter surveys at AUSSDA | scientific purposes only; not usable in a game |
| Chapel Hill Expert Survey, MARPOR | not needed; terms not checked |
| Poll archives (neuwal, APA-OGM, newspapers) | no terms found; not used |
| SORA/Foresight and OGM transition estimates | published in press texts, no licence |

The economic series start in 1960 (unemployment, prices) and 1950 (output), asylum applications in 1985. Before that the model has no input from them.

## 9. Second round (2026-12-27): evidence from 37 countries

Protocol and results: `docs/modules/politics-voters.md`, sections 11 to 13. Sources: ParlGov (development copy, provisional), AMECO, Eurostat, Standard Eurobarometer.

- **Aggregate Eurobarometer tables are open.** The volumes A of the Standard Eurobarometer on data.europa.eu have the two most important issues by country, twice a year. The licence is stated for each file: CC BY 4.0 or the reuse decision of the Commission. Read: 44 waves from June 2005 to November 2026, 28 or 29 countries each. In Austria immigration was named by 12 percent in 2012, by 56 percent in November 2015 and by 18 percent in November 2026.
- **Attention to migration did not help to predict the third camp** across the countries of the choice set, although the term acts only on a party that does not govern. Neither did asylum applications. This does not contradict section 3: the studies there explain the support of parties from month to month or between places, while here the change over a whole term is predicted, with 84 elections at most that have the series.
- **Cost of governing:** 7 percent of the own votes for the party of the head of government and 12 percent for a partner, 381 elections. This is the most useful cause.
- **Economy:** only the change of unemployment counts (5 percent of the own votes for each point); growth and inflation are close to zero once it is in.
- **Size of the gain:** 5 percent of the error of the last result, on unseen countries. A structural model without polls does not get far beyond the last result.
