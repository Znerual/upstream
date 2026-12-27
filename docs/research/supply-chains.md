# Supply chains of the economic model: data and plan

Research date: 2026-12-25. Companion of [economy-data.md](economy-data.md) and `docs/modules/economy.md`. Three parts: trade between the
states, foreign links, links between firms. Fetcher of the new downloads: `pipeline/chains_download.py`.

**Use** and **Terms** as in economy-data.md: *ship* = derived tables may go into a possibly commercial game with attribution; *offline* = checks on
this machine only; *read* = the licence was read on the publisher's own page or in the licence field of its record on 2026-12-25; *second hand* = from a
search result. A technical reading, not legal advice.

## 1. Trade between the states

| Source | Content | Terms | Use | Status |
|---|---|---|---|---|
| Statistik Austria, STATcube "Gueterverkehr auf Oesterreichs Strassen" and "Schienengueterverkehr in Oesterreich ab 2017" | tonnes and tonne-kilometres by state of loading and of unloading, road from 2009 (no type of goods listed), rail with the type of goods (NST 2007) | Impressum of statistik.at: any use, also commercial, with the source named and changes marked, read; the terms of STATcube itself not read | ship | **blocked**: the tables exist only in the interactive database (guest session with accepted terms, or a key). The open-data files of the same statistics have no region |
| Eurostat `road_go_na_rl3g`, `road_go_na_ru3g` | tonnes loaded and unloaded by region and type of goods, national transport, 2008 to 2025: the two margins, no pairs | CC BY 4.0, read | ship | on disk; checks the surplus of a state by type of goods, not the pairs |
| Eurostat `tran_r_rago` | rail, region to region | | | the 81 Austrian pairs are empty or confidential |
| Statistik Austria, Danube shipping (`OGD_gvd_waren_GVD_W_2`) | loading and unloading region | CC BY 4.0, read | ship | three states only: not used |
| PBL, trade between the NUTS 2 regions of 2013 (Thissen et al.), as the file `Code/REGIO/Trade Data EU 2013 ref.xlsx` of Zenodo 7765776 | origin by destination, ten groups of industries, million EUR; built from regional freight statistics and business flights | licence field of the Zenodo record: CC BY 4.0, read; the terms of PBL for this file were not found | ship with that reservation | downloaded |
| Huang and Koutroumpis 2023, "European Multi Regional Input Output Data for 2008-2018" (Zenodo 7765776) | 272 regions, ten groups, modelled from road freight | CC BY 4.0, read | ship | downloaded with the file above |
| Regional tables of the nine states (in the same archive, `Code/Technical validation/Austria`; hybrid tables of about 2011 that the authors obtained from others) | imports from and exports to the rest of Austria by product | third-party data inside a CC BY archive | offline | downloaded |
| PBL EUREGIO 2000 to 2010 | world table with NUTS 2 regions, 14 industries | CC BY 4.0 (data.overheid.nl), second hand | ship | not downloaded (1.7 GB); same family as the trade file of 2013 |
| JRC RHOMOLO tables of 2017 | regional tables | CC BY 4.0 (record at data.europa.eu), second hand | ship | the download server did not answer on 2026-12-25 |
| WIFO and Joanneum MultiREG, ASCANIO | the Austrian multiregional models | not published as tables | no | |

No measured table of the trade between the states can be fetched by a program. The check therefore uses published tables that are estimates themselves:

1. **Candidates**: the present method (location quotient with delta 0.3, gravity with distance to the power of -1, RAS); the same with delta and the distance exponent fitted by
   group of products; the table of PBL used directly as the prior of the RAS; a radiation model (Simini et al. 2012), which has no free parameter.
2. **Fit and test**: fit on one half of the groups of the PBL table and test on the other half; then test every candidate against the regional tables of the nine states
   (share of the inputs that come from other states, share of the output sold to other states), which no candidate has seen.
3. **Further check**: surplus of loaded over unloaded tonnes by state and type of goods (Eurostat) against the surplus of supply over use of the cells.
4. **Effect in the game**: loss of the other states when the manufacturing of one state is closed for 13 weeks, and a flood case, before and after.

A candidate is adopted when it beats the present method on the held-out tables. The switch is a value of `[split]` in `regions/common/economy2.toml`, because the trade shares are
made when the package is built.

## 2. Foreign links

