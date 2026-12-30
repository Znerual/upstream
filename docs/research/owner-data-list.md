# Data that waits for the owner (2026-12-30)

**The owner's rule (2026-12-30):** he sends no e-mails or written requests. He registers online and downloads by hand; the coordinator does the rest. An application under the freedom of information act is a written request too.

## 1. To do by hand

| Data set | What it unlocks | Where | What it takes; what the form asks |
|---|---|---|---|
| **Core data of the state road departments** (ANKÖ; CC BY 4.0 per data.gv.at) | State roads in the works on lines (`transport.md`, sections 26 and 27: place, size and payer; the state roads were left out before the test of section 27). Needs a protocol of its own before the notices are read | <https://ogd.ankoe.at/api/v1/notices> | No registration. Run the script (below); about 60 hours for 43,000 notices, may be stopped and resumed |
| **STATcube: road freight by pair of states** (cube `degvk_dtab`, Statistics Austria) | The trade between the states of the economic model, which differs from the published estimates most in the self-supply (validation 2026-12-25-02); the investment that `transport.md`, section 17, puts before the search for shared pairs. No criterion is written yet | <https://statcube.at/statcube/opendatabase?id=degvk_dtab> | **Guest access, no registration** ("Login als Gast"), 10,000 cells a table, download by click. The terms forbid programs, so by hand only; reuse with the source "STATcube - Statistische Datenbank von Statistik Austria". Not checked: whether the pair of loading and unloading state is free or marked "ABO" (paid, from 62 EUR for 14 days). Only lorries registered in Austria |
| **ENTSO-E Transparency Platform, terms of use** (the token was used on 2026-12-30; it lies in `~/.config/upstream/entsoe-token`, mode 600, outside the repository, and the scripts send it to the host of the interface only) | Whether outages and generation of plants (items 14 to 16) may serve for constants: the availability of the thermal plants by season passed its test and waits for it (`docs/modules/power.md`, section 8.4) | Terms and the list of data for free re-use, linked at the foot of <https://transparency.entsoe.eu/> | Open in a browser (a program gets HTTP 403) and save the page |
| **Firmenbuch web service, key** (CC BY 4.0) | Balance sheets of real firms (`economy-data.md`); `economy_download.py` skips the folder without the key | <https://justizonline.gv.at/jop/web/iwg/register> | Login with ID Austria or USP; application for "Unternehmensdaten gemäss Anhang 5 der DV (EU) 2023/138"; the key then stands in the profile (not checked again today) |
| **Bösch 2010, "Die Lawinenbedrohung der Arlberg Westrampe"; Tiefenthaler 1973, "Natur und Verkehr auf der Arlberg-Westseite"** | Counts of interruptions of the Arlberg line: a second record for the closures of the line (`transport.md`, section 22) | Vorarlberg state library | Visit or loan. Not verified that either holds dated counts |
| Trafikverket open interface, key (road closures in Sweden; not Austrian; whether it holds an archive is unknown) | A further record for the closures of the avalanches (`avalanche.md`, end) | <https://www.trafikverket.se/e-tjanster/trafikverkets-oppna-api-for-trafikinformation/> | Online registration and accepted licence; fields not read |
| **RTE data portal, account** (messages of unavailability by reactor, France, summers 2015 to 2026) | A new unseen test of the limits on the discharge of cooling water (`cooling-limits.md`, section 6: the test of 2026-12-29 missed, and its record held no message that ended before September). **Only if ENTSO-E does not serve:** the coordinator first reads with the token whether the unavailability of generation units (15.1.A to D) states the environmental cause; if it does, nothing is to do here | <https://data.rte-france.com/> | Online registration; fields and licence not read. Without any registration: a monthly copy of EDF's file from May 2027 on, which the coordinator can take |
| **Official flood zones HQ30, HQ100 and HQ300 with the present works** (hazard zone planning, BML; CC BY 4.0 per the INSPIRE record of the HQ100 zones; for HQ30 and HQ300 the licence is to be read in the record) | **Most useful for the flood damage:** they replace the undefended maps and the protected share, which failed in the third round (`docs/modules/flood-maps.md`, section 9.6). With them a law can be built and tested on U1 to U3, which are still unspent | <https://inspire-geoportal.ec.europa.eu/srv/api/records/cc6c107c-1ffb-4926-bbb2-02f835e6861a> (HQ100, October 2020, GML in a zip); search there for "Hochwasserüberflutungsflächen" for HQ30 and HQ300 | No registration known. The download host refuses programs in its robots file, so by hand; the record itself could not be opened from here (address taken from a search result). Put the zips into `data/raw/flood-zones-at/` |
| **Schroeer and Tye 2019**, J. Flood Risk Management 12(4), doi 10.1111/jfr3.12491 (CC BY 4.0): PDF, and Appendix S1 | Figure 3: claims to the disaster fund by year 1990 to 2014, 480 municipalities in the south-east: development data for cloudbursts and small rivers. Do not read values from the figure before a protocol exists | <https://pmc.ncbi.nlm.nih.gov/articles/PMC7003482/>, button PDF | No registration; the servers show programs a bot check, which was not passed around |
| EM-DAT (flood damage by event) | Little: HANZE, whose Austrian totals are used up, already draws on it; further events were not checked | <https://public.emdat.be/> | Online registration (name, e-mail, institution, purpose, not checked again); non-commercial use only, no redistribution. Not recommended |
| phaidra record `o:1312109` (University of Vienna) | unknown; it came up in the search for the limit levels | <https://phaidra.univie.ac.at/o:1312109> | Open in a browser: the server answers programs with a bot check, which was not passed around |

