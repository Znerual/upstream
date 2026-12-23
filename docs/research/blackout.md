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

### Recorded restorations

Load curves from inquiry reports [20 to 31]; points and way of reading in `sim/upstream-game/src/outage/testdata/restoration_*.csv`. Rate: share of the lost load per hour between 20 and 80 % (or the last recorded share). `o` held out.

| Case | Lost, GW | Live neighbours | Hours to 5 / 20 / 50 / 80 % | Rate per h | Read from |
|---|---:|---|---|---:|---|
| New York, August 2003 | 23.0 | yes, a part stayed in operation | - / 6.2 / 11.8 / 23.8 | 0.034 | text, 4 points |
| Ontario, August 2003 `o` | 21.0 | yes | - / 5.7 / 14.8 / 23.9 | 0.033 | text, 2 points |
| Eastern Denmark, September 2003 | 1.85 | yes | 1.6 / 2.8 / 4.6 / 5.8 | 0.20 | figure |
| Southern Sweden, September 2003 `o` | 4.7 | yes | - / 0.6 / 1.9 / 3.7 | 0.19 | figure, hourly means |
| Italy, September 2003 | 23.0 | yes | 2.0 / 3.6 / 6.1 / 12.3 | 0.069 | figure |
| Oahu, December 2008 `o` | 1.06 | no | 7.3 / 9.4 / 12.4 / 15.4 | 0.10 | figure |
| Northern India, July 2012 | 36.0 | yes | - / 3.7 / 8.4 / 11.4 | 0.078 | text, 2 points |
| Turkey, March 2015 `o` | 32.0 | yes | - / 2.4 / 4.9 / 6.6 | 0.14 | text |
| South Australia, September 2016 | 1.83 | yes, one line | 3.1 / 4.2 / 7.2 / - | 0.10 | text |
| Tenerife, July 2020 `o` | 0.42 | no | 1.3 / 2.5 / 3.6 / 5.8 | 0.18 | figure |
| Albania, June 2024 | 1.09 | yes | 0.2 / 0.3 / 0.4 / 0.6 | 2.56 | figure |
| Bosnia and Herzegovina, June 2024 `o` | 1.53 | yes | 0.8 / 1.3 / 2.0 / 2.7 | 0.41 | figure |
| Montenegro, June 2024 | 0.32 | yes | 0.9 / 1.1 / 1.3 / 2.2 | 0.57 | figure |
| Chile, February 2025 `o` | 11.1 | no | 4.4 / 6.1 / 8.1 / 14.0 | 0.076 | figure |
| Portugal, April 2025 | 5.9 | no, only after 6 h | 7.0 / 9.0 / 10.6 / - | 0.18 | text |
| Spain, April 2025 `o` | 25.6 | yes | 1.9 / 5.1 / 9.0 / - | 0.077 | text |

**Method, fixed before the estimate.** Logarithms, least squares; cases by date and name, odd ones fit, even ones held out, and one case left out at a time. Four models: a constant, size, live neighbours, both. A driver counts only if it
lowers the error in both tests. One rule was changed after the first look: the delay uses only the 10 records that begin at 10 % of the load or below.

| Error of the logarithm (held-out half / one left out) | Constant | Size | Live neighbours | Both |
|---|---|---|---|---|
| Rate, 16 cases | **0.82 / 1.13** | 0.85 / 0.90 | 0.82 / 1.16 | 0.95 / 0.90 |
| Hours to 5 %, 10 cases | 0.97 / 1.13 | 1.06 / 1.10 | 0.86 / 0.91 | **0.56 / 0.80** |

**Result.** There is no single rate: the median is 0.145 per hour (standard error a factor of 1.3), and single events differ from it by a factor of 3. That larger systems are slower is likely (exponent -0.45, standard error 0.14) but
not confirmed by the held-out half. The delay depends on live neighbours (a factor of 4.5) and on size. The share of hydropower could not be tested: 9 of 16 cases have much of it, and it goes together with size and region.

