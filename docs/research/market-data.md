# Data on share prices, dividends and yields

Research date: 2026-12-25. Companion of [market-model.md](market-model.md) and [news-data.md](news-data.md). Fetcher: `pipeline/market_download.py`; entries in `pipeline/raw_sources.toml` (`market-*`). Terms and use as in [economy-data.md](economy-data.md).

## 1. Summary

- **An Austrian share price history that may ship exists, although no exchange gives one.** The financial accounts of Eurostat (CC BY 4.0) publish the stock of listed shares issued in Austria and its transactions by quarter from 1999. Their difference is the change of prices: `r = (stock - transactions) / stock before - 1`.
  This implicit index moves with the index of the World Bank (correlation of the quarterly changes 0.87) and that of the OECD (0.87); see section 3.
- Every exchange, portal and academic library that was read forbids redistribution or commercial use, or could not be read.
- **Histories of single Austrian shares: none under terms that allow shipping or derived use.** The game must simulate single firms from their industry and a part of their own.
- For the long run only Jordà-Schularick-Taylor (non-commercial) and Shiller (no licence) are free to read. They serve as targets of validation and nothing of them ships.

## 2. Index histories

| Source | Series and coverage | Price or total return | Terms, decisive sentence | Use | Status |
|---|---|---|---|---|---|
| **Eurostat** [`nasq_10_f_bs`, `nasq_10_f_tr`](https://ec.europa.eu/eurostat/help/copyright-notice) | listed shares (F511) issued by residents of Austria, by financial and non-financial corporations; 1999-Q1 to 2026-Q2 | price, end of quarter, all listed shares | read: "Reuse of statistical data ... for commercial or non-commercial purposes is authorised provided the source is acknowledged" | **ship** | downloaded |
| [World Bank, Global Economic Monitor](https://datacatalog.worldbank.org/search/dataset/0037798/global-economic-monitor) | Austria and others, monthly, 1987 to 2026 (local currency from 1990) | price | read: "Creative Commons Attribution 4.0"; but the series is a calculation from Datastream and IMF data, and the terms add that the bank does not warrant "that it owns or controls all rights in all Materials" | offline until the rights of the third party are cleared | downloaded |
| World Bank, [market capitalisation](https://data.worldbank.org/indicator/CM.MKT.LCAP.GD.ZS) | percent of GDP, yearly 1975 to 2025, jumps in 1978 and 1998 | | same caution, source is the World Federation of Exchanges | offline | downloaded |
| [OECD](https://data-explorer.oecd.org/) share prices | **Austria monthly from 1957-01**, 839 values | price | terms page refused (403). Second hand: licence CC BY 4.0 for content from July 2024, while data of third parties may carry further restrictions. Unsettled, as in `economy-data.md` | offline | downloaded |
| Vienna Stock Exchange (ATX, ATX Prime, WBI) | from 1986 (ATX) | both exist | site refused the program (403). Second hand: market data and derived data need a paid agreement ("Derived Data Agreement") | **blocked**, no use | |
| ECB, [data portal](https://data.ecb.europa.eu/), EURO STOXX | euro area monthly and quarterly from 1986-12 | price, mean of the period | read: free reuse, but it "does not apply to third-party data without a prior permission from the originator"; the series is "provided by DataStream" | offline | downloaded |
| [Shiller](http://www.econ.yale.edu/~shiller/data.htm) | S&P composite with dividends, earnings, CAPE; monthly 1871 to September 2023 in this file | both can be computed | page read, no licence stated | offline | downloaded |
| [Jordà-Schularick-Taylor R6](https://www.macrohistory.net/database/) | 18 countries from 1870 to 2020, equity, bonds, bills, dividends; 16 with share prices; **not Austria** | both | read: "Creative Commons Attribution-NonCommercial-ShareAlike 4.0" | offline | downloaded |
| [Fama and French](https://mba.tuck.dartmouth.edu/pages/faculty/ken.french/data_library.html) | factors, Europe from 1990 | total | read: "We do not allow redistribution of the data in any form, including in software that is distributed" | offline | one file downloaded, not used |
| [FRED](https://fred.stlouisfed.org/legal/) | passes on the OECD series | | read: "for non-commercial, educational, and personal uses"; "Don't do any data mining, scraping or extraction of FRED data" | no | not used, the origin is better |
| Stooq | ATX daily | price | the download asks for a check of the browser; terms not found | **blocked** | not worked around |
| [Yahoo Finance](https://legal.yahoo.com/us/en/yahoo/terms/product-atos/apiforydn/index.html) | indices and single shares | both | read: no "income from the use or provision of the Yahoo APIs" without written permission. The clause that forbids redistribution of quotes was not found on the page read | no | not used |
| Bank of England, long series | share prices of the United Kingdom | price | read: "personal use or internal use ... for non-commercial purposes" | offline | not downloaded |
| World Bank, Global Financial Development | yearly return of Austria | price, yearly mean | source is Bloomberg | offline | seen, not used |
| Global Financial Data, Datastream, Bloomberg | | | proprietary (general knowledge, not read) | no | |

Yearly or monthly **means** (OECD, ECB, Shiller) make returns look correlated from month to month: the first autocorrelation of monthly changes is 0.23 to 0.28, and of quarterly changes measured at the end of the quarter 0.17 for Austria. Only end-of-period values were used for estimates.

## 3. The implicit Austrian index

| Quarterly changes in log points (100 x difference of the logarithm), 1999-Q2 to 2026-Q2 | Implicit (Eurostat) | World Bank | OECD (last month) |
|---|---|---|---|
| Standard deviation | 11.5 | 12.1 | 11.1 |
| Worst quarter | -43.4 (2008-Q4; a fall of 35 %) | -61.9 (46 %) | -63.0 (47 %) |
| Correlation with the implicit index | 1 | 0.87 | 0.87 |
| Sum over the period, log points | 114 | about 167 | |

- It contains all listed shares, not the 20 of the ATX, and it misses about a third of the total rise shown by the World Bank. Changes of the group (a firm leaves the exchange, moves its seat or is counted in another sector) enter as if they were prices: in 2008-Q2 the financial part falls by 39 % while the other part rises.
  It is good for the size and timing of the swings, and poor for the level.
- It has no dividends. The distributed income of all corporations (`D42`) is published but covers unlisted firms as well, so **an Austrian dividend yield cannot be computed from open data**.

## 4. Profits, yields, holdings, firms

| Source | Content | Terms | Use | Status |
|---|---|---|---|---|
| Eurostat `nasq_10_nf_tr` | gross profits, entrepreneurial income, distributed income by sector, Austria 1999 to 2026 | CC BY 4.0, read | ship | downloaded |
| Eurostat `irt_lt_mcby_m`, `irt_h_cgby_q` | yields of government bonds, Austria monthly from 1985 | CC BY 4.0, read | ship | downloaded |
| Eurostat `nasq_10_f_bs` | holders of listed shares: households 63 bn EUR in 2026-Q2 (Austrian and foreign shares); 44 % of the shares issued in Austria (221 bn EUR) are held abroad | CC BY 4.0, read | ship | downloaded |
| [OeNB, Household Finance and Consumption Survey 2021](https://www.oenb.at/dam/jcr:8713bfbf-6e4e-4d96-83d6-aad15e52fb7c/HFCS_2021_First-Results.pdf) | "only 6.1% hold stocks", 12.3 % mutual funds | no licence looked for | single figures cited | read |
| OeNB statistics (yields, share indices) | | addresses of the terms returned 404 | not settled | not downloaded |
| [Wikidata](https://www.wikidata.org/wiki/Wikidata:Licensing) | firms listed in Vienna with ISIN and LEI: 20 entries with an Austrian ISIN, one of them an index; 13 are named firms of the game. Members of the ATX over time: only 4 entries, one with a date | CC0, read (`economy-data.md`) | ship | downloaded |
| Annual reports (`economy-esef`, on disk) | profit in 522 and equity in 534 of 538 fact files of European firms since 2020; dividends are not among the facts kept | "no restrictions" on the data, rights in the reports open | offline | on disk |
| History of the members of the ATX | | exchange blocked, Wikidata nearly empty | gap | |

**Listed named firms of the game** (Wikidata): OMV, A1 Telekom Austria, Österreichische Post, Wienerberger, voestalpine, Vienna Insurance Group, Erste Group, Strabag, Rosenbauer, Verbund, Flughafen Wien, CPI Europe, Josef Manner. Listed but not in the table of firms: Andritz, Raiffeisen Bank International, Oberbank, BKS Bank, S IMMO, Kapsch.
The listing status comes from Wikidata as it stands and was not checked against the exchange.

## 5. What the owner can do

1. **Vienna Stock Exchange:** ask for a licence, or for written permission to ship yearly or quarterly values of the ATX and the names of its members since 1991. Without it the name "ATX" should not be used for the simulated index; the name is also a brand (see the questions in `market-model.md`).
2. **OECD:** open https://www.oecd.org/en/about/terms-conditions.html in a browser and read the part on data of third parties. If the Austrian share price series is free, the record of the game could start in 1957 instead of 1999.
3. **World Bank:** ask data@worldbankgroup.org whether the series "Stock Markets, LCU" (DSTKMKTXN) may be used commercially although it rests on Datastream.
4. **Stooq:** its download can be used by hand in a browser; read its terms first.

## 6. Proposed rows for CREDITS.md (not final)

| Source | Licence | Text |
|---|---|---|
| Eurostat `nasq_10_f_bs`, `nasq_10_f_tr`, `nasq_10_nf_tr`, `irt_lt_mcby_m` | CC BY 4.0 | "Source: Eurostat (nasq_10_f_bs, nasq_10_f_tr), CC BY 4.0; changed: price index of listed shares computed by the project from stocks and transactions; not an official index" |
| Wikidata | CC0 1.0 | as the rows of the named firms |

Flag 26 (real names with simulated futures) becomes more delicate with share prices: a simulated price or failure of a listed firm must never look like a quotation or a recommendation.

## 7. Known gaps

- National sources of Germany, Switzerland and France, the archives of the Bundesbank (its page of terms was opened, the part on time series was not found) and the statistics of the World Federation of Exchanges were not evaluated.
- Dividends of the listed firms need the annual reports, one by one.
