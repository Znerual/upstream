# Cases behind the closures of lines, and the damage to waterworks

Written on 2026-12-29 (branch `game/class-c-2`). Purpose: to lift the rules on closed lines from estimates to ranges of class C (`docs/design/feature-classes.md`), where five independent
comparable cases exist. Result: debris flows and deep snow have a range; floods and the damage to waterworks stay estimates.

| Rule | Independent cases | Kind now | What is missing |
|---|---|---|---|
| Debris flows close a line | 8 events on railways of the graph 2012 to 2023; days from 80 events on roads and 5 on railways | C | a register of closures by line; the day and the place are not predicted |
| Deep snow blocks a road or railway for hours | 11 events on main roads of the graph 2012 to 2026; hours from 82 events; railways from the Swiss record | C | a count of ASFINAG or the state road services; the press list is not complete |
| Floods close a line | 4 on railways, 4 on the Danube; days on roads from 51 events | E, estimate | one more dated closure of a railway and of the Danube; the design level by line; a count for roads |
| Ice jams, debris flows and avalanches damage waterworks | none with cause, cost and number of works at risk | E, estimate | single cases with their cost, and how many works lie on such a path |

## 1. Sources

| Source | What | Licence |
|---|---|---|
| Historical DriveBC Events 2006 to 2025, Province of British Columbia | closures of numbered highways with cause, begin and end | Open Government Licence - British Columbia |
| National Road Database (NVDB), Norwegian Public Roads Administration, type 445 | slides on roads with the time of the closure; European and national roads | Norwegian Licence for Open Government Data (NLOD) 2.0 |
| Press reports and reports of authorities, named with each case | single facts: place, begin, end | quoted with their source |

`pipeline/closure_records.py` downloads the two records, `pipeline/closure_cases.py` makes the figures. No raw file is committed or shipped; the package holds the lengths of the events
only (`regions/common/transport.toml`, `[closures]`). No open record of Austria names the closures of roads or railways by cause: the register of the torrent service lists
events and not closed lines, ASFINAG and ÖBB publish single messages, and the traffic counts of the repository are daily means.

**Two slips in the search.** One request went to the programming interface of the catalogue of British Columbia before its robots.txt was read, which closes that path; afterwards only the allowed
download addresses were used, with the pause of ten seconds that it asks for. One request went to `api.db.nomics.world` in the same command that read its robots.txt, which refuses all robots; the
answer was not used and the host not asked again.

## 2. How long a road stays closed

Counted: closures of a whole road (both directions) by cause. Closures within three days of each other are one event with the median of its lengths. For debris flows and floods only closures of half a
day and more, because the rule of the game stands for closures that move freight.

| Country | Cause | Closures | half a day or more | Events of these | 10 % | median | 90 % | longest |
|---|---|---|---|---|---|---|---|---|
| British Columbia | debris flow | 218 | 98 | 60 | 0.6 | 1.0 | 2.7 | 21.0 days |
| Norway | debris flow | 105 | 41 | 20 | 0.6 | 1.0 | 11.9 | 18.7 days |
| British Columbia | flood | 197 | 96 | 51 | 1.0 | 2.2 | 9.0 | 55.7 days |
| British Columbia | snow | 143 | (12) | 82, all lengths | 0.5 | 3.4 | 9.8 | 26.9 hours |

**Before**, a debris flow closed a line for 1 to 4 days and one in twenty for 60 to 110, 5.3 days in the mean. That long tail came from single destroyed lines and is not in the 80 events. The mean is now 2.7 days
for roads and railways together. A flood closed a road for 1 to 6 days with the same tail; now the 51 events are drawn, 4.4 days in the mean.

Comparable: mountains with forest, snow melt and heavy rain, and numbered highways that carry freight. Different: longer detours and fewer crews in British Columbia, so a closure there may last
longer than on an Austrian motorway.

## 3. Debris flows on railways

### Cases on the railways of the graph, 2012 to 2023