**Not used:** Croatia 2024 (a quarter of the load lost, the return is lost in the normal change of the load), Brazil 2009, Pakistan 2021, San Diego 2011, Argentina 2019 and Sri Lanka (only end points or tables by company), the split of the
UCTE grid in 2006 and Texas 2021 (load shed under control, no loss of voltage). The curves from figures are good to about 2 % of full scale.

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

**Waste water.** Survey of Austrian plants above 500 population equivalents, reference year 2022 [32, read]: in an unforeseen outage 163 of 312 plants, 6.1 of 11 million population equivalents, let the sewage out before the first stage;
48 plants work fully, 50 in part. Removal falls from 95 to 31 to 34 % (COD), from 81 to 11 to 19 % (nitrogen) and from 92 to 32 % (phosphorus). Of the operators of sewer pumping stations 15 % have fixed emergency sets, 60 % can connect a mobile
one and 24 % cannot. What happened in recorded blackouts: New York 2003 about 490 million gallons (1.9 million m3) of raw sewage [secondary, other reports give less], Cleveland 2003 about 60 million gallons [secondary], San Diego 2011
2.4 million gallons at pumping station 64 [secondary]. In Detroit all five waterworks and the sewage plant stood still in 2003 [secondary].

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
- **Estimated from records:** pick-up rate, delay to the first load, import ramp, restart of thermal plants.
- **Estimated:** tie and synchronisation times, cold load, collapse rate, all stress factors, restart hours of industries.
- **Game design:** spread of a collapse, frequency by kind of weather and season, the levers.
- **Cost:** measured 0.003 ms for a quiet season and about 0.06 ms with a nationwide blackout.

## 5. Costs of levers

**Elevated tanks.** Ten new Austrian tanks with published cost and volume, from 490 EUR/m3 (200,000 m3) to 7,100 (350 m3); median 1,400. List with sources in `regions/common/projects.toml` (`elevated_storage`); Linz-Hitzing with 4,000 [19] is
one of the dear ones. Prices are those of their year.

**Emergency power.** No cost per person served was found. One contract states power and price: a set of 250 kVA for the waterworks of Füssen, 292,900 EUR net, 1,170 EUR/kVA (TED notice 101799-2023) [read]. The 25 EUR a person stay an estimate.

**Flood and heat.** A threshold of about 1.2 m of water for substations is attributed to the manual of HAZUS, which could not be opened [secondary]; the 0.5 m of the model stay an estimate. Permits in Baden-Württemberg end at 28 degrees C as a rule
[read, state government]; no Austrian permit was found, nor data on the power lost.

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
20. DGA Consulting for the AEMC, International comparison of major blackouts and restoration, 2016 (Italy, New York).
21. NYISO, Final report on the August 14, 2003 blackout; NERC, update of 15 August 2003; US-Canada Power System Outage Task Force, final report 2004.
22. Elkraft System, Power failure in Eastern Denmark and Southern Sweden on 23 September 2003, final report, <https://ens.dk/media/483/download>.
23. Svenska Kraftnät, Elavbrottet 23 september 2003.
24. POWER Engineers for Hawaiian Electric, investigation of the 2008 Oahu island-wide outage.
25. Central Electricity Regulatory Commission and enquiry committee, grid disturbances of 30 and 31 July 2012.
26. ENTSO-E, Report on blackout in Turkey on 31st March 2015.
27. AEMO, Black System South Australia 28 September 2016, final report, 2017.
28. Red Eléctrica, report on the incident of 15 July 2020 in the system Tenerife - La Gomera.
29. ENTSO-E, Final report on the grid incident in South-East Europe on 21 June 2024, February 2025.
30. Coordinador Eléctrico Nacional, EAF 089/2025 (Chile, 25 February 2025).
31. NEPRA, inquiry report on the total power system collapse of 9 January 2021 (Pakistan; synchronisation of the plants). Addresses of 20 to 31: `pipeline/raw_sources.toml`, `blackout-reports`.
32. BML and Umweltbundesamt, factsheet Strommangellage in der Abwasserentsorgung, <https://info.bml.gv.at/dam/jcr:084b3160-f23e-4b36-a98e-9a965de62363/Factsheet-AW-Strom.pdf>.
