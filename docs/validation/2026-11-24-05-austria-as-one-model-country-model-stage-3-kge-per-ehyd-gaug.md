# 2026-11-24: Austria as one model (country model, stage 3), KGE per eHYD gauge

The country model of `docs/modules/country.md`: 909 units of 10 km on the 200 m country grid (96,184 km2: Austria and
12,190 km2 of foreign headwaters), forcing from the national SPARTACUS files and the ERA5-Land lattice (123 units
outside SPARTACUS on scaled reanalysis; check 1991-2020 of the scaled reanalysis against SPARTACUS over the
gridded units: precipitation bias +0.1 %, daily r 0.85, 30-day r 0.97, t_max bias -0.14 C), the four cut inflows
(Danube above the Inn 659 m3/s, Inn at Kajetansbruecke 59 m3/s, Alpenrhein at Bangs 161 m3/s, March at Hohenau
98 m3/s; the Danube and the March before 1977 are day-of-year means), glaciers of the 1969 inventory (542 km2) with
the Oetztal melt parameters, and no recalibration: every unit runs the parameter set of one of the four calibrated
catchments, chosen by attribute similarity (mean elevation, karst share, mean annual precipitation, aridity) with
a proximity term of 100 km. The Greimpersdorf set (flysch, molasse) takes 66 % of the area, the Oetztal set 17 %,
the Traun set 13 %, the Opponitz set 4 %. Gauges: every eHYD daily series of at least 100 km2 (372); 226 lie on a
unit outlet whose upstream area is within 20 % of the published one and on the gauge's own flow path; scores where
a period has at least 10 years. Run: `pipeline/build_country.py regions/austria/country.toml --steps validate`
(13 s for 1950-2023, 44 ms per season); table `data/processed/austria/validation/validation.csv`.

| Gauges | Period | n (10 years or more) | KGE median | quartiles | KGE > 0.5 | r median | alpha median | beta median |
|---|---|---|---|---|---|---|---|---|
| all | 1963-1992 | 167 | 0.25 | -0.23 / 0.54 | 28 % | 0.73 | 1.65 | 1.13 |
| all | 1993-2023 | 219 | 0.22 | -0.57 / 0.53 | 28 % | 0.71 | 1.60 | 1.11 |
| donor oetztaler-ache-tumpen | 1963-1992 | 33 | 0.36 | 0.20 / 0.63 | 39 % | 0.86 | 1.48 | 1.21 |
| donor oetztaler-ache-tumpen | 1993-2023 | 44 | 0.42 | -0.22 / 0.68 | 45 % | 0.83 | 1.44 | 1.20 |
| donor traun-steeg | 1963-1992 | 23 | 0.34 | -0.07 / 0.55 | 30 % | 0.77 | 1.63 | 1.12 |
| donor traun-steeg | 1993-2023 | 26 | 0.35 | -0.14 / 0.51 | 27 % | 0.76 | 1.58 | 1.13 |
| donor ybbs-greimpersdorf-below-opponitz | 1963-1992 | 102 | 0.09 | -0.38 / 0.42 | 21 % | 0.68 | 1.76 | 1.13 |
| donor ybbs-greimpersdorf-below-opponitz | 1993-2023 | 135 | 0.03 | -0.69 / 0.45 | 19 % | 0.66 | 1.75 | 1.09 |
| donor ybbs-opponitz | 1963-1992 | 9 | 0.64 | 0.48 / 0.74 | 67 % | 0.78 | 1.31 | 0.99 |
| donor ybbs-opponitz | 1993-2023 | 14 | 0.70 | 0.50 / 0.78 | 71 % | 0.77 | 1.12 | 1.00 |
| 1000 km2 and more | 1963-1992 | 44 | 0.31 | 0.06 / 0.65 | 34 % | 0.86 | 1.60 | 1.15 |
| 1000 km2 and more | 1993-2023 | 61 | 0.40 | -0.08 / 0.67 | 36 % | 0.82 | 1.50 | 1.12 |

The donor column is the donor of the gauge's own unit (larger catchments mix donors upstream). Variants on the same
inputs (1963-1992 / 1993-2023, median KGE over the same gauges): spatial proximity only (nearest donor catchment,
`--method proximity`) 0.11 / 0.06; similarity without glaciers 0.26 / 0.23.

Findings:

1. **Where a donor fits, the regionalised model is good.** The donor catchments themselves score as in their own
   models (Opponitz 0.86, Greimpersdorf 0.88, Tumpen 0.91, Steeg 0.65 in 1993-2023), the Tyrolean Inn with the Oetztal
   set 0.80 to 0.90 from Prutz to Jenbach, the units of the Opponitz set (limestone Pre-Alps) a median of 0.70. The
   Danube scores 0.69 to 0.72 in 1993-2023 (Achleiten to Hainburg), mostly the observed inflow at Passau, with a too variable
   Austrian contribution (alpha 1.25 to 1.29).
2. **Where no donor fits, it fails.** The Greimpersdorf set on the crystalline hills of the south and east (Mur,
   Lavant, Gurk, Raab, Lafnitz, Feistritz), the molasse of the Innviertel and the Waldviertel gives far too flashy
   flows (median alpha 1.75, peaks several times the observed) and too much water (beta 1.1 to 1.4): median KGE
   0.03 in 1993-2023, Mur at Graz -0.25. The four donors are all from wet limestone or high Alpine catchments; no
   donor represents the drier crystalline and lowland east. Attribute similarity is still much better than
   proximity alone (0.22 against 0.06).
