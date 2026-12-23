# Large outages of the electricity grid and black-start restoration

Evidence for the outage model (`docs/modules/outage.md`), collected 22 and 23 December 2026. Marks: **[read]** the text or table was read at the source;
**[chart]** read by eye from a figure; **[secondary]** a thesis or press article that reports others; **[abstract]** only an abstract or a search
summary was seen, so nothing of it is a rule of the game.

## 1. How the grid comes back

**Rules.** Regulation (EU) 2017/2196 [read, articles 3, 23, 25, 26, 42] requires a restoration plan of every transmission operator with a
*top-down* strategy (voltage from a neighbour) and a *bottom-up* strategy (own plants with black-start capability, fast resynchronisation and
island operation). Essential substations, control rooms and restoration services must work 24 h without external supply. A blackout is
the loss of more than 50 % of the load of a control area, or no voltage for three minutes (Regulation (EU) 2017/1485, Art. 18, quoted in [1]).

**Austria.** The national risk plan [1, p. 55-56, read] says that APG rebuilds the grid with the plant groups **Kaprun (Salzburg) and Malta (Carinthia), secured by
contract**, together with the emergency plans of the 110 kV operators. APG names neither units nor powers. Verbund [2, read] states that the
Hauptstufe (260 MW) and Klammsee keep Kaprun capable after a transformer was damaged in black-start tests at Limberg I.

**Which plants.** Table `regions/austria/blackstart_plants.csv`; its column `basis` says how each is known.

| State | Named in a source | Quality |
|---|---|---|
| Salzburg | Kaprun Hauptstufe, Klammsee | operator and ministry [1, 2, read] |
| Carinthia | Malta Hauptstufe; Innerfragant | Malta [1, read]; the unit and Innerfragant [3, secondary] |
| Tyrol | Prutz (Kaunertal), Silz, Jenbach (Achensee), Kalserbach, Amlach | state government with TIWAG [4, read] |
| Vorarlberg | Obervermuntwerk II; all storage plants of illwerke vkw as a class | operator slides [5, read]; [3, secondary] |
| Upper Austria | Linz Süd, Partenstein, Traun-Pucking; 19 of 33 plants are said to be equipped | [3, secondary] |
| Lower Austria | Theiß (gas, with battery and emergency set), Ottenstein | [3, secondary] |
| Vienna | Simmering, Donaustadt (gas) | [3, secondary] |
| Styria | Sölk | [3, secondary] |
| Burgenland | none | [3, secondary] |

Not public: the other 16 plants in Upper Austria, unnamed units in Salzburg and Carinthia, whether the Zillertal group, Kühtai or Reißeck can start alone, and
whether Danube plants can run an island. **Rule for these (estimated):** a storage or pumped-storage plant of at least 50 MW with a reservoir may
count as capable. The eight plants it adds carry `basis = rule` and are off by default. No Danube plant is assumed.

**Times stated for Austria.** Islands within about 1 h and the whole of Tyrol after about 5 h; Salzburg island within 45 min; Carinthia 2 to 3 h until the
start and up to 24 h until full supply [3, secondary]. APG's simulator needs 10 h to at most 24 h for the country [6, press, read]. A thesis citing the
Carinthian grid operator expects 25 % after 10 to 12 h and full supply after 20 to 30 h [7, secondary]. These are plans and exercises: **Austria has
no recorded nationwide restoration**.

**Phases.** Adibi [8, slides, read]: preparation 1 to 2 h, system restoration 3 to 4 h, load restoration 8 to 10 h. First sources: hydropower in 5 to 10 min
with high, combustion turbines in 5 to 15 min with 50 % chance of success. Load that returns after hours draws more than before (cold-load pick-up);
the effect is established [9, abstract], but no factor was found in a text that was read.

### Portugal 2025 in detail

From sections 5.1.2, 5.3 and 5.5.2 of the ENTSO-E report [11]. Only two plants had a black-start contract.

| Time (CEST) | Hours | Event |
|---|---:|---|
| 12:33 | 0 | blackout |
| 16:13 | 3.7 | hydropower plant Centro stands, after a trip by overvoltage, failed restarts and a trip by oil level |
| 17:26 | 4.9 | gas plant Norte stands, after an interlock held its breaker for hours and one loss by overspeed |
| 18:36 | 6.05 | 120 MW served; Spain gives voltage, no scheduled energy |
| 20:01, 20:22 | 7.5, 7.8 | the islands are synchronised, 376 and 457 MW |
| 00:22 | 11.8 | 4,237 MW |

Portugal has since contracted four black-start plants in place of two. In an island, load comes back in steps of about 5 % of the generation that runs (Zou, Farhat and Simpson-Porco 2025, Toronto; PJM Manual 36, which they
cite, could not be read). Section 6 of `docs/modules/outage.md` says how much of this the model shows.

