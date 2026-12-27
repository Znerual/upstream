# Data on news, attention and uncertainty

Research date: 2026-12-25. Companion of [market-model.md](market-model.md) and [market-data.md](market-data.md). Fetcher: `pipeline/market_download.py`; entries in `pipeline/raw_sources.toml` (`market-*`).

**Use** and **Terms** as in [economy-data.md](economy-data.md): *ship* = derived tables may go into a possibly commercial game, with attribution; *offline* = only for checks on this machine; *blocked* = not obtained.
*Read* = the terms on the publisher's own site were read on the research date; *second hand* = from a search result. This is a technical reading, not legal advice.

## 1. Summary

- Free news data that may ship exist: Economic Policy Uncertainty, geopolitical risk, GDELT, page views of Wikipedia.
- **No free series measures the tone or the uncertainty of Austrian newspapers over a long period.** The German uncertainty index is the best substitute. The only index for Austria (World Uncertainty Index) counts words in the reports of one publisher, not in newspapers.
- Daily attention to single topics can be measured from July 2015 (Wikipedia), and in world news about places in Austria from April 2013 (GDELT knowledge graph). **The flood of August 2002 and the crisis of 2008 have no free daily source.**

## 2. News, uncertainty and tone

| Source | Content and coverage | Terms, decisive sentence | Use | Status |
|---|---|---|---|---|
| [Economic Policy Uncertainty](https://www.policyuncertainty.com/europe_monthly.html) (Baker, Bloom, Davis) | monthly index from newspapers: Europe from 1987, Germany from 1993, world from 1997, about 20 countries; **not Austria** | read: "This work is licensed under a Creative Commons Attribution 4.0 International License" | ship | downloaded |
| [Geopolitical Risk](https://www.matteoiacoviello.com/gpr.htm) (Caldara, Iacoviello) | monthly from 1985, long version from 1900, 44 countries; **not Austria** | read: "completely open access under the Creative Commons BY license" | ship | downloaded |
| [GDELT 1.0 events](https://www.gdeltproject.org/about.html) | events coded from news of the world with place, tone and number of mentions, 1979 to today; sources and tone scale change in April 2013 | read: "available for unlimited and unrestricted use for any academic, commercial, or governmental use of any kind without fee"; citation and link required | ship | all files to March 2013 and every fourth day after it, sums by day kept |
| GDELT knowledge graph 1.0 | themes, places and sources of articles by day from 2013-04; outlets under `.at` are nearly absent (about one article a day in June 2013) | as above | ship | two windows: May to October 2013, August 2024 to January 2025 |
| GDELT DOC 2.0 interface | share of articles on a term in Austrian outlets from 2017 | as above; one request in 5 seconds | ship | mostly refused (error 429) although the limit was kept; not used |
| [World Uncertainty Index](https://worlduncertaintyindex.com/data/) | quarterly, **Austria** included; words in the country reports of the Economist Intelligence Unit | read: "All Rights Reserved", no licence | offline | downloaded |
| [Daily News Sentiment, Federal Reserve Bank of San Francisco](https://www.frbsf.org/research-and-insights/data-and-indicators/daily-news-sentiment-index/) | daily from 1980, **United States only** | page read, no licence stated | offline | not downloaded, wrong country |
| News sentiment of the ECB (working papers 2616 and 3122) | euro area, Germany, France, Italy, Spain | second hand; no public series found | no | not found |
| News sentiment of the OeNB | | search without result | no | not found |
| Eurostat, surveys of the European Commission | already in the game (`economy-data.md`) | CC BY 4.0 | ship | used as target |

## 3. Attention

| Source | Content and coverage | Terms, decisive sentence | Use | Status |
|---|---|---|---|---|
| [Wikimedia Analytics API](https://doc.wikimedia.org/generated-data-platform/aqs/analytics-api/documentation/access-policy.html) | daily page views by article from 2015-07; German Wikipedia (all German-speaking readers, not Austria alone) | read: "Data provided by the API is available under the CC0 1.0 license" | ship | 23 articles requested, 22 usable |
| [Google Trends](https://support.google.com/trends/answer/4365538?hl=en) | search interest by country from 2004, relative scale | read: "You can use any information from Google Trends, subject to the Google Terms of Service"; attribution required. No official open interface was found; the page offers export by hand | offline until the terms for a product are cleared | not downloaded |
| [Media Cloud](https://mediacloud.org/legal/media-cloud-terms-of-use) | counts of articles by term and country | read: "designed for and is best fitted to academic, nonprofit, and journalistic research and not designed for use as a commercial tool" | offline | **blocked**: account and key |

## 4. Archives and events

| Source | Content and coverage | Terms, decisive sentence | Use | Status |
|---|---|---|---|---|
| [ANNO, Austrian National Library](https://www.onb.ac.at/nutzung) | digitised historic newspapers | read: the library "erklärt sich insofern auch mit einer Nachnutzung dieser Inhalte in der abrufbaren Webauflösung ausdrücklich einverstanden"; rights of third parties to be cleared by the user, scans by Google non-commercial for a time | possible for old issues | not downloaded: no overlap with the quarterly accounts (from 1995); of use for scenery and texts of old years |
| [APA-OTS](https://www.ots.at/) | press releases | terms not found (404), interface refused (403) | blocked | |
| ORF archives | broadcasts and online news | terms not found (404) | blocked | |
| [HANZE 3.1](https://zenodo.org/records/25014146) | floods with impacts in Europe 1870 to 2025, date, victims, loss; 48 for Austria | read: CC BY 4.0 (record on Zenodo) | ship | downloaded; gives the dates used here: 12 August 2002, 2 June 2013, 12 September 2024 |
| [EM-DAT](https://doc.emdat.be/docs/legal/database-license-agreement/) | disasters of the world | read: "free of charge for Non-Commercial Use, and subject to payment for Commercial Use" | offline | not downloaded; HANZE replaces it |

## 5. What the owner can do

1. **Media Cloud:** open a free account and create a key. It would give counts of articles in Austrian newspapers; its terms do not suit a product, so it would serve validation only.
2. **APA-OTS or the APA:** ask for counts of press releases or articles by topic and month from 1995. This would close the largest gap (2002, 2008) and give the first long Austrian series.
3. **GDELT through Google BigQuery:** needs a Google account with billing data. It would replace the sampling of the events and give the knowledge graph for all days.
4. **Google Trends:** decide whether single charts, exported by hand, are wanted for validation.
5. **Contact address:** the user-agent policy of Wikimedia asks for a way to contact the operator. A generic client name was accepted; no address was sent. Decide which address a program may send.

## 6. Proposed rows for CREDITS.md (not final; needed only when a table ships)

| Source | Licence | Text |
|---|---|---|
| Economic Policy Uncertainty | CC BY 4.0 | "Economic Policy Uncertainty Index: Baker, S. R., Bloom, N. and Davis, S. J. (2016), www.policyuncertainty.com, CC BY 4.0; changed: quarterly means, deviations from the past mean" |
| Geopolitical Risk | CC BY | "Geopolitical Risk Index: Caldara, D. and Iacoviello, M. (2022), www.matteoiacoviello.com/gpr.htm, CC BY" |
| GDELT | terms of use | "The GDELT Project, https://www.gdeltproject.org/" (citation and link are required) |
| Wikimedia page views | CC0 1.0 | none required; "Page views: Wikimedia Foundation, CC0" |
| HANZE 3.1 | CC BY 4.0 | "Paprotny, D. et al., HANZE database of historical flood impacts in Europe, doi:10.5281/zenodo.25014146, CC BY 4.0" |

If only fitted numbers (half-lives, persistence) go into a rule table, the source is named beside the number and no data ship.

## 7. Known gaps

- Registers of single newspapers, the national libraries of the neighbours and paid archives were not checked.
- Wikipedia page views mix Austria with Germany and Switzerland, and curiosity with concern.
- GDELT codes events with a program; the tone is that of the article, not of its economic content. Austria has a few hundred events a month before 1996.
