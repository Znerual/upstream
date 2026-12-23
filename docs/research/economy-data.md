# Data for a deeper economic model

Research date: 2026-12-23. Companion of [economy-model.md](economy-model.md). Fetcher: `pipeline/economy_download.py`; entries in `pipeline/raw_sources.toml` (`economy-*`).

**Use** says what the licence allows: *ship* = derived tables may go into a possibly commercial game, with attribution; *offline* = only for checks on this machine; *no* = not used.
**Terms** says how the licence is known: *read* = the terms page or the licence field of the publisher was read; *second hand* = from a search result or a mirror; *not found*.
This is a technical reading, not legal advice.

## 1. Summary

- The Austrian part is well covered by CC BY 4.0 data: input-output tables with 64 products, quarterly and regional accounts, surveys, firm demography, industry of every registered company, balance-sheet quartiles.
- Global companies: Wikidata (CC0) and the US SEC (public domain) can be shipped. Coverage is good for the United States and Europe and poor for Asia and private firms.
- **Open named supplier links exist** (CC BY 4.0): the awards of Austrian public buyers (about 175,000 notices; half of the sampled awards carry a register number), 25,938 supplier entries of 36 corporations, and links from the filings of two
  electronics manufacturers. None of them covers the trade between private firms in Austria.
- Five sources need an action by the user (section 7). The most valuable is the free key for the Austrian company register, which gives the filed annual accounts.

## 2. Companies

