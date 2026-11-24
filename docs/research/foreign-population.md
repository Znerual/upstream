# Historical population and water connection abroad (research)

Status: research of 2026-11-24, implemented the same day (section Implementation at the end: what was built and how it
differs from the recommendation). All sources below were read or downloaded on 2026-11-24
unless another date is given. Downloads sit in `data/raw/<source>/` with a `SOURCE.txt` each (URL, date,
licence text as read); total about 110 MB.

## Problem

Foreign units (8.3 million people, 285 German, 104 Czech and 38 other units) keep the GHS-POP 1975 pattern
before 1975, and the demand tables apply Austria's national connection rates (`docs/modules/sites.md`, open
points). Austria avoids this by scaling the GHS-POP pattern to the municipal census totals
(`docs/research/population.md`, `zone_population.csv`). The same needs, per foreign municipality, a list of
`(date, population)` plus a municipality raster over the foreign cells. The search therefore asked for
municipal series first, gridded products second.

## Summary of findings

| Need | Best source | Licence | Result |
|---|---|---|---|
| Bavaria 1960-2025, 2,099 municipalities, current borders | GENESIS-Online Bayern table 12411-002 | CC BY 4.0 (read) | downloaded, checked |
| Bavaria 1950 (and census 1961, 1970, 1987), municipalities at the 1987 area | Heft 451 of the Landesamt (scan with OCR layer) | not stated for the volume; the Landesamt puts its publications under CC BY 4.0 | downloaded; cities read, full table needs parsing |
| Czechia 1869-2011, 14 censuses incl. 1950, 1961, 1970, 1980, 1991, 2001, 2011, 6,253 municipalities, 2015 structure | CZSO open data 170240-17 | CC BY 4.0 (read) | downloaded, checked |
| Municipality polygons with one code system for DE, CZ, SK, HU, SI, IT, CH | Eurostat GISCO LAU 2021 | free re-use, rules page not read | downloaded, codes join to both series |
| Small foreign parts (SK, HU, SI, IT, CH) | national totals (Eurostat demo_pjan 1960-2025) plus, optionally, a municipal series | Eurostat re-use policy | municipal series not found open for 1950-1970; see below |
| Gridded 1950-1975 for all countries | none usable | | HYDE (5 arc minutes) could not be downloaded; nothing at 1 km exists |
| Water connection Bavaria | Statistisches Jahrbuch 1972 (1969), LfU Merkblatt 1.1/1 (1979-2013) | cited figures | no value before 1963 found |
| Water connection Czechia | Krizz 1984 (1960, 1980), CZSO census table, Eurostat env_wat_pop (2000-2024) | CZSO CC BY 4.0 for the CZSO and Eurostat figures | partial |

Recommendation (details at the end): scale the existing GHS-POP pattern to municipal totals abroad exactly as at
home, with GENESIS (1960 onwards) plus Heft 451 (1950) for Bavaria, the CZSO set for Czechia, national
indices for the 38 small units, GISCO LAU 2021 as the single municipality boundary. About 5 to 8 working days.

## Bavaria

### GENESIS-Online Bayern (Bayerisches Landesamt fuer Statistik)

- Table 12411-002 "Bevoelkerung: Gemeinden, Stichtage (ab 1960, 10er-Schritte)", reference dates 31.12.1960,
  1970, 1980, 1990, 2000, 2010, 2020 and 2025; 2,099 municipalities including unincorporated areas, 96 Kreise,
  7 Regierungsbezirke, the Land. URL:
  `https://www.statistikdaten.bayern.de/genesis/online?operation=table&code=12411-002`.
- Territory: all earlier dates are recalculated to the area of 2025. Checked on Neutraubling (1960 4,203, 1970
  6,460) against Heft 451 at the 1987 area (1961 4,252, 1970 6,436), and by the fact that all 2,099 rows exist at
  every date. For the game this is the useful property: one municipality list for all dates.
- Licence, read on `https://www.statistikdaten.bayern.de/genesis/online?Menu=Impressum` (2026-11-24): "Die
  Veroeffentlichungen und Daten des Bayerischen Landesamtes fuer Statistik stehen unter einer Creative Commons
  Namensnennung 4.0 International Lizenz (CC BY 4.0). Vervielfaeltigung und Weiterverbreitung, auch
  auszugsweise, mit Quellenangabe ist gestattet."