## 2. What sets large outages off, and how often

| Event | Cause | Course |
|---|---|---|
| Italy, 28 Sept 2003 [10, read] | line flashover in Switzerland, cascade of the import lines | 50 / 70 / 99 % of the load after 6.5 / 10 / 15 h; 177 GWh; last customer after 18 h 12 min |
| Spain and Portugal, 28 April 2025 [11, read] | overvoltage cascade | Spain 25,638 MW and Portugal 5,900 MW lost; Spain 1,952 MW after 3 h, 9,566 MW after 7.4 h, 14,760 MW after 10 h; transmission grid complete after 15.5 h; Portugal 120 MW after 6 h, 4,237 MW after 12 h |
| South-East Europe, 21 June 2024 [12, read] | two 400 kV lines tripped over vegetation, N-1 violation not noticed, voltage collapse | Albania, Bosnia and Herzegovina, Montenegro dark |
| Splits of 4 Nov 2006 and 8 Jan 2021 | overloaded line, busbar trip | load shedding, no blackout of a whole country (2021 is scale 2 of 3 in [12]); 2006 not opened |

Two observations matter for the game. **Black starts fail**: 3 of the first 10 plants in Spain lost their island within an hour, and in Italy all attempts in Sicily
failed. **Reservoirs matter**: in Italy the accident came before the pumped-storage basins were full, and by noon the energy of these plants ran out.

**Frequency of collapses.** The incident reports of ENTSO-E list no scale 3 event in 2018 to 2023, one in 2024 and one in 2025. With Italy that makes six dark
countries among about 25 in 23 years, **0.01 per country and year** (order of magnitude: 2004 to 2017 were not searched for small systems). Austria's
expected number since 1961 would be 0.65, so a record without a case says little. That no case exists was not verified.

**Ordinary outages in Austria** [13, read]: 17 to 56 customer minutes a year without exceptional events (2005 to 2025). Exceptional regional events added 28.8 min in 2023, 37.2 in 2024 and
0.03 in 2025; the chart shows at least five more such years. Averaged over 21 years they give about **9 min a year**. Their mean
duration was 7.5 h in 2022 and 4.1 h in 2023. Causes 2023 / 2024 / 2025, share of all interruptions: atmospheric 18.0 / 16.8 / 9.7 %, exceptional events 23.9 / 10.3 / 0.2 %, network-internal
10.3 / 13.0 / 15.6 %, third parties 9.7 / 9.3 / 12.5 %, feedback 1.5 / 1.4 / 1.0 %. **By state nothing is published**: the reports list network operators. The texts name Carinthia and Styria for
snow and storms.

No frequency was found for floods at substations, for ice on lines, or for scarcity of power ("Dunkelflaute"): no load has been cut in Austria for lack of generation in
the reports that were read.

## 3. Consequences

**Cost.** Reichl, Schmidthaler and Schneider [14, working paper, read] give the loss by NACE section for all of Austria:

| Outage | Not supplied | Loss | Households | Manufacturing | Trade | Public |
|---|---:|---:|---:|---:|---:|---:|
| 1 h, August, 10:00 | 8.7 GWh | 149 million EUR | 1.92 EUR/kWh | 12.8 | 108.7 | 26.2 |
| 48 h, January | 424 GWh | 1,690 million EUR | 1.69 | 2.4 | 28.3 | 5.2 |

CEPA for ACER [15, read] has lower values for industry (basic metals 0.90, paper 0.50, food 2.08 EUR/kWh) and higher ones for households (9.01). The two studies
differ by a factor of 5 to 25 in the same branch: costs per kWh are an order of magnitude, not a measurement. A table by state, hour and duration
(BlackÖ) was not found.

**Water.** Survey of 273 Austrian suppliers with 5.26 million people [16, read]: of 4,612 works, 1,944 run without the grid, 632 have secured emergency power, 1,480 a connection for an external
set and 556 nothing (the rows of the table do not add up exactly). In a blackout of up to 72 h with 20 % less demand, **91 % of the people** have no
restriction, but only 54 % of the suppliers; lowest are Salzburg 71.5 % and Upper Austria 77.4 %. Suppliers without limits [chart]: 82, 75, 75, 62 and 54 % after 1, 12, 24, 48 and 72 h. These are
self-assessments, and the authors warn that suppliers may overestimate themselves. The German TAB report [17, read] is more pessimistic: pumps without
emergency power stop at once, pressure falls in outlying areas after 4 to 8 h, elevated tanks are empty after 8 to 24 h. ÖVGW W 74 was not obtained.