| Source | Content | Terms | Use | Status |
|---|---|---|---|---|
| Eurostat `naio_10_cp1700`, imported flows | imports of every product by using industry, 2010 to 2023 | CC BY 4.0, read | ship | on disk |
| Eurostat Comext `DS-059366` | imports and exports of goods that Austria reports, by partner and two-digit product, yearly from 2002 and monthly | copyright notice of Eurostat, read: reuse for commercial purposes with the source; excluded are the data that Austria declares at eight digits, and "data for countries other than" the EU, EFTA and the candidates. The second exception is read here as data *reported by* such countries, as in economy-data.md; the shipped table has five groups of partners, no single country | ship (groups of partners) | exports on disk; imports downloaded |
| Statistik Austria open data, `OGD_itgs_hvd_*` | imports and exports by partner and eight-digit product, 2022 to 2025 | CC BY 4.0, read by the search agent | ship | not downloaded; the fallback if the reading of the Eurostat exception is refused |
| Eurostat `sts_inpr_q`, `namq_10_a10`, `nama_10_a64` | output of industry by division and quarter from 1996 | CC BY 4.0, read | ship | on disk |
| CEPII BACI | world trade by six-digit product, 2002 to 2024 | Etalab 2.0, read by the search agent | ship | not downloaded (2 GB); not needed for Austria as reporter |
| WIOD 2016 | world table to 2014 | CC BY 4.0, read by the search agent | ship | not downloaded; too old for the structure of 2022 |
| OECD ICIO 2026; FIGARO outside Europe | world tables | unsettled; not for commercial reuse | offline | on disk, used for one comparison of the partner shares |
| UN Comtrade | world trade | redistribution and commercial use only with written permission, read by the search agent | no | |
| IHS Markit survey of critical inputs in Pichler et al. 2022 (Zenodo 7113762) | 55 by 55 industries, critical, important or not | the record says CC BY 4.0; the ratings are by IHS Markit, whose consent is not stated | offline | not downloaded; the model keeps its own rule |
| Statistik Austria, foreign trade by state | totals by state 2021 to 2025, top three chapters and partners | any use with the source | ship | not used: no product by partner by state; the cube is in STATcube (blocked) |
| New York Fed, Global Supply Chain Pressure Index | monthly from 1998 | redistribution under the same conditions: share-alike in effect, read by the search agent | offline | frequency of disruptions is counted from the trade record instead |
| Eurostat `nrg_ti_gasm` | gas imports by partner | CC BY 4.0 | ship | not used: after 2008 Austria reports the transit neighbour, not the origin |

Plan:

1. **Tables**: share of every imported input by group of partners (Comext, mean of three years), imported coefficients by using industry (Eurostat), exports by product and group. Services have
   no partner split and take the mean of the goods.
2. **Mechanism**: a closed share of the imports of a product from a group is an input of `shock.rs`. Imported inputs become inputs with stocks of their own; while no import is closed they never bind,
   so the present results do not change. A fall of the demand of a group is the second input (orders).
3. **Backtest**: the cross-section of the output of the manufacturing divisions (`sts_inpr_q`) in 2009, 2020Q1 to 2021 and 2022, estimated before each episode: present model (demand through the table) against demand plus the missing imports
   by product and group. The missing imports must come from outside Austria (imports of the whole euro area from the group, not those of Austria), because the imports of Austria fall with its own output.
4. **Demand by partner and product**: the test of 2026-12-23-16 is not repeated; the residuals of the exports contain the partners. The table of the exposure is reported only.
5. **Event**: a seeded foreign supply shock in the long-run path only if the backtest supports the mechanism; frequency from the months in which the imports of a product from a group fell far below their trend while the others did not.

## 3. Links between firms

| Source | Content | Terms | Use | Status |
|---|---|---|---|---|
| Austrian award notices (on disk, `economy-links`) | 1,771 awards of public buyers with register numbers | CC BY 4.0, read | ship | on disk |
| TED award notices 2006 to 2023, CSV | buyer and winner with national identifier, value, type of goods; about 3,400 to 5,700 Austrian award notices a year | legal notice of ted.europa.eu: "can be freely reused, for commercial or non-commercial purposes", read by the search agent | ship | fetcher written (`--ted`), run only if the awards on disk name too few of the firms |
| GLEIF level 2 | direct and ultimate parent by accounting consolidation | CC0, read | ship | on disk; `firms.csv` already carries the parent of the 324 subsidiaries |
| CERTH suppliers of 36 corporations; links of Flex and Jabil | named suppliers | CC BY 4.0, read | ship | on disk; checked against the firms of the tables |
| Wikidata | owner, parent, subsidiary; no property for supplier or customer (searched again) | CC0 | ship | ownership only |
| OpenCorporates | registers | ODbL, key needed | no | blocked and share-alike |
| Open Supply Hub | sites with the brands that named them | CC BY-SA 4.0, login | no | |
| Wikirate "Supplied by" | supplier relations entered by volunteers | CC BY 4.0, second hand; the site refuses programs | not used | a person would have to read the licence and export |
| ESEF reports (95 on disk) | no supplier or customer names in the tagged facts | | | nothing to use |
| FactSet, Bloomberg, MarkLines, VAT networks | the real networks | proprietary or restricted | no | |