- Access: guest, no login, but only through the web flow (open the table page, press "Werteabruf", POST the
  download form with `option=ffcsv`). The REST web service `genesisWS/rest/2020` rejects the guest account
  ("nicht berechtigt"), so scripted access needs a registered account (free). A short shell script reproduces the
  flow (not kept in the repo). Result: `data/raw/bayern-genesis/12411-002.csv`, 17,625 rows, ISO-8859-1,
  semicolon separated, keys are the 8-digit municipality key (AGS).
- Not obtained: the annual tables of the 12411 family (for example 12411-001, -003, -004, -005, -006, -007,
  -009) returned an empty result in the same flow, so I could not confirm which of them gives annual municipal
  values or from which year. The table list on the statistic page names about 40 municipal tables. The Regional
  database of Germany (`regionalstatistik.de`, Datenlizenz Deutschland Namensnennung 2.0, read in its impressum
  on 2026-11-24) offers the same family for all Laender; I did not retrieve a series from it. Ten-year steps
  from 1960 are enough for the game, since Austria's census dates are interpolated linearly too.
- Caveat on the Fortschreibung 1971-1987 (the 1980 column): it rests on the 1970 census and overstates the
  cities against the 1987 census: Munich 1980 1,298,941, census of 25.5.1987 1,185,421 (-8.7 %). The 1990 value
  (1,229,026) rests on the 1987 base. For 1980 and 1987 the census (Heft 451) is the better value; use the
  1980 Fortschreibung only if the step is accepted.
- The census tables 12111-101 ("Volkszaehlung") that GENESIS names for older census data returned nothing in
  the guest flow either.

### Heft 451 "Die Einwohnerzahlen der Gemeinden Bayerns ... von 1840 bis 1987" (1991)

- Every municipality at the area of 25 May 1987, census years 1840, 1871, 1900, 1925, 1939, **1950, 1961, 1970,
  1987**, 210 pages. URL:
  `https://www.destatis.de/GPStatistik/servlets/MCRFileNodeServlet/BYMonografie_derivate_00000690/Heft%20451_PDFA3b.pdf`
  (Statistische Bibliothek). Downloaded 29 MB. Census dates 13.9.1950, 6.6.1961, 27.5.1970, 25.5.1987;
  resident population (Wohnbevoelkerung) to 1970, population at the main residence in 1987.
- Format: scan with an OCR text layer. The cities (kreisfreie Staedte) and the district totals read cleanly with
  `pdftotext -layout`. The municipality pages do not: the print is slightly rotated, so name rows and number
  rows interleave. A word-coordinate parse (`pdftotext -bbox`) with a line fitted per row from the row-number
  column should work (the page also prints a running row number at the right edge and the district sums, which
  give a check), but my one attempt with a linear fit gave wrong rows on a Landkreis page; I did not finish it.
- Licence: the volume carries none in what I read. The Statistische Bibliothek page says "Copyright (c)
  Statistische Aemter des Bundes und der Laender. 2019 | Alle Rechte vorbehalten."; the Landesamt's own
  statement (above) puts its publications under CC BY 4.0. Treat as attribution use; ask the Landesamt before
  redistributing the extracted table. Only the 1950 column is needed from it.
- Statistik kommunal (per-municipality PDFs, `statistik.bayern.de/mam/produkte/statistik_kommunal/2020/<AGS>.pdf`)
  holds only 1840 to 1925 and 1987, not 1950; not useful.

## Czechia

CZSO open data set 170240-17 "Obyvatelstvo a domy v obcich podle vysledku scitani od roku 1869":

- Population (code 2406) and houses (2409) of 6,253 municipalities (6,250 in 2011) for 14 census dates: 1869,
  1880, 1890, 1900, 1910, 1921, 1930, **1950-03-01, 1961-03-01, 1970-12-01, 1980-11-01, 1991-03-03, 2001-03-01,
  2011-03-26**, recalculated to the municipal structure of 2015. Definitions: 1880-1950 present population, 1961-1991
  resident (registered), 2001 and 2011 permanent or long-term residence.
- Files: ZIP with one 30 MB CSV (UTF-8 with BOM, comma separated, one row per value), CSVW schema, documentation
  PDF. Page `https://csu.gov.cz/obyvatelstvo-a-domy-v-obcich-podle-vysledku-scitani-od-roku-1869`, released
  2017-05-05, corrected 2021-12-16. Direct download, no login. Downloaded and parsed.
- Licence, read on `https://csu.gov.cz/podminky_pro_vyuzivani_a_dalsi_zverejnovani_statistickych_udaju_csu`
  (2026-11-24): "Statisticke informace Ceskeho statistickeho uradu zverejnene prostrednictvim internetovych
  stranek https://csu.gov.cz jsou licencovany v souladu s CC BY 4.0", with the conditions that the licence terms
  be stated when data are redistributed, that changed or derived data be marked as such and not presented as
  unchanged official statistics.