3. **Regulated and losing rivers** cannot be matched by a natural model: the Zillertal (Zemmbach beta 8.9), the
   Malta (Koelnbrein diversion, beta 5.5), the Ill above the Illwerke (beta 4.4), the Schwarza (springs piped to
   Vienna, beta 4.8) and the Leitha (losing into the Steinfeld gravels, beta 6.1). The glaciers help the
   unregulated glacier rivers (Oetztaler Ache at Tumpen 0.77 without, 0.91 with; Ruetz 0.64 to 0.72) and make the
   regulated ones worse (Zemmbach, Malta, Moell), where the glacier water is diverted.
4. **Boundary inflows and missing areas:** the Thaya at Raabs scores beta 0.25 because the Czech part of the
   Moravian Thaya drains through the March cut and is not in the domain (accepted limit of the cut at the time; since the
   extension of 2026-11-24 the Thaya is in the model, see above).
   146 gauges were not placed: mostly smaller than a unit (100 to 200 km2 between unit outlets), and the March and
   Thaya gauges above the cut.

Next step (decision for the user, not done here): regional calibration of new parameter zones against the gauges
of the regions without a donor (multi-gauge DDS on the country model, split sample in time and a hold-out of
gauges), or new catchment calibrations (for example the Lafnitz, the Gurk, the Kamp) as donors. Done 2026-11-24 with
seven new donors and the layered soil: entry "layered soil and new donors" above (median KGE 0.25 / 0.22 -> 0.61 / 0.56).

Per gauge (1993-2023 r, alpha, beta; "-" where the period has less than 10 years):