No open data name the suppliers of private Austrian firms. The network is therefore synthetic, with the published properties of real ones:

- Bacilieri, Borsos, Astudillo-Estevez and Lafond (2026, Journal of Economic Dynamics and Control 187, 105313; read): the number of customers has a tail exponent of 1.4 to 1.6, that of suppliers 2.4 to 2.7, link weights 1.1 to 1.2; the logarithm of the number of customers rises by
  0.31 to 0.36 per unit of the logarithm of sales; the network is disassortative.
- Bernard, Dhyne, Magerman, Manova and Moxnes (2022, Journal of Political Economy; read): elasticity of sales to the number of customers 0.77.
- Bernard, Moxnes and Saito (2019; read): median distance of a link 30 km in Japan against 464 km for random pairs.
- Diem, Borsos, Reisch, Kertesz and Thurner (2022, Scientific Reports 12, 7719; read): 32 of 91,595 Hungarian firms each put about 23 % of the output of the network at risk; Diem et al. (2024, PNAS Nexus; read): the same
  shocks cost 11.9 % at firm level and 9.6 % in the table by sector, an underestimate of 18.7 % on average and up to 37.1 %.
- Ialongo et al. (2022, Scientific Reports; read, eq. 9): probability of a link `p = z s_out s_in / (1 + z s_out s_in)` with the purchases of the buyer from the sector of the supplier.
- Reisch, Borsos and Thurner (2026, PNAS Nexus 5(4), pgag091; arXiv:2503.20594; abstract and results read): in the value added tax records of Hungary 2014 to 2022 half of the supply links are gone after 13 months, 55 % of the links of
  a year are not present in the next, and links with a larger volume last longer. Monarch (2022, Review of Economics and Statistics 104; abstract read): 45 % of U.S. importers keep their Chinese supplier from one year to the next. Both are
  the turnover in normal times. No reviewed source was found for the time to replace a supplier that failed; a vendor survey gives 25 days (Ivalua 2026, press coverage). Used for `chains.link_change_per_week`; result in entry 2026-12-25-05.
- Dhyne, Kikkawa and Magerman (2022, Journal of the European Economic Association 20(5), 1933 to 1970; sections 1 and 2 read): the share of a supplier in the purchases of its buyer from the supplier's two-digit sector, Belgian firms 2012,
  has a median of 2.8 % and a mean of 22 % with a mass at 1, and is nearly unrelated to the size of the supplier. Used for `chains.share_alpha` and `share_beta`. Dhyne, Kikkawa, Mogstad and Tintelnot (slides of 2018, read): for most Belgian
  firms the largest supplier accounts for 27 % or more of all purchases.
- Pichler, Pangallo, del Rio-Chanona, Lafond and Farmer (2022, Journal of Economic Dynamics and Control 144, 104527; preprint arXiv:2102.09608 read, appendix B): stocks of inputs by industry as stocks over turnover from the Annual
  Business Survey of the United Kingdom, used together with a rating of every input as critical or not. The survey (Office for National Statistics, Open Government Licence v3.0) is the source of `shocks.stock_days_by_product`;
  the rating is from a private survey of analysts and was not looked for. Result in entry 2026-12-25-06.

Plan:

1. **Nodes**: every cell is split into its named firms, a few synthetic large firms with sizes from a Pareto tail, and the rest. Links are drawn from the seed inside every pair of cells with the probability above and heavy-tailed weights, then fitted
   so that every firm sells its output and every buyer keeps the sources of its cell. The table by products and states is therefore the exact sum of the network.
2. **Mechanism**: the weekly steps of `shock.rs` on the nodes. A disturbance that is the same for all firms of a cell gives the result of the cells exactly (test); the closure of one firm hits its customers and suppliers.
3. **Named links**: awards (buyer of the public sector to contractor) and parents (subsidiary to the group abroad) are fixed where the data name them.
4. **Measures**: loss of the closure of one large firm over the loss of the same closed output spread over its cell, against the range of Diem et al.; firms, links, memory and time.
5. **Interface**: sales and purchases of a named firm by counterpart, and its loss from the failure of a counterpart.

## 4. Blocked

1. **STATcube** (Statistik Austria): the tables of road and rail freight by state of loading and unloading. The owner opens `statcube.at` as a guest, accepts the terms and exports both tables as CSV into `data/raw/economy-freight/`; the comparison of section 1 then has a measured target.
2. **Firmenbuch key**: as before (economy-data.md, section 7).
3. **Wikirate**: a person reads the licence page and exports the relations "Supplied by", if the owner wants named supplier links beyond awards.
4. **Eurostat exception for countries outside Europe**: the owner decides whether shares of partner groups computed from the imports that Austria reports may ship; the fallback is the open data of Statistik Austria.