- The municipality code (`vuzemi_kod`, for example 582786 for Brno) equals the LAU code of GISCO, so the join is
  exact: 6,250 of 6,250 codes of 2011 are in LAU 2021 (LAU has eight more codes, military districts and the
  like).
- Not obtained: municipal values after 2011 (the 2021 census and the annual 1 January register series). The
  2021 value of every municipality in the EU is in the GISCO LAU table (`POP_2021`), which is enough for the
  endpoint; annual CZSO municipal tables exist but I did not retrieve them.
- The older Historicky lexikon obci 1869-2005 (print, 2006) and the 2011 electronic update are the origin of
  this set; there is no separate bulk download beyond 170240-17.

## Small foreign parts (38 units: Slovakia 19, Hungary 9, Italy 5, Switzerland 3, Slovenia 2)

Only searched, not downloaded. These units hold, among others, the Slovak Danube section with Bratislava and the Hungarian
Sopron area (towns listed in `docs/modules/sites.md`).

| Country | Candidate | What I could establish | Open municipal 1950-1975? |
|---|---|---|---|
| Switzerland | BFS "Bevoelkerungsentwicklung nach institutionellen Gliederungen, 1850-2000" (federal censuses incl. 1950, 1960, 1970; opendata.swiss); BFS terms listed as "OPEN BY ASK" | from search results only; the opendata.swiss page returned 403 to my fetch; the municipal 1900-2000 set I found is the canton of Fribourg's, which is outside the domain | probably yes (by census), licence and format not verified |
| Italy | ISTAT municipal series 1951-2011 at historical borders, by region; 8milaCensus 1991-2011 | from search results only; licence not read | probably yes, not verified |
| Slovenia | SURS SiStat; censuses 1961, 1971, 1981, 1991, 2002 | a SURS census publication says use is allowed with source; municipal 1961/1971 not confirmed; Slovenian municipalities were reorganised in 1994 | not confirmed |
| Slovakia | Statistical Office; Retrospective Lexicon of the municipalities of the CSSR 1850-1970 (1978, print); censuses 1950-1991 | no open municipal table found; Slovak census figures were revised retrospectively | not found |
| Hungary | KSH census 1949, 1960, 1970, 1980, 1990 | settlement-level tables not found as an open download; only STADAT type tables and safe-centre microdata | not found |
| All | Eurostat `demo_pjan` national population 1960-2025 (API read: oldest 1960, latest 2025); UN WPP from 1950 | direct API, reuse policy of Eurostat (terms not read here) | national only |

Because 38 of 1,216 units belong here (the share of population was not computed; Bratislava is the largest
single place), I recommend not chasing municipal data for them: scale each unit with its country's
national population index (Eurostat from 1960, a fixed ratio from the national census of about 1950 before),
and accept that Bratislava grew faster than Slovakia (a local correction would need the Slovak historical
lexicon). This is the one place where the result stays an estimate.

## Gridded products

| Product | Coverage | Licence | Access | Verdict |
|---|---|---|---|---|
| GHS-POP R2023A (already used) | 100 m, epochs 1975-2020 | CC BY 4.0 | direct | no data before 1975 |
| HYDE 3.3, 3.4, 3.5 (Utrecht University) | 5 arc minutes (about 9 x 6 km in Bavaria), decadal and some annual, 10,000 BCE to 2023, 2024, 2025 | a mirror (datahub.io) lists CC BY 4.0 for 3.3; I could not read the licence on the Yoda pages | the repository (`public.yoda.uu.nl`, `geo.public.data.uu.nl`) answers every request with a proof-of-work bot challenge (Anubis); not downloadable without a browser, not attempted | too coarse (about one cell per 10 km unit) and not downloaded; at most a plausibility check of totals |
| ISIMIP histsoc population, hybrid 1950-2020 set (Chambers, Zenodo 3768003) | 0.5 degree (about 55 km) | read on the Zenodo record: open access; licence line not read | direct | too coarse |
| HISDAC-ES / HIPGDAC-ES | Spain only (1 km, 1900-2021) | Zenodo, open | direct | not our area; shows the cadastre-based approach has no European counterpart |
| Eurostat census grid 2021 (1 km) | 2021 | free re-use | direct | already noted in `population.md`; no history |

No 1 km reconstruction of the population of Europe back to 1950 turned up in two searches. The back-cast of the
settlements (HILDA+ built-up ratio, `docs/modules/sites.md`) therefore remains the way to shape the pattern before
1975, with municipal totals as the constraint.