| HZB | River | Gauge | km2 | unit km2 | donor | KGE 1963-1992 | KGE 1993-2023 | r | alpha | beta |
|---|---|---|---|---|---|---|---|---|---|---|
| 205369 | Ager | Raudaschlsäge | 463 | 429 | Traun | -0.22 | -0.23 | 0.47 | 2.11 | 1.06 |
| 205427 | Ager | Schalchham | 950 | 958 | Ybbs lower | -0.34 | -0.33 | 0.70 | 2.29 | 1.10 |
| 205450 | Ager | Fischerau | 1256 | 1270 | Ybbs lower | -0.34 | -0.28 | 0.74 | 2.25 | 1.08 |
| 205500 | Alm | Friedlmühle | 326 | 347 | Ybbs lower | 0.43 | 0.19 | 0.80 | 1.73 | 1.30 |
| 204750 | Antiesen | Haging | 165 | 164 | Ybbs lower | 0.31 | 0.51 | 0.74 | 1.42 | 0.95 |
| 201822 | Brandenberger Ache | Mariathal | 273 | 247 | Traun | 0.45 | 0.63 | 0.77 | 1.26 | 1.12 |
| 200253 | Bregenzerach | Au | 147 | 147 | Traun | 0.50 | 0.47 | 0.85 | 1.46 | 1.22 |
| 200329 | Bregenzerach | Kennelbach | 824 | 825 | Oetztal | 0.75 | 0.75 | 0.83 | 0.87 | 1.11 |
| 201863 | Brixentaler Ache | Bruckhäusl | 322 | 325 | Ybbs lower | 0.27 | 0.46 | 0.71 | 1.44 | 1.14 |
| 208611 | Deutsche Thaya | Schwarzenau (Süd) | 176 | 150 | Ybbs lower | 0.27 | 0.35 | 0.59 | 0.93 | 0.50 |
| 214460 | Deutsche Thaya | Dobersberg (B30) | 598 | 672 | Ybbs lower | - | - | - | - | - |
| 207019 | Donau | Achleiten | 76653 | 70963 | Ybbs lower | - | 0.69 | 0.94 | 1.29 | 1.08 |
| 207035 | Donau | Wehrstelle KW Aschach | 78190 | 72242 | Ybbs lower | 0.64 | 0.70 | 0.94 | 1.28 | 1.09 |
| 207134 | Donau | Melk (Strom-km 2035 98) | 94813 | 89741 | Ybbs lower | 0.65 | 0.70 | 0.92 | 1.28 | 1.08 |
| 207357 | Donau | Kienstock | 95970 | 89963 | Ybbs lower | 0.68 | 0.71 | 0.92 | 1.27 | 1.07 |
| 207241 | Donau | Korneuburg | 101537 | 95742 | Ybbs lower | - | 0.73 | 0.89 | 1.24 | 1.06 |
| 207373 | Donau | Wildungsmauer | 103993 | 99644 | Ybbs lower | - | 0.71 | 0.89 | 1.25 | 1.08 |
| 207274 | Donau | Hainburg an der Donau | 104727 | 99644 | Ybbs lower | 0.70 | 0.72 | 0.90 | 1.25 | 1.07 |
| 200212 | Dornbirnerach | Hoher Steg | 114 | 98 | Oetztal | 0.51 | 0.58 | 0.73 | 0.73 | 1.19 |
| 202523 | Drau | Arnbach | 162 | 186 | Oetztal | - | -0.97 | 0.73 | 2.82 | 1.72 |
| 231092 | Drau | Lienz-Falkensteinsteg | 668 | 614 | Oetztal | - | -0.17 | 0.85 | 2.08 | 1.44 |
| 212316 | Drau | Lienz-Peggetz | 1876 | 1900 | Oetztal | 0.31 | 0.41 | 0.87 | 1.49 | 1.30 |
| 212324 | Drau | Oberdrauburg Ort | 2108 | 2083 | Oetztal | 0.39 | 0.40 | 0.87 | 1.50 | 1.30 |
| 213660 | Drau | Dellach | 2195 | 2193 | Traun | - | 0.24 | 0.86 | 1.66 | 1.34 |
| 212357 | Drau | Sachsenburg Süd | 2558 | 2564 | Ybbs lower | 0.32 | 0.22 | 0.85 | 1.66 | 1.38 |
| 213215 | Drau | Amlach | 4785 | 4813 | Ybbs lower | 0.21 | 0.15 | 0.85 | 1.78 | 1.30 |
| 213173 | Drau | Lavamünd Ort | 11043 | 11023 | Ybbs lower | - | -0.38 | 0.83 | 2.33 | 1.34 |
| 203711 | Enns | Altenmarkt im Pongau | 134 | 116 | Ybbs lower | 0.50 | 0.45 | 0.68 | 1.44 | 0.99 |
| 210641 | Enns | Schladming | 649 | 730 | Ybbs lower | -0.10 | -0.05 | 0.63 | 1.98 | 1.11 |
| 210740 | Enns | Trautenfels | 1517 | 1402 | Ybbs lower | - | 0.32 | 0.62 | 1.55 | 0.88 |
| 210799 | Enns | Liezen (Röthelbrücke) | 2132 | 2317 | Ybbs lower | 0.21 | 0.04 | 0.61 | 1.87 | 1.07 |
| 210823 | Enns | Admont (Enns) | 2651 | 2563 | Ybbs lower | - | 0.15 | 0.59 | 1.74 | 0.98 |
| 205757 | Enns | Jägerberg | 4998 | 4738 | Ybbs lower | 0.63 | 0.57 | 0.80 | 1.38 | 0.97 |
| 205922 | Enns | Steyr (Ortskai) | 5919 | 5862 | Ybbs lower | 0.70 | 0.56 | 0.81 | 1.40 | 0.99 |
| 210856 | Erzbach | Hieflau | 245 | 243 | Traun | 0.14 | 0.13 | 0.55 | 1.74 | 1.08 |
| 211029 | Feistritz | Anger | 408 | 408 | Ybbs lower | -0.52 | -1.84 | 0.54 | 3.77 | 1.37 |
| 214353 | Feistritz mit Kraftwerksdurchfluss | Feistritz am Wechsel (Summenpegel) | 114 | 108 | Ybbs lower | -1.35 | -0.43 | 0.06 | 0.13 | 0.35 |
| 212670 | Gail | Rattendorf | 595 | 571 | Traun | -0.61 | -0.56 | 0.74 | 2.42 | 1.59 |
| 212753 | Gail | Nötsch | 908 | 924 | Traun | -0.47 | -0.60 | 0.74 | 2.48 | 1.54 |
| 212787 | Gail | Federaun | 1305 | 1251 | Ybbs lower | -0.14 | -0.08 | 0.78 | 2.01 | 1.32 |
| 212761 | Gailitz | Thörl | 188 | 220 | Traun | 0.07 | 0.24 | 0.67 | 1.68 | 1.10 |
| 203208 | Gasteiner Ache | Bad Hofgastein | 221 | 257 | Oetztal | 0.72 | 0.71 | 0.71 | 1.00 | 1.00 |
| 201772 | Gerlosbach | Rohr | 197 | 184 | Oetztal | -0.02 | 0.05 | 0.56 | 1.84 | 1.00 |
| 211730 | Granitzenbach | Eppenstein | 153 | 155 | Ybbs lower | - | -1.83 | 0.48 | 3.78 | 1.18 |
| 205294 | Griesler Ache | St. Lorenz | 109 | 100 | Ybbs lower | 0.40 | 0.31 | 0.73 | 1.63 | 1.09 |
| 202382 | Großache | Kössen-Hütte | 701 | 675 | Traun | - | 0.33 | 0.76 | 1.61 | 1.17 |
| 207738 | Große Erlauf | Kienberg (Neuhaus) | 203 | 192 | Ybbs upper | 0.74 | 0.79 | 0.82 | 1.06 | 0.91 |
| 209882 | Große Erlauf | Scheibbs (Kardinal König Brücke) | 330 | 314 | Ybbs upper | - | 0.80 | 0.83 | 1.09 | 0.96 |
| 204891 | Große Mühl | Vorderanger | 125 | 144 | Ybbs lower | 0.20 | 0.18 | 0.74 | 1.78 | 1.02 |
| 204917 | Große Mühl | Furtmühle | 256 | 256 | Ybbs lower | 0.09 | 0.08 | 0.71 | 1.87 | 0.94 |
| 204933 | Große Mühl | Teufelmühle | 453 | 486 | Ybbs lower | 0.19 | -0.20 | 0.71 | 2.16 | 1.01 |
| 208017 | Große Tulln | Siegersdorf | 202 | 199 | Ybbs lower | 0.60 | 0.57 | 0.66 | 0.94 | 0.74 |
| 210526 | Grundlseer-Traun | Archkogl | 114 | 107 | Traun | 0.60 | 0.53 | 0.77 | 1.39 | 1.13 |
| 210773 | Gulling | Aigen im Ennstal-Ketten | 156 | 133 | Ybbs lower | 0.02 | -0.58 | 0.41 | 2.46 | 0.91 |
| 212860 | Gurk | Maitratten-Gnesau | 201 | 224 | Ybbs lower | -0.66 | -1.14 | 0.45 | 3.04 | 1.36 |
| 212878 | Gurk | Urschwirtbrücke | 230 | 224 | Ybbs lower | -0.38 | -0.75 | 0.46 | 2.65 | 1.24 |
| 213397 | Gurk | Mölbling | 1061 | 969 | Ybbs lower | - | -1.01 | 0.51 | 2.95 | 1.05 |
| 208058 | Göllersbach | Obermallebarn | 380 | 389 | Ybbs lower | -0.69 | -0.63 | 0.17 | 0.01 | 0.00 |
| 212936 | Görtschitz | Brückl | 316 | 293 | Ybbs lower | -2.07 | -2.45 | 0.44 | 4.40 | 1.15 |
| 210310 | Güns | Rattersdorf | 265 | 258 | Ybbs lower | -0.75 | -0.56 | 0.59 | 2.49 | 1.21 |
| 231662 | Ill | Lorüns-Äule | 535 | 546 | Oetztal | - | -3.01 | 0.53 | 3.00 | 4.44 |
| 231688 | Ill | Beschling | 1136 | 1144 | Oetztal | - | -0.61 | 0.84 | 2.20 | 2.05 |
| 200147 | Ill | Gisingen | 1278 | 1272 | Oetztal | 0.68 | 0.67 | 0.80 | 1.24 | 0.91 |
| 211920 | Ingeringbach | Hammerjäger | 198 | 207 | Ybbs lower | - | -1.05 | 0.37 | 2.93 | 1.24 |
| 201194 | Inn | Prutz | 2462 | 2439 | Oetztal | 0.88 | 0.80 | 0.95 | 0.88 | 0.85 |
| 201319 | Inn | Imst (Bahnhof) | 3842 | 3640 | Oetztal | - | 0.88 | 0.93 | 1.01 | 0.90 |
| 201459 | Inn | Magerbach | 5119 | 5094 | Oetztal | 0.79 | 0.89 | 0.93 | 1.08 | 1.00 |
| 230078 | Inn | Telfs (Fußgängersteg) | 5290 | 5344 | Oetztal | - | 0.90 | 0.91 | 1.05 | 0.98 |
| 201525 | Inn | Innsbruck (oberh. Sill) | 5772 | 5788 | Oetztal | 0.82 | 0.88 | 0.90 | 1.07 | 1.00 |
| 201681 | Inn | Jenbach-Rotholz | 7231 | 7228 | Traun | 0.78 | 0.88 | 0.90 | 1.07 | 1.01 |
| 201806 | Inn | Brixlegg | 8504 | 8379 | Oetztal | - | - | - | - | - |
| 201889 | Inn | Kirchbichl-Bichlwang | 9310 | 9490 | Ybbs lower | 0.72 | 0.79 | 0.88 | 1.16 | 1.07 |
| 206201 | Inn | Schärding (Schreibpegel) | 25520 | 25127 | Ybbs lower | 0.39 | 0.53 | 0.86 | 1.42 | 1.14 |
| 201095 | Isar | Scharnitz (Weidach) | 204 | 201 | Traun | -1.57 | -1.07 | 0.75 | 2.99 | 1.53 |
| 205187 | Ischl | Bad Ischl (Giselabrücke) | 252 | 212 | Traun | 0.70 | 0.63 | 0.79 | 1.31 | 1.05 |
| 212092 | Isel | Brühl | 518 | 538 | Oetztal | 0.46 | 0.54 | 0.89 | 1.37 | 1.25 |
| 212167 | Isel | Lienz | 1199 | 1147 | Oetztal | 0.49 | 0.58 | 0.89 | 1.36 | 1.19 |
| 211334 | Kainach | Voitsberg | 210 | 231 | Ybbs lower | -0.38 | -0.66 | 0.55 | 2.52 | 1.48 |
| 211342 | Kainach | Lieboch | 767 | 849 | Ybbs lower | -0.18 | -0.36 | 0.69 | 2.27 | 1.39 |
| 207944 | Kamp | Zwettl (Bahnbrücke) | 622 | 657 | Ybbs lower | -0.05 | 0.19 | 0.71 | 1.75 | 0.97 |
| 207985 | Kamp | Rosenburg (EVN) | 1150 | 1151 | Ybbs lower | 0.06 | 0.23 | 0.71 | 1.70 | 0.87 |
| 207993 | Kamp | Stiefern | 1493 | 1491 | Ybbs lower | 0.52 | 0.43 | 0.73 | 1.46 | 0.78 |
| 201848 | Kelchsauer Ache | Hörbrunn | 134 | 114 | Oetztal | 0.34 | 0.53 | 0.62 | 1.28 | 1.04 |
| 201913 | Kitzbüheler Ache | Kitzbühel (Bahnhofsbrücke) | 153 | 169 | Ybbs lower | 0.23 | 0.44 | 0.69 | 1.42 | 1.21 |
| 210591 | Koppentraun | Bad Aussee (Hadeksteg) | 306 | 286 | Traun | - | - | - | - | - |
| 205641 | Krems | Kremsmünster (Ort) | 147 | 154 | Ybbs lower | 0.48 | 0.26 | 0.76 | 1.68 | 1.17 |
| 207878 | Krems | Imbach | 306 | 285 | Ybbs lower | 0.40 | 0.40 | 0.65 | 1.06 | 0.52 |
| 205658 | Krems | Kremsdorf | 365 | 329 | Ybbs lower | 0.56 | 0.49 | 0.76 | 1.45 | 0.97 |
| 210997 | Lafnitz | Rohrbach an der Lafnitz | 268 | 283 | Ybbs lower | -1.16 | -1.94 | 0.58 | 3.87 | 1.51 |
| 211680 | Lafnitz | Hammerkastell | 286 | 283 | Ybbs lower | -0.94 | -1.87 | 0.58 | 3.80 | 1.48 |
| 211003 | Lafnitz | Wörth an der Lafnitz | 439 | 477 | Ybbs lower | -0.25 | -0.70 | 0.62 | 2.62 | 1.34 |
| 210211 | Lafnitz | Dobersdorf | 925 | 904 | Ybbs lower | -0.33 | 0.10 | 0.62 | 1.80 | 1.11 |
| 210401 | Lafnitz | Eltendorf (Hackenwiesen) | 1956 | 1983 | Ybbs lower | -0.04 | 0.18 | 0.70 | 1.75 | 1.14 |
| 208462 | Lainsitz | Ehrendorf | 268 | 270 | Ybbs lower | 0.10 | -0.08 | 0.61 | 2.00 | 1.07 |
| 203307 | Lammer | Obergäu | 394 | 338 | Traun | 0.69 | 0.73 | 0.75 | 1.07 | 0.93 |
| 213363 | Lavant | Bad St. Leonhard | 201 | 201 | Ybbs lower | - | -2.49 | 0.49 | 4.44 | 1.35 |
| 213371 | Lavant | Fischering | 716 | 666 | Ybbs lower | - | -1.68 | 0.58 | 3.63 | 1.27 |
| 213090 | Lavant | Krottendorf | 954 | 931 | Ybbs lower | -1.83 | -1.48 | 0.61 | 3.44 | 1.22 |
| 211797 | Laßnitz | Wettmannstätten | 216 | 188 | Ybbs lower | - | -0.25 | 0.71 | 2.20 | 1.19 |
| 201012 | Lech | Steeg | 248 | 249 | Traun | 0.22 | 0.44 | 0.84 | 1.54 | 1.08 |
| 201087 | Lech | Lechaschau | 1012 | 1016 | Traun | 0.26 | 0.33 | 0.88 | 1.64 | 1.16 |
| 200352 | Leiblach | Unterhochsteg | 102 | 109 | Oetztal | - | - | - | - | - |
| 200394 | Leiblach mit Werkskanal | Unterhochsteg (Summenpegel) | 102 | 109 | Oetztal | - | - | - | - | - |
| 209288 | Leitha | Zillingdorf | 1242 | 1056 | Ybbs lower | -3.72 | -4.44 | 0.73 | 2.82 | 6.12 |
| 215517 | Leitha | Götzendorf | 1710 | 1960 | Ybbs lower | - | - | - | - | - |
| 203489 | Leoganger Ache | Uttenhofen | 112 | 110 | Traun | -0.69 | -0.99 | 0.63 | 2.79 | 1.79 |
| 212431 | Lieser | Gmünd-Ort | 359 | 347 | Oetztal | 0.20 | 0.36 | 0.69 | 1.45 | 1.34 |
| 211169 | Liesing | Kammern im Liesingtal | 266 | 236 | Ybbs lower | -0.82 | -1.23 | 0.41 | 3.15 | 1.07 |
| 212472 | Malta | Pflüglhof | 130 | 119 | Oetztal | 0.21 | -5.21 | 0.54 | 5.25 | 5.51 |
| 212498 | Malta | Sandriesen | 267 | 234 | Oetztal | 0.22 | -2.01 | 0.76 | 3.30 | 2.93 |
| 204677 | Mattig | Jahrsdorf | 447 | 409 | Ybbs lower | -5.05 | -4.16 | 0.55 | 6.03 | 2.05 |
| 202846 | Melach | In der Au (Summenpegel) | 205 | 216 | Oetztal | - | -1.29 | 0.77 | 3.11 | 1.84 |
| 207837 | Melk | Matzleinsdorf | 285 | 281 | Ybbs lower | 0.56 | 0.37 | 0.59 | 0.66 | 0.67 |
| 213306 | Metnitz | Grades-Zwatshof | 145 | 154 | Ybbs lower | -2.18 | -2.14 | 0.41 | 4.07 | 1.35 |
| 212894 | Metnitz | Hirt | 469 | 410 | Ybbs lower | -1.30 | -1.67 | 0.49 | 3.62 | 1.16 |
| 203752 | Mur | St. Michael i. Lg. (Mur) | 289 | 293 | Oetztal | 0.36 | 0.42 | 0.63 | 1.44 | 1.08 |
| 203794 | Mur | Mörtelsdorf | 367 | 338 | Ybbs lower | 0.58 | 0.48 | 0.67 | 1.40 | 1.00 |
| 203976 | Mur | Kendlbruck | 955 | 1002 | Ybbs lower | - | 0.31 | 0.59 | 1.56 | 0.97 |
| 211086 | Mur | Gestüthof | 1700 | 1764 | Ybbs lower | 0.26 | 0.09 | 0.61 | 1.81 | 1.07 |
| 211102 | Mur | St. Georgen ob Judenburg | 2368 | 2379 | Ybbs lower | 0.15 | 0.12 | 0.61 | 1.79 | 1.05 |
| 211136 | Mur | Zeltweg | 2958 | 3348 | Ybbs lower | 0.00 | -0.26 | 0.55 | 2.17 | 1.14 |
| 211292 | Mur | Bruck an der Mur unter Mürz | 6214 | 6261 | Ybbs lower | 0.06 | -0.31 | 0.62 | 2.25 | 1.17 |
| 211763 | Mur | Friesach | 6792 | 6927 | Ybbs lower | - | -0.25 | 0.67 | 2.20 | 1.18 |
| 211326 | Mur | Graz | 6993 | 6927 | Ybbs lower | 0.03 | -0.25 | 0.66 | 2.18 | 1.27 |
| 211466 | Mur | Spielfeld | 9480 | 9477 | Ybbs lower | -0.05 | -0.21 | 0.74 | 2.17 | 1.17 |
| 211490 | Mur | Mureck (Schreibpegel) | 9770 | 9600 | Ybbs lower | -0.04 | -0.17 | 0.75 | 2.13 | 1.17 |
| 211516 | Mur mit Ausleitung | Mureck mit Ausleitung (Summenpegel) | 9770 | 9600 | Ybbs lower | - | -0.10 | 0.75 | 2.06 | 1.14 |
| 211573 | Mur mit Mühlkanal | Graz mit MK (Summenpegel) | 6993 | 6927 | Ybbs lower | 0.06 | -0.23 | 0.66 | 2.18 | 1.16 |
| 211870 | Mur mit Mühlkanal | Mellach mit MK (Summenpegel) | 7296 | 7233 | Ybbs lower | - | -0.23 | 0.69 | 2.18 | 1.16 |
| 213926 | Möll | Heiligenblut-Winkl | 142 | 138 | Oetztal | - | -2.20 | 0.82 | 3.64 | 2.80 |
| 212373 | Möll | Winklern | 413 | 476 | Oetztal | -0.95 | -1.41 | 0.90 | 2.90 | 2.48 |
| 213124 | Möll | Flattach | 706 | 609 | Oetztal | -0.16 | 0.03 | 0.85 | 1.90 | 1.33 |
| 212399 | Möll | Kolbnitz-Verbund | 1047 | 1088 | Oetztal | -0.46 | -0.37 | 0.79 | 2.20 | 1.62 |
| 214536 | Mürz | Totes Weib | 104 | 101 | Ybbs upper | - | 0.76 | 0.78 | 1.06 | 0.93 |
| 211227 | Mürz | Neuberg an der Mürz | 232 | 200 | Ybbs upper | 0.74 | 0.67 | 0.75 | 1.16 | 0.86 |
| 213405 | Olsa | Guldendorf | 162 | 154 | Ybbs lower | - | -2.76 | 0.49 | 4.71 | 1.30 |
| 208009 | Perschling | Atzenbrugg (Bundesstraßenbrücke) | 268 | 255 | Ybbs lower | 0.56 | 0.54 | 0.63 | 1.07 | 0.74 |
| 214312 | Pielach | Loich | 144 | 144 | Ybbs upper | - | 0.72 | 0.75 | 0.88 | 1.01 |
| 207852 | Pielach | Hofstetten (Bad) | 290 | 332 | Ybbs lower | 0.70 | 0.77 | 0.80 | 1.06 | 1.09 |
| 208140 | Piesting | Oed (Brücke) | 226 | 265 | Ybbs lower | - | -1.89 | 0.66 | 3.20 | 2.84 |
| 208280 | Piesting | Wöllersdorf (Hydro) | 284 | 293 | Ybbs lower | -0.29 | -0.49 | 0.75 | 2.42 | 1.35 |
| 208306 | Piesting | Tattendorf | 315 | 293 | Ybbs lower | -0.81 | -0.96 | 0.74 | 2.87 | 1.54 |
| 210419 | Pinka | Pinkafeld | 134 | 145 | Ybbs lower | - | -2.37 | 0.57 | 4.29 | 1.61 |
| 210229 | Pinka | Oberwart (Landeshauptstraße L382) | 172 | 188 | Ybbs lower | -0.60 | -1.01 | 0.60 | 2.94 | 1.32 |
| 210260 | Pinka | Burg | 664 | 663 | Ybbs lower | - | 0.29 | 0.63 | 1.61 | 0.96 |
| 215038 | Pinka | Moschendorf | 791 | 807 | Ybbs lower | - | 0.46 | 0.57 | 1.32 | 0.92 |
| 214395 | Pitten | Petersbaumgarten | 271 | 251 | Ybbs lower | - | -1.28 | 0.53 | 3.22 | 1.21 |
| 208843 | Pitten | Bad Erlach | 413 | 386 | Ybbs lower | -1.12 | -1.31 | 0.64 | 3.25 | 1.37 |
| 204867 | Pram | Pramerdorf | 341 | 349 | Ybbs lower | 0.57 | 0.66 | 0.72 | 1.18 | 0.92 |
| 209155 | Pulkau | Haugsdorf | 277 | 275 | Ybbs lower | - | -0.64 | 0.17 | 0.00 | 0.00 |
| 211128 | Pölsfluß | Pöls | 422 | 397 | Ybbs lower | -0.00 | -0.69 | 0.36 | 2.56 | 1.04 |
| 211599 | Raab | Mitterdorf an der Raab | 184 | 191 | Ybbs lower | -0.60 | -0.92 | 0.72 | 2.82 | 1.54 |
| 210971 | Raab | Takern II | 499 | 489 | Ybbs lower | -0.11 | -0.11 | 0.70 | 2.06 | 1.16 |
| 210989 | Raab | Feldbach | 689 | 657 | Ybbs lower | 0.22 | 0.18 | 0.72 | 1.76 | 1.11 |
| 210468 | Raab | Neumarkt | 986 | 920 | Ybbs lower | - | 0.50 | 0.72 | 1.41 | 1.00 |
| 210500 | Rabnitz | Lutzmannsburg (Weingartenbrücke) | 555 | 566 | Ybbs lower | - | 0.52 | 0.58 | 0.97 | 0.76 |
| 204875 | Ranna | Oberkappel | 132 | 149 | Ybbs lower | 0.09 | 0.23 | 0.72 | 1.71 | 0.86 |
| 205740 | Reichramingbach | Reichraming | 169 | 161 | Ybbs upper | 0.77 | 0.76 | 0.79 | 0.89 | 1.03 |
| 200014 | Rhein | Bangs | 4654 | 4867 | Oetztal | - | 0.42 | 0.95 | 1.36 | 1.45 |
| 200196 | Rhein | Lustenau (Höchster Brücke) | 6301 | 6088 | Oetztal | 0.57 | 0.66 | 0.89 | 1.19 | 1.26 |
| 202283 | Ruetz | Krössbach | 128 | 109 | Oetztal | - | 0.72 | 0.83 | 1.22 | 0.96 |
| 208769 | Rußbach | Wolkersdorf (Rückhaltebecken) | 137 | 127 | Ybbs lower | - | -0.70 | 0.06 | 0.00 | 0.00 |
| 203463 | Saalach | Viehhofen | 151 | 148 | Oetztal | 0.50 | 0.52 | 0.69 | 1.33 | 1.18 |
| 211011 | Safen | Waltersdorf in Oststeiermark | 343 | 351 | Ybbs lower | -0.27 | 0.30 | 0.58 | 1.55 | 1.07 |
| 210864 | Salza | Gußwerk | 280 | 288 | Ybbs upper | 0.48 | 0.38 | 0.77 | 1.56 | 1.13 |
| 210898 | Salza | Wildalpen | 592 | 609 | Ybbs upper | 0.58 | 0.53 | 0.77 | 1.41 | 0.98 |
| 203075 | Salzach | Mittersill | 583 | 588 | Oetztal | 0.63 | 0.65 | 0.80 | 1.07 | 1.27 |
| 204388 | Salzach | Bruck-Neuwiesen | 1101 | 974 | Oetztal | - | - | - | - | - |
| 204032 | Salzach | Werfen | 2953 | 3093 | Ybbs lower | - | 0.48 | 0.78 | 1.44 | 1.15 |
| 203323 | Salzach | Golling | 3556 | 3781 | Traun | 0.29 | 0.42 | 0.80 | 1.52 | 1.17 |
| 203539 | Salzach | Oberndorf | 6120 | 6076 | Ybbs lower | 0.42 | 0.55 | 0.84 | 1.41 | 1.12 |
| 203968 | Salzach m. KW-Schwarzach | Wallnerau (Summenpegel) | 2143 | 2319 | Ybbs lower | - | 0.44 | 0.77 | 1.47 | 1.19 |
| 204297 | Salzach mit Almkanal | Salzburg (Summenpegel) | 4426 | 4680 | Ybbs lower | 0.29 | 0.45 | 0.84 | 1.49 | 1.19 |
| 208686 | Schwarza | Schwarzau im Gebirge (Bundesstraße) | 128 | 121 | Ybbs upper | 0.46 | 0.22 | 0.74 | 1.65 | 1.35 |
| 208710 | Schwarza | Gloggnitz (Adlerbrücke) | 472 | 470 | Ybbs lower | 0.26 | -0.31 | 0.73 | 2.22 | 1.41 |
| 208785 | Schwarza | Loipersbach | 717 | 741 | Ybbs lower | -3.04 | -3.17 | 0.76 | 2.79 | 4.76 |
| 212100 | Schwarzach | Hopfgarten im Def. Zwenewald | 269 | 232 | Oetztal | 0.36 | 0.40 | 0.88 | 1.57 | 1.15 |
| 208090 | Schwechat | Cholerakapelle | 181 | 201 | Ybbs lower | 0.66 | 0.65 | 0.66 | 1.04 | 0.94 |
| 206839 | Schwemmbach | Kolming | 152 | 175 | Ybbs lower | - | -6.15 | 0.58 | 7.75 | 3.32 |
| 206078 | Schwemmbach | Furth (Bundesstraße) | 185 | 175 | Ybbs lower | -10.50 | -8.43 | 0.54 | 9.97 | 3.89 |
| 206185 | Seeache | See am Mondsee (Au) | 247 | 255 | Ybbs lower | -0.40 | -0.37 | 0.49 | 2.27 | 1.09 |
| 209759 | Seebsbach | Aigen | 114 | 114 | Ybbs lower | - | 0.21 | 0.55 | 0.83 | 0.37 |
| 201624 | Sill | Innsbruck-Reichenau | 854 | 841 | Oetztal | 0.60 | 0.63 | 0.83 | 1.30 | 1.14 |
| 205864 | Steyr | Klaus an der Pyhrnbahn | 546 | 626 | Ybbs upper | 0.64 | 0.55 | 0.80 | 1.40 | 1.06 |
| 210062 | Stoober Bach | Oberpullendorf  (Fußgeherbrücke) | 149 | 128 | Ybbs lower | 0.23 | 0.38 | 0.49 | 1.32 | 0.86 |
| 210286 | Strem | Güssing (Kulturzentrum) | 316 | 316 | Ybbs lower | 0.37 | 0.05 | 0.32 | 0.60 | 0.47 |
| 210294 | Strem | Heiligenbrunn | 400 | 425 | Ybbs lower | 0.41 | 0.08 | 0.34 | 0.62 | 0.48 |
| 208520 | Taffa | Rosenburg | 222 | 230 | Ybbs lower | - | -0.48 | 0.21 | 0.16 | 0.08 |
| 203786 | Taurach | Tamsweg (Taurach) | 378 | 338 | Ybbs lower | 0.74 | 0.58 | 0.62 | 0.94 | 0.84 |
| 205831 | Teichl | St. Pankraz | 231 | 247 | Traun | 0.38 | 0.19 | 0.72 | 1.75 | 1.13 |
| 208629 | Thaya | Raabs an der Thaya | 1406 | 1535 | Ybbs lower | 0.03 | 0.03 | 0.62 | 0.52 | 0.25 |
| 211250 | Thörlbach | Hansenhütte | 324 | 324 | Ybbs lower | -1.75 | -2.34 | 0.55 | 4.21 | 1.82 |
| 207894 | Traisen | Lilienfeld-Marktl | 345 | 329 | Ybbs upper | 0.11 | 0.49 | 0.77 | 1.45 | 0.97 |
| 207910 | Traisen | Windpassing | 733 | 758 | Ybbs lower | 0.46 | 0.50 | 0.80 | 1.45 | 1.08 |
| 208777 | Traisen | Herzogenburg (Straßenbrücke) | 824 | 824 | Ybbs lower | - | -2.01 | 0.79 | 1.60 | 3.94 |
| 205021 | Trattnach | Bad Schallerbach | 184 | 163 | Ybbs lower | 0.15 | 0.51 | 0.67 | 1.33 | 0.85 |
| 205104 | Traun | Obertraun | 317 | 286 | Traun | 0.60 | 0.52 | 0.71 | 0.87 | 0.64 |
| 205146 | Traun | Steeg (Seeausfluss) | 615 | 611 | Traun | 0.73 | 0.65 | 0.76 | 1.24 | 0.92 |
| 205153 | Traun | Bad Ischl (Maxquelle) | 720 | 836 | Traun | 0.34 | 0.38 | 0.77 | 1.56 | 1.12 |
| 205203 | Traun | Ebensee | 1223 | 1300 | Traun | 0.48 | 0.47 | 0.82 | 1.49 | 1.11 |
| 206409 | Traun mit Welser Mühlbach | Wels-Lichtenegg (Summenpegel) | 3387 | 3603 | Ybbs lower | 0.25 | 0.23 | 0.82 | 1.74 | 1.13 |
| 208116 | Triesting | Fahrafeld | 186 | 187 | Ybbs lower | 0.60 | 0.64 | 0.68 | 1.15 | 0.94 |
| 208124 | Triesting | Hirtenberg | 287 | 312 | Ybbs lower | 0.60 | 0.64 | 0.68 | 1.01 | 0.84 |
| 201236 | Trisanna | See | 385 | 387 | Oetztal | -0.12 | 0.26 | 0.83 | 1.70 | 1.20 |
| 201723 | Tuxbach | Persal | 129 | 122 | Oetztal | -0.24 | -0.45 | 0.75 | 2.32 | 1.53 |
| 208868 | Unrechttraisen | Hohenberg (Süd) | 104 | 112 | Ybbs upper | - | -2.03 | 0.53 | 3.99 | 1.11 |
| 203471 | Urslau | Saalfelden | 120 | 110 | Traun | 0.34 | 0.43 | 0.66 | 1.45 | 1.06 |
| 212852 | Vellach | Miklauzhof | 194 | 174 | Traun | -0.47 | -0.58 | 0.67 | 2.42 | 1.61 |
| 211193 | Vordernberger Bach | St. Peter-Freienstein | 167 | 161 | Ybbs lower | -1.42 | -1.37 | 0.31 | 3.25 | 1.33 |
| 206680 | Wald-(Schwarze) Aist | Weitersfelden | 104 | 94 | Ybbs lower | - | 0.03 | 0.57 | 1.87 | 1.01 |
| 213454 | Weißenbach | Gassen | 153 | 163 | Traun | - | -1.85 | 0.68 | 3.67 | 1.93 |
| 208082 | Wien | Kennedybrücke | 199 | 176 | Ybbs lower | 0.42 | 0.47 | 0.66 | 1.34 | 0.77 |
| 210096 | Wulka | Schützen am Gebirge | 384 | 377 | Ybbs lower | -0.01 | -0.16 | 0.36 | 0.49 | 0.18 |
| 214254 | Ybbs | Göstling (Weidenauer Brücke) | 315 | 336 | Ybbs upper | - | 0.80 | 0.86 | 0.91 | 1.09 |
| 207654 | Ybbs | Opponitz (Mirenau) | 507 | 471 | Ybbs upper | 0.80 | 0.86 | 0.86 | 1.00 | 1.00 |
| 207688 | Ybbs | Greimpersdorf | 1117 | 1104 | Ybbs lower | 0.83 | 0.88 | 0.88 | 1.00 | 1.01 |
| 209189 | Zaya | Niederabsdorf | 516 | 534 | Ybbs lower | -0.65 | -0.63 | 0.18 | 0.01 | 0.00 |
| 201715 | Zemmbach | Sausteinaste | 225 | 230 | Oetztal | -1.78 | -9.45 | 0.52 | 7.89 | 8.85 |
| 201749 | Ziller | Mayrhofen | 611 | 690 | Oetztal | 0.10 | 0.16 | 0.58 | 1.68 | 1.28 |
| 201756 | Ziller | Zell am Ziller-Zellbergeben | 696 | 690 | Oetztal | 0.27 | 0.29 | 0.62 | 1.57 | 1.17 |
| 201780 | Ziller | Hart im Zillertal | 1095 | 1003 | Oetztal | 0.36 | 0.35 | 0.72 | 1.58 | 1.09 |
| 207936 | Zwettl | Zwettl (Sportplatz) | 269 | 226 | Ybbs lower | 0.49 | 0.46 | 0.69 | 1.41 | 0.83 |
| 210302 | Zöbernbach | Kirchschlag in der Buckl.Welt | 114 | 120 | Ybbs lower | -1.13 | -1.00 | 0.54 | 2.90 | 1.46 |
| 201392 | Ötztaler Ache | Huben | 517 | 538 | Oetztal | 0.86 | 0.89 | 0.92 | 1.05 | 0.95 |
| 201434 | Ötztaler Ache | Tumpen | 786 | 777 | Oetztal | 0.88 | 0.91 | 0.91 | 1.03 | 0.98 |
| 230342 | Ötztaler Ache | Brunau | 890 | 882 | Oetztal | - | 0.89 | 0.91 | 0.96 | 0.95 |