Other registrations that earlier research names and that were not checked again: Media Cloud key (`news-data.md`, section 5), Google BigQuery with billing for GDELT (the same), Destatis GENESIS account (`klimaticket.md`).

Command for the core data, from any directory (standard library only):

```
uv run --no-project python -I /home/ruzickal/Code/Privat/upstream/pipeline/ankoe_download.py \
    --out /home/ruzickal/Code/Privat/upstream/data/logs/transport-works-5 --hours 8
```

`--hours 8` stops after a night; the same command resumes. The robots file of the host excludes AI agents and says `ai-input=no`: decide whether a model may later be given the text of the notices, or ordinary programs only.

**Note for the coordinator.** The folder `economy-links` of `pipeline/economy_download.py` fetched 418 notices from ANKÖ on 2026-12-23. The address has been taken out of `PROCUREMENT` since (commit 1b69a9c3), so that a rerun by an agent no longer requests the host.

## 2. To decide, no download needed

**Limit levels of the Seewinkel.** They are published: Land Burgenland offers a study of December 2021 whose table 13 gives the release, warning and limit levels of all 18 sub-regions (`irrigation-record.md`, section 17, with the address). It states no open licence and is headed "Interner Bericht". Open: may the numbers, cited, be constants of the game, or only a check offline? With them criteria 19, 20, 30 and 32 of the irrigation can be run again (not blind).

## 3. Not obtainable under the owner's rule

| Data set | Only by | What stays untested |
|---|---|---|
| Closure logs of state roads (Vorarlberg since 2005, Tyrol since about 2013, Salzburg), Felbertauernstraße AG | written request | The rate of each stretch from the record (`transport.md`, section 23); the transfer of the place of closures to Austria (section 24); galleries and dams against closures stay out of the build menu (sections 22 to 25) |
| Closure logs of ÖBB-Infrastruktur (railways) and ASFINAG (motorways) | written request | The same for railways; a test of the closures of Austrian lines on winters not used before (`avalanche.md`, end). The switch `release` stays off unless another record is found |
| Speeds or lost time at motorway and railway works (ASFINAG, ÖBB); renewal programme of ÖBB by line and year | written request | The effect of works on the traffic: never tested, stays a judgement (`transport.md`, sections 26 to 28) |
| CESARE, the event and damage database of the authorities (GeoSphere Austria; since 2005, all hazards, by municipality; "derzeit nicht öffentlich", cesare.at) | written request | Flood damage by municipality and event: where a law puts the damage, not only how much (`docs/modules/flood-maps.md`, section 9) |
| Benefit-cost sheets of about 20 projects of the torrent and avalanche control | written request | Which entry carries the gain of a protection work (`transport.md`, section 23) |
| Ratings of the other six avalanche warning services, with permission for a fit | letter | A common law of the danger level fitted outside Tyrol (`avalanche.md`) |
| New limit levels of the Seewinkel (study on the system of observation, September 2023) | written request, unless published | Whether table 13 of the study of 2021 held in 2022 and 2023; limit levels of the Parndorfer Platte outside the 18 sub-regions, if any exist |
| Sales of the KlimaTicket and the state tickets; rail person-km by quarter (`klimaticket.md`) | written request | The holders' own travel; test U3 |
| Cantons of Uri and Bern, Iceland, Colorado (closures of roads) | written or records request | Further unseen records for the closures; not Austrian |

## 4. Searched on 2026-12-30, so that it is not searched again

**Closure logs: nothing found.** No open list of closures by road or line and day, and no count by year, for Vorarlberg, Tyrol, ASFINAG or ÖBB turned up. Read and empty: the yearly reports of the Tyrolean state roads of 2018 and 2025 (they name closures, count none; the other years were not read); the report on the holding in Felbertauernstraße AG for 2024; BOKU IAN report 121 (volume 1); the BOKU thesis on the life-cycle costs of temporary avalanche protection; Schweiger 2018 (TU Wien, natural hazards and railways). Web searches without a hit: parliamentary answers, Landtag answers of Tyrol and Vorarlberg, Rechnungshof and state audit reports, avalanche warning services and commissions, ASFINAG and ÖBB yearly and sustainability reports, Schienen-Control, theses. Those searches returned titles and summaries; a report that no search showed was not opened (most yearly reports of ASFINAG, ÖBB and the warning services among them). Not searched again: what `avalanche.md` and `transport.md` already list. The limit levels of Burgenland were found (section 2). `transport.md` records STATcube as "no open access"; the guest access of section 1 was found today.

Also seen: Statistics Austria offers files of the road freight by loading state and by unloading state, one side each (`GVK_auf_Oesterreichs_Strassen_Versand_Einladebundesland.ods` and its sisters on <https://www.statistik.at/statistiken/tourismus-und-verkehr/gueterverkehr/gueterverkehr-strasse/gueterverkehr-auf-oesterreichs-strassen>); licence not read, nothing taken.

**Flood damage by district or municipality: no open table found** (2026-12-30). Read: Landesrechnungshof Steiermark 2013 (damage of municipalities by year 2008 to 2012, whole state), the web page of CESARE. Not fetched, because the host names AI agents: projekte.ffg.at (final report of CESARE+PLUS), europepmc.org.
Not reached: the Joanneum paper of 2005 on the financing of natural hazards (an error page came back), WIFO studies of 2006 and 2016 (404). Found and kept closed for a later test: claims by state (Water 12, 1805, table 3) and the recognised damage of Carinthia and Tyrol (Rechnungshof 2025/35).