| Date | Place | Line of the graph | Closed | Source |
|---|---|---|---|---|
| 17 June 2012 | Rottenmann to Trieben | Selzthal to Bischofshofen | not known; train derailed | [investigation report](https://era.europa.eu/system/files/2023-07/EUB_2012_06_17_ZK_m.Mure_u.ZE_Z611_zw.Rottenmann_u.Trieben.pdf) |
| June 2013 | Hochfilzen to Saalfelden; Lend to Taxenbach; Golling to Werfen | three lines | several days | `transport.md`, sections 2 and 15 |
| 2 July 2016 | St. Barbara-Wartberg | Bruck to Wiener Neustadt | not known; train derailed | [meinbezirk.at](https://www.meinbezirk.at/muerztal/lokales/mure-liess-gueterzug-entgleisen-d1790454.html) |
| 17 April 2018 | Retznei to Leibnitz | Graz to Spielfeld | "several days"; train derailed | [wetter.at](https://www.wetter.at/wetter/oesterreich-wetter/chaos-nach-sintflut-regen-in-der-steiermark-suedbahnstrecke-gesperrt/330286870) |
| 1 August 2018 | Pettneu | Landeck to Bludenz | 1.7 days | [vol.at](https://www.vol.at/arlbergbahnstrecke-gesperrt/5880227) |
| 3 July 2020 | Bad Hofgastein | Bischofshofen to Spittal | 2.7 days | [salzburg24.at](https://www.salzburg24.at/news/salzburg/pongau/tauernstrecke-nach-murenabgang-am-sonntag-wieder-frei-89780290) |
| 17 August 2020 | Scheifling | Klagenfurt to Judenburg | not known; train derailed | [orf.at](https://orf.at/stories/3177744/) |
| 16 May 2023 | Roppen; Straß in Styria, the same evening | Innsbruck to Landeck; Graz to Spielfeld | 7.4 days; not known | [tt.com](https://www.tt.com/artikel/30855109/nach-mure-zugverkehr-auf-strecke-imst-oetztal-bahnhof-ab-mittwoch-wieder-normal), [salzburg24.at](https://www.salzburg24.at/news/oesterreich/zug-kollidiert-in-strass-mit-mure-lokfuehrer-verletzt-138888112) |

Eight independent events, eleven closed lines.

**Left out of the count:** Zirl, 18 June 2011 (before 2012, and its line is not in the graph); Seefeld, 12 September 2023 (line not in the graph); Obertraun in June 2013 (line not in the graph); Gossensass on the
Italian side of the Brenner, 8 September 2026 (after the weather record of the package). Seefeld and Gossensass count for the length below. The count begins with 2012 because the archives of the press thin out before,
and ends with 2023, the last year of the weather in the package. The case of Straß was found after a first range from ten lines had been computed and before any campaign was played; the range was computed again.

### Length

Five dated closures: 0.7 days (Gossensass, 8 to 9 September 2026, one track open again; [tt.com](https://www.tt.com/artikel/30941865/nach-murenabgang-in-suedtirol-brennerbahn-wieder-eingleisig-befahrbar)), 1.7 (Pettneu, by the
announced end), 2.7 (Bad Hofgastein), 6 (Seefeld, by the announced end; [tt.com](https://www.tt.com/artikel/30864418/mure-bei-seefeld-hob-zug-aus-gleisen-aufraeumarbeiten-laufen-zugstrecke-bis-montag-gesperrt)) and 7.4 (Roppen).

### Rate

The rule of the game closes a line with the chance 1 - exp(-rate × weighted km) on a day on which the threshold of rain is met. Which rate fits is read from runs of the closures on the weather of 1961 to 2023
(`economy2_transport closures`, 20 seeds), counted from 2012 on:

| Rate per weighted km | 0.0027 | 0.0058 | 0.0148 |
|---|---|---|---|
| Closed railway lines a year since 2012 | 0.53 | 0.92 | 1.50 |

The record has 0.92 a year. Eight independent events have the 80 % interval 4.66 to 12.99 (Poisson), so the interval of the closures is 0.53 to 1.49 a year. **Range: 0.0027 to 0.0148.** The middle of
the range closes 1.20 lines a year, more than the record: hits grow less than the rate, because one storm cannot close a line twice. A press list misses cases and not the other way round, so this side is the more likely one.

Two other readings, reported and not used: by events a year the record (0.67) would need the upper end (0.68), because the model bundles its hits in fewer storms; the hits outside June 2013 alone (8 lines) would give
a rate near 0.004. Both lie in the range.

**What stays unknown.** At none of five dated places was the rule met on the day (`transport.md`, section 13). The number has the right size; the line and the day are chance.

## 4. Roads blocked by deep snow

### Cases on main roads of the graph, 2012 to 2026

| Date | Road | Source |
|---|---|---|
| 13 January 2012 | A21, S6, A9 | [vol.at](https://www.vol.at/schnee-sorgt-fuer-verkehrschaos-rund-um-wien/3141344) |
| 15 March 2016 | A21, until late morning | [wetter.at](https://www.wetter.at/wetter/oesterreich-wetter/schneechaos-a21-total-gesperrt-liveticker/227953187) |
| 14 January 2017 | B179 Fernpass, until noon | [wetter.at](https://www.wetter.at/wetter/oesterreich-wetter/schnee-chaos-brenner-gesperrt/265455766) |
| 2 February 2019 | A13 | [wetter.at](https://www.wetter.at/wetter/oesterreich-wetter/Schnee-Chaos-legt-Verkehr-im-Westen-lahm/366371581) |
| 20 March 2021 | A21 | [wetter.at](https://www.wetter.at/wetter/oesterreich-wetter/schnee-chaos-wiener-aussenring-autobahn-a21-gesperrt/470029251) |
| 1 November 2021 | A13, 2 hours | [orf.at](https://orf.at/stories/3235012/) |
| 3 to 4 February 2023 | A9 at Klaus, A10 at Zederhaus | [orf.at](https://orf.at/stories/3303920/) |
| 2 December 2023 | A21, A1 | [orf.at](https://orf.at/stories/3341612/) |
| 23 February 2024 | A13, 10 hours | [tt.com](https://www.tt.com/artikel/30876647/mehr-als-150-lkw-abgeschleppt-a13-nach-zehnstuendiger-sperre-wieder-frei) |
| 6 December 2024 | A10 at Flachau | [salzburg24.at](https://www.salzburg24.at/news/salzburg/schneechaos-auf-a10-im-pongau-lkw-haengen-fest-reittunnel-gesperrt-169694461) |
| 26 November 2026 | A21, A13 | [vienna.at](https://www.vienna.at/winter-weather-vienna-outer-ring-motorway-a21-closed/11519723) |

Eleven events in fifteen years, 0.73 a year. **Left out:** 3 December 2012 and 22 January 2022 (no road closed), 3 January 2019 on the A9 (an accident), 3 December 2020 at Kolbnitz (B106, not in the graph).
The many closed roads of January 2019 were closed for avalanche danger, which is another rule.

### Rate

| Factor on 0.003 per km of open road and day with deep snow | 0.42 | 0.645 | 0.94 |
|---|---|---|---|
| Events on roads a year since 2012 (within three days: one) | 0.48 | 0.73 | 1.10 |

The 80 % interval of eleven events in fifteen years is 0.47 to 1.11 a year. **Range of the factor: 0.42 to 0.94**, that is 0.0013 to 0.0028 per km. The old value, 0.003, was a judgement; it closed roads 1.18 times a year. A list
from the press is not complete, so the range is rather too low.

Check from the other record: in British Columbia 24 road days were closed on 612,000 km-days with 20 mm of snow (as water) and more, 0.00004 per km. The messages name the cause only in part and the traffic is thin there, so the figure
bounds nothing and was not used.

**Railways.** The chance per km comes from the Swiss record of trains 2018 to 2021 with its interval, 0.001 to 0.005 around 0.003 (`mobility.md`, section 5.2). The factor is drawn over 0.33 to 1.67. For more than 30 cm the record's interval is wider (0 to 0.018 around 0.007)
than what the factor gives (0.002 to 0.012).

**Hours.** Roads: the 82 events of British Columbia, 0.2 to 26.9 hours. The two dated Austrian closures (2 and 10 hours) lie inside. Railways: 3 to 16 hours, as before.

## 5. Floods

**Roads:** the days come from the 51 events of section 2. How often a road is flooded rests on its design level (100 years for motorways, 30 for others) and 200 m under water, both judgements. No open count of flooded main roads was found.

**Railways:** dated closures of Austrian lines by floods:

| Flood | Line | Closed |
|---|---|---|
| August 2005 | Arlberg | 102 days |
| June 2013 | Kufstein to Salzburg | about 10 days, announced |
| July 2021 | Golling to Werfen | about 2 days ([salzburg24.at](https://www.salzburg24.at/news/salzburg/oebb-strecke-von-golling-bis-werfen-ab-heute-abend-wieder-in-betrieb-106816165)) |
| September 2024 | new Western Line, Tullnerfeld | 91 days ([Lower Austria](https://www.noe.gv.at/noe/Westbahnstrecke_ab_Sonntag-_15._Dezember-_wieder_in_Vollb.html)) |

Four, and the press reports the long ones. The Northern Railway in March 2006 has no known length. **Danube:** June 2013, August 2020, June and September 2024: four. Both are below five, so the rule keeps its estimate and the mark
"Estimate, fewer than five cases". The number of floods that closed railways, about six in the 23 years 2002 to 2024 (80 % interval 0.14 to 0.46 a year), agrees with the rule (0.41 a year since 2002); it is no test, because the design levels were
chosen with 2013 in mind.

## 6. Waterworks

The search found sums for a flood year only: about 10 million EUR in Austria in 2002 and 2.7 million EUR in Vorarlberg in 2005
([study on extreme events and water supply](https://www.umweltfoerderung.at/fileadmin/user_upload/umweltfoerderung/betriebe/Wasser_Betriebe/Studien_Wasserwirtschaft/Auswirkung_v._Extramereignissen_auf_die_Wasserversorgung.pdf)). Reports on single
places name a spoiled spring or a broken main without its cost. No source says how many works lie on the path of a debris flow, an avalanche or an ice jam, so neither the chance of a hit nor the cost has a case. The rule stays an estimate.