**Other services** [17, read], hours until failure: fuel stations at once; mobile base stations about 2 h (some 4 to 8 h); wastewater lifting pumps 0 to 4 h; dialysis centres 2 to 8 h; telephone
exchanges 2 h (rural) to 48 h (large cities); refrigerated medicines 24 h; emergency sets on farms 24 h; hospitals designed for at least 24 h; food warehouses 34 h on average.
Hours until a loss of output, by industry, were not found.

## 4. Models

| Model | What it gives | Use here |
|---|---|---|
| OPA, CASCADE, Manchester, branching process [18, read] | size distribution of cascades, density exponent 1.3 to 2.0, steep rise of the risk near the limit | shape of the trigger; the full models need line flows |
| Generator start-up sequencing (Sun, Liu and Zhang 2011) [abstract] | best order of plants, an integer programme | too heavy, and the order here follows from ties |
| Restoration phases (Adibi and Fink 1994 [abstract]; slides [8]) | times of preparation, start and pick-up | parameters |
| Resilience trapezoid (Panteli et al. 2017) [abstract] | fall, plateau and rise of the service | form of the output |

**Recommendation: island growth on nine nodes with hourly steps.** Each state is a node with load, plants and border lines. Voltage comes from black-start plants or live
borders and travels along the ties; a maximum flow limits what each state can feed; the load returns at a bounded rate. The trigger is a seeded hourly rate that rises with stress, and a
branching process gives the size. This is the smallest model in which a reservoir, a tie or a neighbour can be *the reason* why a state waits, which the game
needs for its explanations. It cannot say anything about voltage, frequency stability or single lines.

- **Measured:** course of Italy 2003 and Iberia 2025, outage statistics, electricity by state and sector, line ratings.
- **Published:** plant names (partly secondary), costs, water survey, hours to failure of services.
- **Estimated:** pick-up rate, tie and synchronisation times, cold load, collapse rate, all stress factors, restart hours of industries.
- **Game design:** spread of a collapse, frequency by kind of weather and season, the levers.
- **Cost:** measured 0.003 ms for a quiet season and about 0.06 ms with a nationwide blackout.

## 5. Costs of levers

One figure was found: the elevated tank Linz-Hitzing, 2,000 m3 with an emergency set, cost 8 million EUR in 2022 [19, read], thus 4,000 EUR per m3; one case, in a city.
No sourced cost was found for emergency power at waterworks, black-start equipment of a storage plant, or flood protection of a substation.

## Sources

1. BMWET, Risikovorsorgeplan Elektrizität 2026, <https://www.bmwet.gv.at> (AT_Risikovorsorgeplan_Elektrizität_2026_DE.pdf).
2. Verbund, press release 13 November 2025, <https://www.verbund.com/en/group/news-press/press-releases/2025/11/13/preparing-for-repairs-in-kaprun>.
3. Kohlweiß 2022, master thesis, University of Klagenfurt, chapter 5.2, <https://netlibrary.aau.at/obvuklhs/download/pdf/7736022>.
4. Land Tirol, press release on blackout preparation, 2021, <https://www.tirol.gv.at/presse/meldungen/meldung/bk-schallenberg-und-lh-platter-tirol-und-oesterreich-sind-gut-auf-ein-blackout-szenario-vorbereitet/>.
5. Türtscher (vorarlberg netz), Systemschutz und Netzwiederaufbau bei illwerke vkw, slides, 19 May 2022.
6. ORF, <https://orf.at/stories/3197056/>.
7. Glatz, master thesis, Graz University of Technology (cites Schmaranz 2014).
8. Adibi, Carnegie Mellon Electricity Industry Center, slides, 30 September 2004.
9. Schneider et al. 2016, IEEE Transactions on Power Systems 31(5).
10. UCTE, Final report on the 28 September 2003 blackout in Italy, April 2004.
11. ENTSO-E, Final report on the grid incident in Spain and Portugal on 28 April 2025, 20 March 2026.
12. ENTSO-E, Incident Classification Scale annual reports 2018 to 2025.
13. E-Control, Ausfall- und Störungsstatistik Strom, reports 2024, 2025 and 2026.
14. Reichl, Schmidthaler and Schneider, The value of supply security (APOSTEL), <https://www.tugraz.at/fileadmin/user_upload/Events/Eninnov2012/files/lf/LF_Reichl.pdf>.
15. CEPA for ACER, Study on the estimation of the value of lost load, 2018, tables G.1 to G.3.
16. BML and Umweltbundesamt, Strommangellage in der Wasserversorgung, 24 October 2023; charts from the slides of Scherer, Infotag Trinkwasser Tirol 2023.
17. Petermann et al. 2011, What happens during a blackout, TAB report 141, <https://publikationen.bibliothek.kit.edu/1000103292>.
18. Dobson, Carreras, Lynch and Newman 2007, Chaos 17, 026103.
19. Linz AG, press documents, opening of the Hochbehälter Hitzing, 23 May 2022.