| Source | Content and coverage | Terms | Use | Status |
|---|---|---|---|---|
| [Wikidata](https://www.wikidata.org/wiki/Wikidata:Licensing) | revenue, employees, industry, parents, identifiers; 59,492 entities with revenue, of which 8,691 are companies with a value since 2015 | CC0, read | ship | downloaded, 180 MB (through the QLever mirror) |
| [GLEIF](https://www.gleif.org/en/lei-data/access-and-use-lei-data) | 3,537,777 legal entities, 134,317 links to an ultimate parent; 44,160 active Austrian entities | CC0, read | ship | downloaded, 518 MB |
| [SEC EDGAR XBRL frames](https://www.sec.gov/search-filings/edgar-application-programming-interfaces) | revenue 2019 to 2025 of 6,974 filers, industry code of those above 1 billion USD | public domain; the policy page refuses automated access | ship | downloaded, 6 MB |
| SEC financial statement and notes sets | share of large customers in revenue | as above | ship | **blocked**: the server asks for a declared contact address |
| [filings.xbrl.org](https://filings.xbrl.org/) | annual reports of issuers in the EU, UK and others since 2020 (ESEF) | "At present, there are no restrictions on the ways that the data can be used", read; rights in the reports themselves are not addressed | offline | partly downloaded, slow server; Austrian issuers first |
| [Firmenbuch, high-value data](https://justizonline.gv.at/jop/web/iwg/register) | extracts and filed annual accounts of all Austrian companies, web service | CC BY 4.0, read | ship | **blocked**: needs a free key from JustizOnline |
| [Statistik Austria, industry of the Firmenbuch numbers](https://data.statistik.gv.at/) | 328,204 register numbers with five-digit industry | CC BY 4.0, read | ship | downloaded |
| [OeNB annual-account ratios](https://www.oenb.at/jahresabschluss) | quartiles of 38 ratios by section, division and size, 2020 to 2024 | CC BY 4.0 (catalogue entry), read | ship | downloaded, 2 MB |
| EU R&D Scoreboard | 2,000 largest investors in research | not found | no | **blocked**: EU Login |
| [OpenCorporates](https://opencorporates.com/) | register data worldwide | ODbL (share-alike), second hand | offline | not downloaded |
| Forbes, Fortune, trend Top 500, Orbis, Compass | rankings | proprietary | no | not used |

**Other national registers**

| Register | Content | Terms | Status |
|---|---|---|---|
| United Kingdom, [Companies House](https://www.gov.uk/guidance/companies-house-data-products) | company snapshot and accounts as free files | "We impose no rules or requirements on how the information on the public register is used"; page under OGL 3.0, read | open, not downloaded |
| Norway, [Brønnøysund](https://data.brreg.no/) | accounts of every company by interface (tested) | NLOD 2.0 for the entity register, read; not confirmed for the accounts | open, not downloaded |
| Slovakia, [Register of Financial Statements](https://www.registeruz.sk/cruz-public/home/api) | full accounts by interface | CC0, read | open, not downloaded |
| Estonia, [e-Business Register](https://avaandmed.ariregister.rik.ee/en/downloading-open-data) | key figures of all annual reports, revenue, employees | licence terms must be accepted; text not read | not downloaded |
| France, [SIRENE](https://www.data.gouv.fr/datasets/base-sirene-des-entreprises-et-de-leurs-etablissements-siren-siret/) | companies and sites, no revenue | Licence Ouverte 2.0, read | open, not downloaded |
| Denmark, Finland, Latvia, Czechia, Belgium, Japan, Korea, Taiwan, Brazil, stock-exchange lists | | not checked | open point |

These registers add mostly small domestic firms. They do not close the gap in Asia. Japan (EDINET) and Korea (DART) would, and should be checked next.

## 3. Links between firms

| Source | Content | Terms | Use |
|---|---|---|---|
| [CERTH, Supply Chains of 36 Corporations](https://zenodo.org/records/2561880) | 25,938 entries "is supplied by", 2015 to 2019, with address; mostly clothing and retail (Disney 6,666, Marks & Spencer 1,799), suppliers mostly in Asia. The company numbers may come from OpenCorporates | CC BY 4.0, read | ship, after a check of names and origin |
| [Mapping supplier and customer networks from SEC filings](https://zenodo.org/records/24369384) | links of Flex and Jabil from 726 filings, read by a language model, with the sentence as proof | CC BY 4.0, read | ship; only the description was downloaded (archive 236 MB) |
| **Austrian procurement awards** (core data under the BVergG 2018, [data.gv.at](https://www.data.gv.at/)) | public buyer to contractor, value, date, type of goods, often the company register number of both; at least 174,570 notices, among them ANKÖ 43,042, ÖBB 40,363, VEMAP 38,441, ASFINAG 21,125, BBG 19,911 | CC BY 4.0 for these publishers (catalogue entry), read; some other files are NC or ND | ship; sample of 2,466 notices downloaded: 1,743 awards from 638 buyers to 1,075 contractors, value in 1,720, register number in 910, industry through that number in 885, median value 138,000 EUR; 30 awards have "Wasser" in the name of the buyer. All notices need about a day at a polite rate |
| [SUPPLY_CHAIN-DATA_SCIENCE](https://github.com/WanYEE-LAB/SUPPLY_CHAIN-DATA_SCIENCE) | about 2,665 links of S&P 500 firms from annual reports | no licence | offline |
| Open Supply Hub | production sites, not trade links | CC BY-SA 4.0, second hand | offline |
| [IC-SPLC-v2](https://data.mendeley.com/datasets/txh3rrsh89/2) | chip industry, 2013 to 2025, names removed | not read | no use without names |
| Wikidata | no property for supplier or customer was found (property search for seven terms) | CC0 | nothing to use |
| FactSet, S&P Capital IQ; VAT networks of Hungary and Belgium | the real networks | proprietary or restricted | no |

**Conclusion.** No open data describe the private supply network of Austria. The agreed design, 64 products in 9 states with named firms attached, stands. The procurement awards are the best addition: they name who builds and supplies for public
buyers, including water and rail. Contractors with neither a register number nor a legal form in the name can be natural persons; the fetcher leaves them out.

## 4. Supply chains and regions

| Source | Content | Terms | Use | Status |
|---|---|---|---|---|
| [Eurostat](https://ec.europa.eu/eurostat/help/copyright-notice) `naio_10_cp1700`, `naio_10_cp15` | symmetric input-output table of Austria, 64 products, 2010 to 2023, domestic, imported, total; supply table | CC BY 4.0 with exceptions (below), read | ship | downloaded |
| Statistik Austria, input-output volumes | the same tables and published multipliers | reuse with source, read | ship | 2018 used as test |
| Eurostat FIGARO | trade of Austria with 45 countries by industry | as Eurostat; **non-European countries not for commercial reuse** | ship for Europe, else offline | Austria for 5 years and world output 2022 downloaded; the full matrix exceeds the limit of the interface |
| [OECD ICIO 2026](https://www.oecd.org/en/data/datasets/inter-country-input-output-tables.html) | world table 1995 to 2024 | **not settled**: an archived copy of the terms allows commercial use with attribution; the dissemination guide of the 2026 edition (read 2026-12-23) names no terms and marks every page "Restricted Use" | offline until the current terms are read | downloaded by hand 2026-12-23, 106 area codes in the files (the guide counts 96 economies), 50 activities; `pipeline/economy_icio.py` derives the exports of Austria by partner and the output by country and activity |
| WIOD | world table to 2014 | site not reachable | no | |
| EXIOBASE 3 | world table with environment | new versions non-commercial, read on Zenodo | offline | not downloaded |
| Eurostat regional accounts `nama_10r_*` | value added and employment to NUTS 3, about ten industry groups, 2000 to 2024; income, investment | CC BY 4.0, read | ship | downloaded |
| Statistik Austria `OGD_vgrrgr103` | regional accounts, finer groups | CC BY 4.0, read | ship | downloaded, not used yet |
| Eurostat `sbs_r_nuts2021` | local units and employees by state and two-digit industry, 2021 to 2024, some cells secret | CC BY 4.0, read | ship | downloaded |
| Statistik Austria, workplaces by municipality | enterprises, workplaces, employees since 2011, **no industry** | CC BY 4.0, read | ship | downloaded |
| Eurostat road freight `road_go_na_rl3g`, `road_go_na_ru3g` | loading and unloading by NUTS 3 | CC BY 4.0, read | ship | downloaded, not used yet |
| Eurostat foreign affiliates `fats_*` | foreign-controlled firms in Austria by industry and country | CC BY 4.0, read | ship | downloaded, not used yet |
| Foreign trade (Comext) | goods by partner | CC BY 4.0, but **not** data declared by Austria at eight digits | ship at higher level | `DS-059366` (CPA, two digits), `economy-world` |

**Eurostat exceptions.** Data of countries outside the EU, EFTA and the candidates (United States, Japan, China and others) need permission for commercial reuse. The world side of the game therefore does not rest on
FIGARO. The terms of the OECD tables are unsettled, so they stay offline as well. Shipped are the exports that Austria itself reports above eight digits (Comext) and the growth of GDP by country of the World Bank (CC BY 4.0).

## 5. Business cycle and expectations

| Source | Content | Terms | Use | Status |
|---|---|---|---|---|
| Eurostat `namq_10_*` | quarterly accounts 1995-Q1 to 2026-Q3 | CC BY 4.0, read | ship | downloaded |
| Eurostat `ei_bssi_m_r2`, `ei_bsco_m`, `ei_bsin_q_r2` (survey of the European Commission) | economic sentiment and industry since 1985, consumers since 1995-10, capacity use since 1996 | CC BY 4.0, read | ship | downloaded |
| Eurostat `une_rt_q`, `nasq_10_ki`, `irt_*`, `prc_hicp_midx`, `nrg_pc_*`, `ert_bil_eur_a` | unemployment, income and saving (from 1999), interest rates, prices, energy prices, exchange rates | CC BY 4.0, read | ship | downloaded |
| Eurostat `bd_*` | births, closures and survival of firms 2004 to 2024 (break in 2021) | CC BY 4.0, read | ship | downloaded |
| Eurostat `sts_rb_q` | registrations and bankruptcies by quarter, Austria only from 2019 | CC BY 4.0, read | ship | downloaded |
| WIFO Konjunkturtest | the national survey | not found | no | its harmonised results are in the European survey |
| KSV1870 insolvency statistics | long national series | not found | no | not needed for the prototype |
| OECD leading indicator | Austria | as OECD | ship | downloaded |
| [Penn World Table 11.0](https://www.rug.nl/ggdc/productivity/pwt/) | long history of countries | CC BY 4.0, read | ship | downloaded |
| Jordà-Schularick-Taylor Macrohistory | crises since 1870 | non-commercial, share-alike, read | no | |

## 6. Inputs for the future

| Source | Content | Terms | Use | Status |
|---|---|---|---|---|
| [Ageing Report 2027](https://economy-finance.ec.europa.eu/), and 2024 | potential growth of Austria to 2080 (0.7 to 1.1 % a year), labour, productivity | CC BY 4.0, read | ship | downloaded; **recommended trend** |
| OECD long-term scenarios | GDP of Austria and the world to 2100, six scenarios | as OECD | ship | downloaded |
| [IIASA SSP database](https://data.ece.iiasa.ac.at/ssp/) | five world scenarios | adapted licence: only research, science communication or policy advice, read | no | |
| IMF World Economic Outlook | five-year forecast | commercial reuse needs permission, second hand | no | |
| WIFO medium-term forecast | five years | not found | cite single numbers only | |

## 6a. Cost of water supply and sewerage

Folder `data/raw/economy-watercosts`; the model is in `docs/modules/economy.md`, section 5b.

| Source | Content | Terms | Use |
|---|---|---|---|
| Eurostat `nama_10_a64`, `nama_10_a64_e`, `nama_10_gdp`, `prc_hicp_aind` | price of the output of water supply, construction and manufacturing, wage per hour, consumer prices of water and sewage 1996 to 2025 | CC BY 4.0, read | estimates |
| [Statistik Austria, Baupreisindex](https://www.statistik.at/statistiken/industrie-bau-handel-und-dienstleistungen/konjunktur/baupreisindex) and [Baukostenindex](https://www.statistik.at/statistiken/industrie-bau-handel-und-dienstleistungen/konjunktur/baukostenindex) | civil engineering prices since 1975; cost index of water supply and sewerage (basis 2015 to 2025: +45 %) | any use, also commercial, with the source named and changes marked (statistik.at/impressum), read | comparison |
| [OeVGW Benchmarking 2003/2004](https://www.ovgw.at/uploads/Wasser/Abschlussbericht_OeVGW_Benchmarking_2003-2004.pdf) and [2025](https://www.ovgw.at/uploads/Wasser/Abschlussbericht_OeVGW_Benchmarking_2025.pdf) | staff 40 to 50 %, contractors 11 to 20 % of the running cost; life of mains 60 to 70 years, age ratio of the networks 55 % (2004) to 71 % | no licence stated | single figures cited |
| [Benchmarking fuer Klaeranlagen 2021](https://www.abwasserbenchmarking.at/downloads/public-reports/Oeffentlicher-Bericht-ARA-2021.pdf) | staff 37, electricity 17, residues 16, contractors 15, materials 11, others 5 % | no licence stated | single figures cited |
| [Technische Herausforderungen 2012](https://www.umweltfoerderung.at/fileadmin/user_upload/umweltfoerderung/betriebe/Wasser_Betriebe/Studien_Wasserwirtschaft/Technische_Herausforderungen_in_der_Siedlungswasserwirtschaft.pdf) | need for renewal of mains and sewers by age, life of sewers 80 years | all rights reserved | single figures cited |
| [Investitionskostenerhebung 2026](https://www.bmluk.gv.at/dam/jcr:6619fbd5-5a37-4f33-b032-10df59b9ca1e/Investitionskostenerhebung%20Siedlungswasserwirtschaft%202026.pdf) | 10.8 bn EUR for 2027 to 2033, of which 6.9 bn EUR renovation | no licence stated | check of the size of the renewal |
| [Energy study of the drinking water supply](https://www.bmluk.gv.at/themen/wasser/nutzung-wasser/wasserversorgung/energiestudie-neunteufel.html) | 257 GWh in 2022, 25.3 kWh per person | no licence stated | read, not used |

Not found: a cost structure of Austrian water suppliers after 2004 (the later benchmarking reports publish no costs), and the share of electricity in their running cost.

## 7. Actions only the user can take

1. **JustizOnline:** request the free key for the Firmenbuch service at https://justizonline.gv.at/jop/web/iwg/register (login with ID Austria or USP; application for "Unternehmensdaten gemaess Anhang 5 der DV (EU) 2023/138"; the key is then in the profile, tab "Informationsweiterverwendung"). This gives real balance sheets of Austrian companies.
   The dataset page on data.gv.at returns 404. Known only from descriptions by others and to be checked with the key: product code FBW, SOAP endpoint https://justizonline.gv.at/jop/api/at.gv.justiz.fbw/ws, header `X-API-KEY`.
2. **OECD:** done, the ICIO 2026 archives are on disk. Open: read the current terms of use of oecd.org, or ask the OECD, whether derived tables may ship.
3. **SEC:** decide which contact address a program may send. No address was sent.
4. **EU Login:** open the R&D Scoreboard and read its licence.
5. **ESEF:** decide whether single revenue figures from annual reports may be shipped as facts. Until then they stay offline.

## 8. Known gaps

- Registers in Asia, stock-exchange lists and five European registers were not checked.
- Revenue in Wikidata is entered by volunteers. In the 82 companies with a value for the same year in Wikidata and at the SEC, 94 % agree within 5 % and 2 % differ by more than a factor of two.
- The parent links of GLEIF are incomplete: only 1,510 of 44,160 Austrian entities name an ultimate parent.
- Not evaluated: national freight between states, TiVA, AMECO beyond its use in `gdp.csv`, Maddison (already in the game), Statistik Austria foreign trade by state.