## Water supply connection rates

All figures are shares of the population connected to public supply unless noted.

| Area | Year | Value | Source | Verified |
|---|---|---|---|---|
| Federal Republic (West) | 1961 (building census 6.6.1961) | 83.9 % of residential buildings (6,079.6 of 7,247.6 thousand) | Statistisches Jahrbuch 1963, p. 270 | read, buildings not persons |
| Federal Republic (West) | 1963 | 91.0 % | Statistisches Jahrbuch 1972, p. 238 | read |
| Federal Republic (West) | 1969 | 93.7 % | same | read |
| Bavaria | 1969 | 89.3 % (9,371 of 10,490 thousand) | same | read |
| Bavaria | 1979, 1983, 1987, 1991, 1995, 1998, 2001, 2004, 2007, 2010, 2013 | 95.9, 96.6, 97.3, 97.9, 98.2, 98.4, 98.6, 98.8, 98.9, 99.1, 99.2 % | LfU Merkblatt 1.1/1 (2015), Tab. 12 | read |
| West Germany | 1979, 1983, 1987, 1991 | 97.3, 97.8, 98.2, 98.6 % | same | read |
| Germany | 2000-2022 | 99.0 to 99.46 % | Eurostat `env_wat_pop` | read (API) |
| Czechoslovakia | 1960 | below 50 % (CR below 60 %, SR below 30 %) | Krizz 1984, from Statisticka rocenka CSSR | read, upper bounds |
| Czechoslovakia | 1980 | 70.3 % (CR 74.0 %, SR 62.7 %); Czech region values in Tab. 4 | same | read |
| Czechia | 1961, 1970, 1980, 1991, 2001 | dwellings with piped water 70.2, 81.4, 92.4, 97.0, 99.1 % (not the same measure: includes private well with pump) | CZSO census table 1.1.2 | read |
| Czechia | 2000 ... 2024 | 87.1 (2000), 91.6 (2005), 92.8 (2010), 94.2 (2015), 94.6 (2020), 95.1 % (2024) | Eurostat `env_wat_pop` | read (API) |
| Slovakia | 2002 ... 2024 | 83.9 to 90.7 % | same | read |
| Hungary | 1995, 2000-2024 | 90.0 %, then 99.9 to 100 % | same | read |
| Austria (for comparison) | 2000 ... 2024 | 88.9 (2000), 92.0 % (2024) | same | read; the game uses 0.93 for 2023 |

Gaps: no Bavarian or West German value for 1950 to 1957 (a search for 1957 turned up only East German series),
no regional (Kreis or Land) series before 1969, no Czech value between 1980 and 2000 apart from the CZSO
statement that the share rose by almost 10 points from 1990 to 92.8 % (2009) (search snippet, table 02.07 of
the CZSO water yearbook not opened), no 1950 or 1970 public-supply value for Czechoslovakia. The Statistisches
Jahrbuch volumes (Mannheim digitisation, one PDF per page) of the 1950s and 1960s are the place to continue
for the Federal Republic (Bavaria by Land appears in the 1960s volumes); I read only the 1963, 1967 and 1972 pages.

Reading for the game: Germany abroad is at 97 to 99 % from 1979, not Austria's 90 to 93 % (the effect is a few
percent of public withdrawal), Czechia 87 % in 2000, 95 % today; before 1970 the gap to Austria's 0.35 (1951) and
0.65 (1971) is large: Bavaria in 1969 was at 89 % against Austria's 65 % (a 1971 estimate in
`regions/austria/water_use.toml`), and the Czech Republic below 60 % in 1960 against 35 % at home in 1951. These
are national, so the Alpine foothills and Bohemian-Moravian uplands will be lower than the country figure.
Values for 1950 would be estimates (status `estimated`) until the 1950s yearbooks are read.

## Sample check

Known figures here are the published census values in Heft 451 (older census, area of 1987) and the Landesamt's
or CZSO's own series; I had no second independent source for Czechia.

| Place | 1950 | 1961 or 1960 | 1970 | Source and note |
|---|---|---|---|---|
| Munich | 830,833 | 1,085,067 (census 1961); 1,101,389 (31.12.1960) | 1,293,599 (census); 1,311,987 (31.12.1970) | Heft 451 and GENESIS; GENESIS is the year-end Fortschreibung, 1.5 % to 1.7 % above the census date value, consistent. The game shows 1.6 million for the city cluster in 1951 (GHS 1975 pattern over city and suburbs); Landkreis Muenchen had 96,475 in 1950, so the cluster would be about 0.93 million |
| Augsburg | 208,549 | 244,206; 241,671 | 254,233; 256,595 | same |
| Regensburg | 119,633 | 127,343; 126,018 | 133,066; 134,491 | same |
| Passau | 47,789 | 47,056; 47,760 | 48,797; 49,100 | same |
| Brno | 299,099 | 324,173 | 344,218 | CZSO 170240-17, 2015 structure (Brno 2011: 379,452; the 2015 structure counts municipalities incorporated later, so the 1950 value is not the city's census figure of that year; not compared with a separate source) |
| Znojmo | 25,146 | 27,456 | 29,645 | same (2011: 34,066) |

Other checks: Bavaria total 9,184,466 (1950 census), 9,515,479 (1961), 10,479,386 (1970), 10,902,643 (1987) in
Heft 451 against 9,494,939 (31.12.1960) and 10,561,110 (31.12.1970) in GENESIS; Prague 1950 1,057,570 and Jihlava
31,268 in the CZSO file; GENESIS 2020 total 13,140,183 equals the sum of `POP_2021` of the 2,230 Bavarian LAU 2021
units (13,140,183): the 43 GENESIS codes without a LAU code and the 174 LAU codes without a GENESIS code are
unincorporated areas with no residents in 2020.

Not checked: 1950 Czech city values against the published census of that year in its borders of the time; the
Bavarian 1950 value of any municipality other than the cities (the OCR table was not parsed).

## Boundaries

GISCO LAU 2021 (1:1 million, EPSG:3035), `data/raw/gisco-lau-2021/`: 98,188 units, with `LAU_ID` equal to the
Bavarian 8-digit key (AGS), the Czech 6-digit code and the equivalent in the other countries (counts: DE 11,001,
CZ 6,258, SK 2,927, HU 3,155, IT 7,903, CH 2,242, SI 212 in the rows beginning with those codes). The whole file is 32 MB.
The Bavarian part matches GENESIS 2025 exactly except for uninhabited areas (above); a few merges after 2021 would
need a small crosswalk if a later GENESIS year is added. Licence: not read verbatim (the GISCO page only points to
"download rules"); Eurostat's general policy is free re-use with attribution, plus an EuroGeographics notice on
boundaries. Read the rules page before the polygons ship. The 1:1 million generalisation is coarse against the 200 m cells; check the border towns (Passau, Neu-Ulm, Znojmo) in
the zone raster, or use the Bavarian (LDBV, VG250 of BKG, dl-de/by-2.0) and Czech (CUZK RUIAN) full-resolution
boundaries if the generalisation shows. Not tested.

## Recommendation

One approach: extend the existing zone scaling to the foreign municipalities. In the Rust code nothing changes in
principle; the pipeline writes a `zone_population.csv` per foreign catchment with the same columns.

1. **Boundaries.** Rasterise GISCO LAU 2021 polygons onto the terrain grid for all foreign cells (the Austrian
   municipality raster stays as is, since Statistik Austria's borders are better at home). Key: `<country>:<LAU_ID>`.
2. **Bavaria.** Rows for 1960, 1970, 1990, 2000, 2010, 2020, 2025 from GENESIS 12411-002 (decimal year
   `year + 1.0` for the 31 December values: 1961.0 and so on, the dates are year-end); 1950-09-13 and 1987-05-25 from
   Heft 451 after parsing; 1961 and 1970 census from Heft 451 only if one wants the census dates instead of
   the Fortschreibung. Drop the 1980 Fortschreibung (overstated cities) and let the interpolation run from the
   1970 census to the 1987 census. 1950 needs the parse of Heft 451's 1950 column: map names to AGS through the
   Kreis and name, verify each Landkreis sum against the printed sum. Fallback if the parse is not done: take
   the Kreis-level 1950/1960 growth (the district rows read cleanly) and apply it to the 1960 municipal values.
3. **Czechia.** Rows for 1950, 1961, 1970, 1980, 1991, 2001, 2011 from the CZSO set, with its own census dates;
   2021 from LAU `POP_2021`. Direct join on the municipality code. Population definitions change in 2001
   (permanent or long-term residence) but the step is small at municipality level.
4. **Small parts.** National index per country (Eurostat demo_pjan from 1960, an anchor at 1950 from the national
   census; UN WPP or the national yearbook), applied to the 1975 GHS value of the unit; flag the status as estimated.
   Optional later: Swiss and Italian municipal censuses if a unit warrants it.
5. **Pattern before 1975** stays the HILDA+ back-cast of settlements; the municipal totals now constrain it, so
   the Munich cluster drops from 1.6 million to about 0.9 million in 1950.
6. **Water connection abroad.** Per country series in `regions/<country>/water_use.toml`: Germany/Bavaria from the table above
   (1963 91 %, 1969 89 % for Bavaria, 1979 95.9 %, then the LfU values, 99.4 % in 2022) with 1950 estimated;
   Czechia from 1960 (about 55 %, estimated from "below 60 %"), 1980 74 %, 2000 87.1 %, then Eurostat; Slovakia 30 % in
   1960, 62.7 % in 1980, 83.9 % in 2002, Eurostat after; Hungary 90 % in 1995, 100 % from 2007 (earlier estimated).
   These replace Austria's table in foreign units; the 1950 to 1970 values stay `estimated`.

Effort: GENESIS and CZSO tables, LAU rasterisation and the CSV writer, about 2 days; Heft 451 parse and check,
1 to 2 days (the least certain part); national indices for the small parts and the water tables, 1 day; tests and
a check of the border units, 1 to 2 days. Total 5 to 8 working days. The decision that matters: accept the Heft 451
parse, or use the Kreis-level fallback for 1950 (loses within-Kreis detail but costs half a day).

## What did not work

- HYDE (Yoda repository): bot challenge, no download without a browser.
- GENESIS REST service with the guest user and several 12411 and 12111 tables in the guest flow: empty or rejected.
- Heft 451 municipality pages: the OCR rows do not line up with a simple linear row fit.
- Opendata.swiss BFS pages and several statistical office pages (Slovakia, Hungary, Italy, Slovenia): only search
  snippets, no download tried.
- Water connection before 1960: no value found for Bavaria, Germany or Czechoslovakia.

## Sources and access dates (all 2026-11-24)

- Bayerisches Landesamt fuer Statistik, GENESIS-Online `https://www.statistikdaten.bayern.de/genesis/online`,
  impressum `...?Menu=Impressum`, table 12411-002.
- Heft 451, Beitraege zur Statistik Bayerns, `https://www.destatis.de/GPStatistik/servlets/MCRFileNodeServlet/BYMonografie_derivate_00000690/Heft%20451_PDFA3b.pdf`.
- Regionaldatenbank Deutschland `https://www.regionalstatistik.de/genesis/online` (impressum read: Datenlizenz Deutschland Namensnennung 2.0).
- CZSO `https://csu.gov.cz/obyvatelstvo-a-domy-v-obcich-podle-vysledku-scitani-od-roku-1869`; terms
  `https://csu.gov.cz/podminky_pro_vyuzivani_a_dalsi_zverejnovani_statistickych_udaju_csu`; census table
  `https://csu.gov.cz/docs/107508/5b2575e9-f168-553a-bc43-b6d251d7d633/4131_1_1_2.pdf`.
- Krizz 1984, `https://geografie.cz/media/pdf/geo_1984089010022.pdf`.
- Statistisches Jahrbuch 1963, 1967, 1972 (Universitaetsbibliothek Mannheim digitisation, `digi.bib.uni-mannheim.de/fileadmin/statjahrb/`).
- LfU Bayern Merkblatt 1.1/1, `https://www.lfu.bayern.de/wasser/merkblattsammlung/teil1_grundwasserwirtschaft/doc/nr_111.pdf`.
- Eurostat API `env_wat_pop` (unit PC, `POP_PWS`) and dataflow `demo_pjan` (coverage 1960-2025 from the dataflow annotation).
- GISCO LAU 2021 `https://gisco-services.ec.europa.eu/distribution/v2/lau/`.
- HYDE `https://landuse.sites.uu.nl/datasets/` (version list only), Zenodo 3768003 (hybrid gridded demographic data).
- Search-only leads (not opened): BFS/opendata.swiss 1850-2000 population, ISTAT census series, SURS SiStat, Slovak Statistical
  Office census history, KSH STADAT.

## Implementation (2026-11-24)

Branch `pipeline/foreign-population`. The recommendation was followed with three changes: the boundaries are not GISCO
LAU (licence), the small parts are one zone per country (no municipal series needed), and the German cells outside
Bavaria got a proxy index. Code: `pipeline/bavaria_heft451.py`, `pipeline/population_abroad.py` (step population of
`build_country.py`), `regions/austria/population_abroad.toml`, `supply.connection_rate_by_owner` in
`regions/austria/water_use.toml` and `upstream-cli demand` (`demand_cmd.rs`), the zones abroad in `sites_export.rs`.
Module pages: `docs/modules/country.md` (section 4), `docs/modules/sites.md` (Sites abroad), `docs/modules/water-use.md`
(Connection to public supply by owner). Check: `docs/validation.md`, entry of 2026-11-24 on the population abroad.

**Boundaries.** The GISCO download rules (read on `ec.europa.eu/eurostat/web/gisco/geodata/statistical-units`,
2026-11-24) grant use "on condition that the data will not be used for commercial purposes"; commercial use needs a
EuroGeographics licence. The project's licence policy excludes that for game inputs, so LAU 2021 is not used. Instead:
Bavaria from BKG VG250 (layer GEM, dl-de/by-2.0, `data/raw/bkg-vg250/`), Czechia from CUZK RUIAN (`OBCE_P` of the state SHP
export, CC BY 4.0, `data/raw/cuzk-ruian-shp/`; its code equals the CZSO code, so the census join is exact), and for the
groups without municipal series one zone per country from the owner grid of the country model (Natural Earth, public
domain). The zones fill only cells that no Austrian municipality covers. Zone codes: Bavaria 100,000,000 + AGS, Germany
outside Bavaria 110,000,000, Czechia 200,000,000 + code, Slovakia 300,000,000 and so on (`code_offset`); zones.csv gets the
column `country` that marks a zone abroad. 2,064 Bavarian and 4,290 Czech municipalities and 7 country zones lie on the grid.

**Bavaria.** GENESIS 12411-002 at 31 December 1960, 1970, 1990, 2000, 2010, 2020 and 2025 (as 1961.0, 1971.0, ...), the 1980
Fortschreibung dropped, plus the censuses of 13 September 1950 and 25 May 1987 from Heft 451. **Heft 451 parse: used where
it validates, Kreis fallback elsewhere.** Every municipality page is read twice, the PDF's text layer (`pdftotext -layout`)
and a fresh OCR of the page image (`pdftoppm -r 300`, `tesseract -l deu --psm 6`, which follows the rotated lines). A row is
accepted when it has nine numbers, its 1961 and 1970 values are within 12 % of GENESIS 1960 and 1970, its 1987 value within
15 % of GENESIS 1990 and its 1950 value 0.5 to 2.2 times its 1961 value (the checks tie the row to its municipality key and
catch shifted or misread columns); two accepted readings that differ are discarded. The Kreis sums (municipality pages and
the overview pages, majority of the readings, ties to the text layer) are always used: the remainder of the 1950 (1987) sum
after the accepted rows is spread over the unread municipalities in proportion to their GENESIS 1960 (1990) value, which is
the research fallback (Kreis-level growth applied to the 1960 municipal values) restricted to the unread part. Result over
Bavaria: 1,322 of 2,078 municipalities read for 1950, 726 from the Kreis remainder, 28 (one Kreis outside the domain, its read
rows exceeded its sum) by the plain Kreis ratio, 2 kreisfreie Staedte without a readable row (Bamberg and Hof, outside the
domain); 23 of the 25 kreisfreie Staedte are read. In the domain: 642 municipalities with 80 % of the Bavarian 1950
population are read, 300 with 20 % filled. 8 of the 71 Landkreise close to within 0.2 % with read rows alone (a check of the
read values: no misread digit there). The scan itself is the limit: the page images are 170 dpi JPEGs, and in
Kreise such as Passau, Guenzburg, Donau-Ries, Erding and Oberallgaeu no row passes (those Kreise are pure Kreis fallback).
All city values of the sample check equal the printed census values.

**Germany outside Bavaria.** About 290,000 people in the domain live in Baden-Wuerttemberg (Iller left bank, Brenz and Egau
valleys), which the research did not cover. No municipal series was retrieved (the census volumes of the Landesamt
Baden-Wuerttemberg are scans like Heft 451). One zone of the German cells outside Bavaria takes its GHS-POP 1975 total
scaled back with the growth of the neighbouring Regierungsbezirk Schwaben (sum of the Bavarian series of AGS 097),
status estimated.

**Czechia.** CZSO 170240-17, censuses 1950 to 2011 with their dates (2015 structure), and the census of 26 March 2021 from
the CZSO census open data (`sldb2021_pohlavi.csv`, usual residence, CC BY 4.0, `data/raw/czso-sldb2021/`) instead of LAU
POP_2021. Usual residence (2021) is wider than permanent or long-term residence (2011): Brno 398,510 in the census against
382,405 in the register of 1 January 2021.

**Small parts.** One zone per country (Slovakia, Hungary, Italy, Switzerland, Slovenia, Liechtenstein), its GHS-POP 1975 total
scaled back before 1975 with the national population of UN WPP 2024 (1 July, `data/raw/un-wpp-2024/`, CC BY 3.0 IGO),
rows every five years from 1950.5; from 1975 the rows are the GHS-POP totals of the epochs, so the grid is unchanged there.
Status estimated; Bratislava grew faster than Slovakia, so its 1950s value is too high. Not chased: Swiss and Italian
municipal censuses.

**Connection rates.** Series per owner in `regions/austria/water_use.toml` (`supply.connection_rate_by_owner.<ISO3>`),
interpolated by year; `upstream-cli demand` takes them from `owners.csv`. Values and status in
`docs/modules/water-use.md`. All figures marked verified in the table above were re-read in their PDFs or the Eurostat
JSON (`data/raw/eurostat-env-wat-pop/`, dataset of 2026-07-03, which also gives Switzerland 99.2 % in 2012 and no series for
Italy or Slovenia). Italy, Slovenia and Liechtenstein keep Austria's rates. Before 1960 every value is an estimate.

**Effect on the country package** (units abroad, demand tables, mid-year):

| | 1951 before | 1951 after | 2023 before | 2023 after |
|---|---|---|---|---|
| People in units abroad | 6.92 million | 5.58 million | 8.34 million | 8.43 million |
| of them German units | 5.28 million | 4.12 million | 6.59 million | 6.66 million |
| of them Czech units | 1.38 million | 1.25 million | 1.44 million | 1.47 million |
| Connection rate German / Czech units | 0.35 / 0.35 | 0.74 / 0.40 | 0.93 / 0.93 | 0.995 / 0.950 |
| Public withdrawal of the units abroad | 248,000 m3/day | 371,000 m3/day | 1.68 million m3/day | 1.80 million m3/day |

**Sample check** (model: municipal total that scales the grid, interpolated at mid-year as the demand tables use it;
reference: census value, and for GENESIS the value of 31 December before; 2020: GENESIS 31.12.2020, Czech census 2021):

| Place | 1950 reference / model | 1961 reference / model | 1970 reference / model | 2020 reference / model |
|---|---|---|---|---|
| Munich | 830,833 / 830,833 | 1,085,067 (census), 1,101,389 / 1,111,919 | 1,293,599 (census), 1,311,987 / 1,301,457 | 1,488,202 / 1,481,451 |
| Augsburg | 208,549 / 208,549 | 244,206, 241,671 / 242,417 | 254,233, 256,595 / 255,849 | 295,830 / 294,274 |
| Regensburg | 119,633 / 119,633 | 127,343, 126,018 / 126,442 | 133,066, 134,491 / 134,067 | 152,270 / 151,433 |
| Passau | 47,789 / 47,789 | 47,056, 47,760 / 47,827 | 48,797, 49,100 / 49,033 | 52,415 / 52,324 |
| Brno | 299,099 (1.3.1950) / 299,870 | 324,173 / 324,868 | 344,218 (1.12.1970) / 343,365 | 398,510 (2021) / 397,119 |
| Znojmo | 25,146 / 25,217 | 27,456 / 27,532 | 29,645 / 29,552 | 33,736 (2021) / 33,760 |

The model values differ from the census only by the interpolation to mid-year (the 1961 model value lies between the
Fortschreibung of 31.12.1960 and 31.12.1970, 2.5 % above the Munich census of June 1961, as the research expected for the
Fortschreibung). On the map (settlement clusters with their suburbs, table years 1951 and 2023): Munich 982,000 and
1.93 million (before: 1.6 and 2.03 million; the research estimated about 0.93 million for city and Landkreis in 1950),
Augsburg 250,000 and 401,000, Regensburg 141,000 and 205,000, Passau 45,000 and 49,000, Brno 309,000 and 413,000, Znojmo
25,000 and 35,000. Munich's city lies only 71 % inside the unit network (its western and northern parts drain to the cut
tributaries Wuerm and Amper), which the demand of the units reflects.

Open points of the implementation: the Heft 451 values are an OCR of a 170 dpi scan, checked but not proof-read (20 % of
the Bavarian 1950 population in the domain is Kreis-level); the Landesamt's licence statement (CC BY 4.0) is not printed
in the volume, so ask before the extracted table itself is redistributed (only derived grid populations enter the
package); Baden-Wuerttemberg and the small parts are index estimates; the 1950s connection rates are estimates; Czech
values between 1980 and 2000 rest on a search snippet.
