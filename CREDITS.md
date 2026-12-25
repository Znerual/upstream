# Credits and attributions

What the game ships, who made it and under which terms: software, fonts, pictures, music, sounds and data. This file goes into
every release archive (`scripts/release.sh`), together with the licence texts in `licenses/`.

**No licence has been chosen for the game.** The code, the region tables, the two generated sounds and the packages built by the
project carry no licence yet (`Cargo.toml`: `UNLICENSED`). That is a decision of the owner and this file does not make it. What
this file does is collect the attributions that third-party material requires and flag what would forbid or restrict a public
release.

**A public release is blocked until the flags below are settled.** The most important ones (details in "Flags for a public
release" below):

1. OpenStreetMap (ODbL 1.0, share-alike): the exported packages contain `landscape/quality/roads-units.csv` (road length per
   unit, derived from OpenStreetMap), although `docs/modules/quality.md` says the table is not shipped. Either drop it from the
   packages or get a legal reading (`docs/verification.md` 7.2) before any public upload.
2. Copernicus DEM GLO-90 (country package): commercial use is not stated on the pages read; the ESA licence must be read first.
3. Bayerisches Landesamt fuer Statistik, Heft 451 (country package): no licence, "all rights reserved"; ask before shipping.
4. Acknowledgement sentences of CORDEX and CMIP5 are required and not yet in this file; per-run terms rest on the CDS list only.
5. Global Dam Watch is CC BY 4.0 with a request not to redistribute the data whole; BEV terrain and SoilGrids are claimed CC BY 4.0
   without a verification entry; Wikipedia-derived facts in the history tables need a share-alike decision.
6. Attributions below marked "proposed" are written by the project; the providers' own wording was not checked.

The packages `ybbs-opponitz`, `ybbs-greimpersdorf`, `oetztaler-ache-tumpen` and `austria` (10 km and 5 km units) are all
affected by the data flags; see the "Packages" column of the data table.

## Software

| Component | Licence | Notes |
|---|---|---|
| Upstream (`sim/`, `frontend/`, `pipeline/`, `scripts/`, `regions/` tables written by the project) | none chosen | owner decision |
| Godot Engine 4.7.2 (the exported game binary) | MIT, with bundled third-party components | `licenses/godot-engine.txt` holds the licence of the engine and of every bundled component (written by `scripts/dump_godot_licenses.gd` from the engine itself) |
| godot-rust (gdext) 0.5.6: `godot`, `godot-core`, `godot-ffi`, `godot-macros`, `godot-cell` | MPL-2.0 | file-level copyleft; the sources of these crates are public (<https://github.com/godot-rust/gdext>), nothing of them is modified |
| wgpu 30 and its dependencies (GPU preview ensembles) | MIT OR Apache-2.0 | see the crate table |

Rust crates linked into `libupstream_godot.so` (the Linux target, `cargo tree -p upstream-godot`, 94 crates besides the five of
this project; versions in `Cargo.lock`). All are permissive except the MPL-2.0 godot-rust crates above. Their licence texts are
in the crate sources (<https://crates.io>); a release that wants them in one place can generate them with `cargo about` or
`cargo license`.

| Licence (SPDX) | Crates | Names |
|---|---|---|
| MIT OR Apache-2.0 | 62 | allocator-api2 0.2.21, arrayvec 0.7.8, ash 0.38.0+1.3.281, bitflags 2.13.2, block-buffer 0.10.4, cfg-if 1.0.5, cpufeatures 0.2.17, crossbeam-deque 0.8.8, crossbeam-epoch 0.9.21, crossbeam-utils 0.8.23, crypto-common 0.1.7, digest 0.10.7, document-features 0.2.12, either 1.19.0, glam 0.32.1, gpu-allocator 0.28.0, half 2.7.1, hashbrown 0.16.1, hashbrown 0.17.2, itoa 1.0.19, libc 0.2.191, litrs 1.1.0, lock_api 0.4.14, log 0.4.35, naga 30.0.2, naga-types 30.0.2, num-traits 0.2.19, once_cell 1.21.4, parking_lot 0.12.5, parking_lot_core 0.9.12, pollster 1.0.3, presser 0.3.1, proc-macro2 1.0.107, profiling 1.0.18, quote 1.0.47, rayon 1.12.0, rayon-core 1.13.0, renderdoc-sys 1.1.0, scopeguard 1.2.0, serde 1.0.229, serde_core 1.0.229, serde_derive 1.0.229, serde_json 1.0.154, serde_spanned 1.1.3, sha2 0.10.9, smallvec 1.16.6, static_assertions 1.1.0, syn 2.0.119, syn 3.0.10, thiserror 2.0.21, thiserror-impl 2.0.21, toml 1.2.2+spec-1.1.0, toml_datetime 1.1.3+spec-1.1.0, toml_parser 1.1.6+spec-1.1.0, typenum 1.20.1, unicode-width 0.2.3, wgpu 30.0.2, wgpu-core 30.0.2, wgpu-core-deps-windows-linux-android 30.0.2, wgpu-hal 30.0.2, wgpu-naga-bridge 30.0.2, wgpu-types 30.0.2 |
| MIT | 8 | generic-array 0.14.7, libm 0.2.16, ordered-float 5.5.1, rmp 0.8.15, rmp-serde 1.3.1, venial 0.6.1, winnow 1.0.5, zmij 1.0.23 |
| BSD-3-Clause | 2 | zstd 0.14.5, zstd-safe 8.4.0 |
| BSD-3-Clause AND BSD-2-Clause | 1 | zstd-sys 2.2.0+zstd.1.6.0 (compiles in the Zstandard C library, Copyright (c) Meta Platforms, Inc. and affiliates) |
| MPL-2.0 | 5 | godot 0.5.6, godot-cell 0.5.6, godot-core 0.5.6, godot-ffi 0.5.6, godot-macros 0.5.6 |
| Apache-2.0 OR MIT | 4 | bit-set 0.10.0, bit-vec 0.9.1, equivalent 1.0.3, indexmap 2.14.2 |
| Apache-2.0 | 2 | codespan-reporting 0.13.1, spirv 0.4.0+sdk-1.4.341.0 |
| BSD-2-Clause OR Apache-2.0 OR MIT | 2 | zerocopy 0.8.64, zerocopy-derive 0.8.64 |
| Zlib OR Apache-2.0 OR MIT | 2 | bytemuck 1.25.2, bytemuck_derive 1.12.1 |
| (MIT OR Apache-2.0) AND Unicode-3.0 | 1 | unicode-ident 1.0.27 |
| Apache-2.0/MIT | 1 | rustc-hash 1.1.0 |
| ISC | 1 | libloading 0.8.9 |
| MIT OR Apache-2.0 OR Zlib | 1 | raw-window-handle 0.6.2 |
| Unlicense OR MIT | 1 | memchr 2.8.3 |
| Zlib | 1 | foldhash 0.2.0 |

Neither GPL, AGPL nor non-commercial software or data is shipped (rule of `AGENTS.md`); the offline pipeline may use such tools,
and their outputs ship only where their terms allow (see "Used offline only" below).

## Fonts

All SIL Open Font License 1.1, in `frontend/assets/fonts/` with the licence texts (copied to `licenses/` in a release).

| Font | Used for | Copyright |
|---|---|---|
| Kalam (Regular, Bold) | headings, map lettering, handwriting | Copyright (c) 2014, Indian Type Foundry |
| Source Sans 3 (Regular, Italic, Semibold, Bold) | numbers and text | Copyright 2010-2024 Adobe, with Reserved Font Name 'Source' |
| Old Standard TT (Regular, Italic, Bold) | the newspaper | Copyright 2011 The Old Standard Project Authors |
| UnifrakturMaguntia | the newspaper masthead | Copyright (c) 2010, j. 'mach' wust, with Reserved Font Name UnifrakturMaguntia; Copyright (c) 2009, Peter Wiegel |

## Music

`frontend/assets/music/` holds recordings prepared by `scripts/fetch_audio.py` (`docs/modules/audio.md`); the list is
`playlist.cfg` in the same folder. All compositions except "As The Crow Flies" are in the public domain by age; the licence below is that
of the recording, as stated on the source page (opened on 2026-12-17). The game shows title, composer, performer and licence in its About
window. **Changes made to every recording:** cut at the ends, faded in and out, brought to one loudness (some with a narrower
loudness range) and encoded as Ogg Vorbis. The performers do not endorse the game.

| Piece | Composer | Performer | Licence of the recording | Source |
|---|---|---|---|---|
| Aria from the Goldberg Variations (`bach-aria.ogg`) | Johann Sebastian Bach | Kimiko Ishizaka, piano | [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/) | <https://archive.org/details/OpenGoldbergVariations> |
| Prelude in C major (`bach-prelude-c.ogg`) | Johann Sebastian Bach | Kimiko Ishizaka, piano | [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/) | <https://archive.org/details/bach-well-tempered-clavier-book-1> |
| Prelude in E major (`bach-prelude-e.ogg`) | Johann Sebastian Bach | Kimiko Ishizaka, piano | [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/) | <https://archive.org/details/bach-well-tempered-clavier-book-1> |
| Adagio from the Lark Quartet (`haydn-lark-adagio.ogg`) | Joseph Haydn | Musopen String Quartet | public domain | <https://archive.org/details/MusopenCollectionAsFlac> |
| Andante cantabile from the Piano Sonata K. 333 (`mozart-k333-andante.ogg`) | Wolfgang Amadeus Mozart | Brendan Kinsella, piano | [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/) | <https://commons.wikimedia.org/wiki/File:Brendan_Kinsella_-_Mozart_-_Sonata_No_13_In_B_Flat_Major_K333_-_II_Andante_Cantabile.ogg> |
| Andante from the Piano Sonata D. 664 (`schubert-d664-andante.ogg`) | Franz Schubert | Paul Pitman, piano | public domain | <https://archive.org/details/MusopenCollectionAsFlac> |
| Nocturne in E flat major (`chopin-op9-2.ogg`) | Frédéric Chopin | Frank Levy, piano | [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/) | <https://archive.org/details/musopen-chopin-complete-works-flac> |
| Waltz in A flat major (`bodino-brahms-waltz.ogg`) | Johannes Brahms | Mark Bodino, guitar | [CC BY 3.0](https://creativecommons.org/licenses/by/3.0/) | <https://archive.org/details/jamendo-170782> |
| Sarabande from the Holberg Suite (`holberg-sarabande.ogg`) | Edvard Grieg | Marine Chamber Orchestra, strings | public domain | <https://commons.wikimedia.org/wiki/File:Grieg%27s_Suite_for_Strings%2C_Op._40%2C_%22From_Holberg%E2%80%99s_Time%22_-_II._Sarabande_-_Chamber_Orchestra_-_United_States_Marine_Band.mp3> |
| As The Crow Flies (`axletree-crow.ogg`) | Axletree | Axletree, guitar | [CC BY 3.0](https://creativecommons.org/licenses/by/3.0/) | <https://archive.org/details/jamendo-165199> |
| Lágrima (`bodino-lagrima.ogg`) | Francisco Tárrega | Mark Bodino, guitar | [CC BY 3.0](https://creativecommons.org/licenses/by/3.0/) | <https://archive.org/details/jamendo-170782> |
| Allegro moderato from the Piano Sonata in F major (`haydn-ilic-1.ogg`) | Joseph Haydn | Ivan Ilić, piano | [CC BY 3.0](https://creativecommons.org/licenses/by/3.0/) | <https://commons.wikimedia.org/wiki/File:Haydn_sonata_hob._XVI_23_mvt_1.oga> |
| Romanza from the String Quartet op. 51 (`dvorak-romanza.ogg`) | Antonín Dvořák | Musopen String Quartet | public domain | <https://archive.org/details/MusopenCollectionAsFlac> |
| Morning Mood from Peer Gynt (`grieg-morning.ogg`) | Edvard Grieg | Czech National Symphony Orchestra | public domain | <https://archive.org/details/MusopenCollectionAsFlac> |
| Romance (`bodino-romance.ogg`) | Anonymous (Spain) | Mark Bodino, guitar | [CC BY 3.0](https://creativecommons.org/licenses/by/3.0/) | <https://archive.org/details/jamendo-170782> |

The four recordings from the Musopen collection on the Internet Archive carry the Public Domain Mark there. The recording of the Marine
Chamber Orchestra is a work of the United States federal government: public domain in the United States; Wikimedia Commons hosts it
as public domain, the status elsewhere was not checked further.

## Sounds

Field recordings from BigSoundBank, all CC0 1.0 (stated on each page, opened on 2026-12-17), filtered, cut, made into loops and
set in level by `scripts/fetch_audio.py` (`scripts/ambience_sources.cfg`). CC0 asks for no credit; it is given all the same.

| File in `frontend/assets/audio/` | Recording | Author | Source |
|---|---|---|---|
| `river.ogg` | Small Stream #4 | Joseph Sardin | <https://bigsoundbank.com/small-stream-4-s1354.html> |
| `wind.ogg` | Forest: Wind in the Trees | Joseph Sardin | <https://bigsoundbank.com/forest-wind-in-the-trees-s0904.html> |
| `rain_light.ogg` | Summer Rain on Terrace | Joseph Sardin | <https://bigsoundbank.com/summer-rain-on-terrace-s1019.html> |
| `rain_heavy.ogg` | Summer Rain on Terrace | Joseph Sardin | <https://bigsoundbank.com/summer-rain-on-terrace-s1019.html> |
| `thunder_1.ogg` | Thunder #8 | Joseph Sardin & Axeline T. | <https://bigsoundbank.com/thunder-8-s3181.html> |
| `thunder_2.ogg` | Thunder #9 | Joseph Sardin & Axeline T. | <https://bigsoundbank.com/thunder-9-s3182.html> |
| `thunder_3.ogg` | Thunder #10 | Joseph Sardin & Axeline T. | <https://bigsoundbank.com/thunder-10-s3183.html> |
| `flood.ogg` | Mountain stream #3 | Pierre Sibanarco | <https://bigsoundbank.com/mountain-stream-3-s2756.html> |
| `pen_1.wav` | Pencil #2 | Joseph Sardin & Axeline T. | <https://bigsoundbank.com/pencil-2-s3233.html> |
| `pen_2.wav` | Pencil #4 | Joseph Sardin & Axeline T. | <https://bigsoundbank.com/pencil-4-s3235.html> |
| `page.wav` | Great Page That Turns | Denis Chardonnet | <https://bigsoundbank.com/great-page-that-turns-1-s0362.html> |

The stamp and the soft warning (`stamp.wav`, `warn.wav`) are generated by `scripts/make_sounds.py` from noise and sine waves and contain no
third-party material. They fall under the choice of the game's licence.

## Newspaper pictures

`frontend/assets/news/` (resized to at most 640 x 480 px, printed as halftone in the game). All from Wikimedia Commons. The
CC BY-SA pictures stay under their licence (share-alike applies to the pictures, not to the code or data); each is shown with its
credit line in the game (`credits.cfg`). Source URLs and authors: `frontend/assets/news/CREDITS.md` (`licenses/news-pictures.md`
in a release).

| Image | Shows | Licence | Attribution |
|---|---|---|---|
| sputnik.jpg | Sputnik 1 (replica) | Public domain | NASA, public domain, via Wikimedia Commons |
| tiros1.jpg | TIROS-1 television image of Earth | Public domain | NASA, public domain, via Wikimedia Commons |
| silent_spring.jpg | Rachel Carson | Public domain | U.S. Fish and Wildlife Service, public domain, via Wikimedia Commons |
| earth_day.jpg | Earthrise, Apollo 8 | Public domain | NASA, public domain, via Wikimedia Commons |
| landsat1.jpg | Landsat 1 (ERTS-1) satellite | Public domain | NASA, public domain, via Wikimedia Commons |
| oil_crisis_1973.jpg | Reading about gas rationing, 1974 | Public domain | EPA Documerica, National Archives, public domain, via Wikimedia Commons |
| oil_crisis_1979.jpg | Cars queueing at a gas station, 1979 | Public domain | Library of Congress, public domain, via Wikimedia Commons |
| chernobyl.jpg | Damaged unit 4 reactor and shelter at Chernobyl | CC BY-SA 2.0 | Photo: IAEA Imagebank, CC BY-SA 2.0, via Wikimedia Commons |
| berlin_wall.jpg | Opening in the Berlin Wall at the Brandenburg Gate, 1989 | Public domain | U.S. Department of Defense, public domain, via Wikimedia Commons |
| world_wide_web.jpg | NeXT computer used as the first Web server | CC BY-SA 3.0 | Photo: Coolcaesar, CC BY-SA 3.0, via Wikimedia Commons |
| trmm.jpg | TRMM satellite during assembly | Public domain | NASA, public domain, via Wikimedia Commons |
| grace.jpg | GRACE satellite (artist's concept) | Public domain | NASA, public domain, via Wikimedia Commons |
| financial_crisis.jpg | Lehman Brothers headquarters, 15 September 2008 | CC BY 2.0 | Photo: Robert Scoble, CC BY 2.0, via Wikimedia Commons |
| smos.jpg | SMOS satellite scale model | CC BY 2.0 | Photo: DLR German Aerospace Center, CC BY 2.0, via Wikimedia Commons |
| copernicus.jpg | Model of the Sentinel-1 satellite | CC BY-SA 2.0 FR | Photo: Rama, CC BY-SA 2.0 FR, via Wikimedia Commons |
| paris_agreement.jpg | COP21 plenary session, Paris, 12 December 2015 | Public domain | U.S. Department of State, public domain, via Wikimedia Commons |
| covid.jpg | Illustration of SARS-CoV-2 | Public domain | CDC, public domain, via Wikimedia Commons |
| swot.jpg | SWOT satellite (artist's concept) | Public domain | NASA/JPL, public domain, via Wikimedia Commons |
| hydrological_decade.jpg | USGS stream gauge, Steele Creek, Ilion, New York | Public domain | USGS, public domain, via Wikimedia Commons |
| right_to_water.jpg | Drinking water flowing from a public tap | CC0 | Photo: Mateusz Konieczny (CC0), via Wikimedia Commons |
| energy_crisis_2022.jpg | Gas burner flame | CC0 | Photo: Lisafern (CC0), via Wikimedia Commons |
| korean_war_boom.jpg | Voelklingen iron and steel works, Saar | Public domain | U.S. National Archives, public domain, via Wikimedia Commons |
| state_treaty.jpg | Signatures on the Austrian State Treaty | Public domain | Karl Gruber, public domain, via Wikimedia Commons |
| zwentendorf.jpg | Zwentendorf nuclear power plant | CC BY-SA 4.0 | Photo: C.Stadler/Bwag, CC BY-SA 4.0, via Wikimedia Commons |
| hainburg.jpg | Stopfenreuther Au (Hainburger Au), Donau-Auen National Park | CC BY-SA 4.0 | Photo: L.Spelitz, CC BY-SA 4.0, via Wikimedia Commons |
| iron_curtain.jpg | Dismantling the Iron Curtain on the Hungarian-Austrian border, 1989 | CC BY-SA 3.0 | Photo: FORTEPAN / Urbán Tamás, CC BY-SA 3.0, via Wikimedia Commons |
| danube_convention.jpg | The Danube near Melk, Wachau | CC BY-SA 4.0 | Photo: Jakub Hałun, CC BY-SA 4.0, via Wikimedia Commons |
| eu_accession.jpg | Flag of Europe | Public domain | Flag of Europe, public domain, via Wikimedia Commons |
| wfd.jpg | Traun River near Obertraun | CC BY-SA 4.0 | Photo: Андрей Романенко, CC BY-SA 4.0, via Wikimedia Commons |
| flood_2002.jpg | Flood in Schladming, August 2002 | CC BY-SA 3.0 | Photo: Ewald Gabardi, CC BY-SA 3.0, via Wikimedia Commons |

## Data

The packages hold resampled, aggregated, fitted or per-unit tables, not the original files. The tables below were compiled
from the repository on 2026-12-15 (`pipeline/raw_sources.toml`, `docs/verification.md`, `docs/research/data.md`, the module pages,
the package manifests and the `SOURCE.txt` files of the raw data); no licence text was fetched from the providers for this
file. A statement marked "not confirmed in the repository" has no support there. Dates of the checks in the repository:
2026-11-23 to 2026-11-25. Package columns: **O** = ybbs-opponitz, **G** = ybbs-greimpersdorf, **T** = oetztaler-ache-tumpen,
**A** = austria (and austria-5km).

### Shipped data

All derived: the packages hold resampled, aggregated, fitted or per-unit tables, not the original files. Exceptions are
noted in the use column.

| # | Source (publisher) | Used for in the packages | Licence as recorded | Required attribution text | Packages | Status |
|---|---|---|---|---|---|---|
| 1 | eHYD gauge data (Bundesministerium fuer Land- und Forstwirtschaft, Hydrographischer Dienst) | observed daily discharge `discharge_m3s.f32` (the gauge of each catchment); in A the boundary inflows `landscape/boundaries/*.csv` of the Inn, Rhine and March cuts; reference statistics in `quality_reference.toml` | CC BY 4.0 (`raw_sources.toml`; `quality_reference.toml`: "eHYD (BML), CC BY 4.0") | proposed: "Contains data of eHYD, Hydrographischer Dienst, BML (CC BY 4.0, https://ehyd.gv.at)". Exact wording required by the provider: not confirmed in the repository | O G T A | unverified (stated only) |
| 2 | SPARTACUS v2 daily 1 km (GeoSphere Austria) | precipitation and temperature of `forcing.f32` per unit; fitted weather generator and `downscale` | CC BY 4.0 (`raw_sources.toml`, verification 5 table row 41 and section 12) | proposed: "Contains data of GeoSphere Austria, SPARTACUS v2 (CC BY 4.0, https://data.hub.geosphere.at/dataset/spartacus-v2-1d-1km)". Provider wording: not confirmed in the repository | O G T A | verified (pipeline docstrings; dataset page not re-read) |
| 3 | ERA5-Land (Copernicus Climate Change Service, ECMWF) | humidity, radiation and wind of `forcing.f32`; years 1950 to 1960 before SPARTACUS; scaled reanalysis for foreign units | "Copernicus licence (CC BY)" (`raw_sources.toml`); "CC-BY licence ... version not stated" (verification section 9, dataset page) | quoted in the repository (soil-frost.md, verification 9): "Contains modified Copernicus Climate Change Service information" (add the year of the data and the usual "Neither the European Commission nor ECMWF is responsible for any use ..." sentence only if the licence text requires it: not confirmed in the repository) | O G T A | partial (CC-BY version not stated; licence text not re-read) |
| 4 | DWD HYRAS-DE (Deutscher Wetterdienst) | precipitation, temperature, humidity and radiation of the German units of A, matched to SPARTACUS | CC BY 4.0 (file attribute `license` and server terms of May 2024, `data/raw/dwd-hyras/SOURCE.txt`) | quoted in the repository: "Deutscher Wetterdienst (DWD), HYRAS-DE" | A | verified (file attribute and terms of use quoted in SOURCE.txt) |
| 5 | EURO-CORDEX EUR-11 regional climate model runs (CORDEX modelling groups via ESGF) and CMIP5 global-mean temperature of the driving models | only the fitted precipitation sensitivity table `climate/patterns.csv` (a statistical summary, copied from `patterns-monthly-cordex.csv`) | no licence field in ESGF; the runs used are in the CDS "unrestricted" list (verification 7.4); CMIP5 unrestricted since May 2020 | the CORDEX acknowledgement sentence and table of the modelling groups, and the CMIP5 acknowledgement: required by the terms (verification 7.4: "CORDEX terms (c), CMIP5 terms (3)"), exact sentences not quoted in the repository: not confirmed in the repository (take them from the CORDEX terms of use, 2 May 2013, and the PCMDI CMIP5 terms) | O G A (T has no climate files) | partial (per-run terms inferred from the CDS list; centres' own statements not retrieved) |
| 6 | CMIP6 (WCRP, modelling centres via the Pangeo archive) | `climate/patterns.csv` temperature, humidity, radiation and wind parts, `heavy_share.csv`, `land_params.csv` (coefficients fitted from 15 monthly and 4 daily models) | CC BY 4.0 per the WCRP CMIP6_CVs table for every model checked (GISS: CC0); the `license` attribute of the archived stores still carries the old CC BY-SA / CC BY-NC-SA text for GFDL, MRI, NCC, CSIRO (BY-SA) and IPSL (BY-NC-SA) (`climate-layer.md`) | model citations (data citation) as required by the CMIP6 terms; the list of the 15 models and their DOIs is not in the repository as ready credits text: not confirmed in the repository | O G A | verified for the table; partial for the stores' attributes (see flag 9) |
| 7 | RCMIP v4.0.0 (Nicholls et al. 2021) and PRIMAP-hist v2.6.1 (Guetschow et al.) | `climate/scenario_ssp*.csv`, `player_emissions.csv`, emission shares in `climate_game.toml` | CC BY 4.0 for both (records 4589727 and 15016289; v5.1.0 of RCMIP and v2.7+ of PRIMAP-hist are CC BY-SA / CC BY-NC-SA and were avoided) | quoted in the repository: Nicholls et al. 2021, GMD 14, 5203, doi:10.5281/zenodo.4589727; Gueschow et al. 2025 [sic, the repository spells "Gueschow"]; PRIMAP-hist: Guetschow, J.; Pflueger, M. et al. 2025, PRIMAP-hist v2.6.1, doi:10.5281/zenodo.15016289, and Guetschow et al. 2016, ESSD 8, 571 | O G A | verified (licence fields and checksums); composite upstream sources (CEDS, GCP, PRIMAP, SSP data of Gidden et al.) not re-read |
| 8 | HadCRUT5 global mean temperature (Met Office Hadley Centre) | `climate/gmt_observed.csv` | Open Government Licence v3 | quoted in the file header: "HadCRUT.5.2.0.0 data were obtained from http://www.metoffice.gov.uk/hadobs/hadcrut5 on 2026-11-23 and are (c) British Crown Copyright, Met Office 2026, provided under an Open Government License, http://www.nationalarchives.gov.uk/doc/open-government-licence/version/3/" ; Morice et al. 2021, JGR Atmos. 126, e2019JD032361 | O G A | verified (terms page checked 2026-11-23, `climate-layer.md`) |
| 9 | CO2 record (Law Dome ice cores, Etheridge et al. 1996; NOAA GML) | `climate/co2_observed.csv`, `landcover/co2.csv` | public domain (header of `co2_observed.csv`); approximate values | proposed: "Etheridge et al. 1996, JGR 101, 4115-4128; NOAA Global Monitoring Laboratory". Licence of the Law Dome series itself: not confirmed in the repository | O G A | unverified (stated only) |
| 10 | Copernicus DEM GLO-90 (ESA / Copernicus, DLR, Airbus) | country terrain at 200 m (EPSG:3035, average of GLO-90 cells) behind `elevation.f32`, `terrain.json`, `bands.csv`, `mask.u8`, unit geometry, lithology and glacier grids of A | "free licence" for GLO-30 and GLO-90; commercial use not stated on the pages read (verification 12) | quoted in the repository: "produced using Copernicus WorldDEM-90 (c) DLR e.V. 2010-2014 and (c) Airbus Defence and Space GmbH 2014-2018 provided under COPERNICUS by the European Union and ESA; all rights reserved" | A | partial (commercial use open; see flag 1) |
| 11 | BEV Airborne Laser Scanning digital terrain model (Bundesamt fuer Eich- und Vermessungswesen) | catchment terrain (25 m) behind all derived grids of O G T | CC BY 4.0 (`pipeline/dem_bev.py` docstring, `region.toml`; metadata DOI 10.48677/5f1a1cd9-1690-4b48-87ba-81016ce006fd). This source is not in `raw_sources.toml` and has no entry in `docs/verification.md` | proposed: "Contains data of the Bundesamt fuer Eich- und Vermessungswesen (BEV), ALS DTM (CC BY 4.0)". Provider wording: not confirmed in the repository | O G T (A only where the catchment grids feed the donors) | unverified (stated only) |
| 12 | Geological map of Austria 1:500,000 (GeoSphere Austria) | `lithology.u8`, `geology.json`, `unit_geology.csv`; the tables `lithology_*.csv` of `regions/austria/` are parameters per class of this map | CC BY 4.0 (`raw_sources.toml`, `region.toml`) | proposed: "Contains data of GeoSphere Austria, Geological map of Austria 1:500,000 (CC BY 4.0)". Provider wording: not confirmed in the repository | O G T A | unverified (stated only) |
| 13 | ESA WorldCover 2021 v200 (ESA, Zanaga et al. 2022) | present land cover shares, land use for diffuse loads, C weights of the erosion model | CC BY 4.0 (product page; not re-read in the legal text, verification 6) | proposed: "Contains data of ESA WorldCover 2021 (c) ESA WorldCover project / Contains modified Copernicus Sentinel data (2021) processed by ESA WorldCover consortium, CC BY 4.0"; Zanaga et al. 2022, doi:10.5281/zenodo.7254221. The provider's attribution sentence is not quoted in the repository: not confirmed in the repository | O G A (T: not in package) | partial (stated by provider, legal text not re-read) |
| 14 | CORINE Land Cover 1990-2018 as published by Umweltbundesamt Austria on data.gv.at (EEA, Copernicus Land Monitoring Service) | land cover changes, forest leaf type, mapped marsh and peat extent (classes 411, 412), industrial polygons (class 121), corridor land use of the ecology model; the fitted allocation rule and the built-up area per household of new building land (`regions/common/zoning.toml` `[land_take]`) | CC BY 4.0 (stated on the data.gv.at records) | credits "Umweltbundesamt and EEA" (`landcover.md`); proposed: "Contains data of Umweltbundesamt GmbH / EEA, CORINE Land Cover (CC BY 4.0)" | O G A | unverified (stated only; "not re-read", verification 10) |
| 15 | HILDA+ GLOB-1.0-f (Winkler et al. 2021) | land cover reconstruction 1950-1990, built-up extent before 1975 on the settlements map | CC BY 4.0 (PANGAEA) | Winkler et al. 2021, Nature Communications 12, 2501, doi:10.1594/PANGAEA.921846 | O G A | unverified (stated only; "not re-read", verification 13) |
| 16 | UTrack moisture recycling climatology (Tuinenburg, Theeuwen and Staal 2020) | `landscape/moisture/links.csv`, `unit_cells.csv` (aggregated footprints) | CC BY 4.0 (PANGAEA) | Tuinenburg et al. 2020, ESSD 12, 3177, doi:10.1594/PANGAEA.912710 | G A (O has no moisture folder) | unverified (stated only) |
| 17 | GHSL GHS-POP R2023A (European Commission, JRC) | spatial pattern of the population per epoch, scaled to municipal totals; demand tables `demand/demand-*.csv`, `settlements.csv` | CC BY 4.0 (`docs/research/population.md`, `raw_sources.toml`) | the citation of GHS-POP R2023A is not in the repository: not confirmed in the repository; proposed: "Contains data of the European Commission, Joint Research Centre, GHSL (GHS-POP R2023A)" | O G A | verified on the provider page 2026-11-23 (`population.md`, "read on the provider pages") |
| 18 | Statistik Austria open data: municipal population since 1869, population stock since 2002, municipality boundaries 1 January 2026 | municipal totals scaling the grid; the national border and municipalities in `borders.json` | CC BY 4.0 (metadata `OGDEXT_REG_SRV_1`, `OGD_f0743_VZ_HIS_GEM_3`, `OGD_bevstandjbab2002_BevStand_<year>`) | quoted in `borders.json` and `region.toml`: "Statistik Austria, municipality boundaries 1 January 2026 (data.statistik.gv.at, CC BY 4.0)". For the population tables the repository gives the pattern "Datenquelle: STATISTIK AUSTRIA" only for the energy balance, so the population wording is proposed | O G T A | verified (`population.md`, metadata pages read) |
| 19 | Natural Earth 1:10m (admin-0 countries; populated places, rivers, lakes, marine areas) | the drawing of Europe around the map (`regions/common/continents/`), country mask, neighbour borders in `borders.json`, owner grid of A | public domain (Natural Earth terms; "not re-read", verification 12) | quoted in `borders.json`: "Natural Earth admin-0 countries 1:10m (public domain), naturalearthdata.com" (no attribution required) | O G T A | partial (terms page not re-read) |
| 20 | INVEKOS Schlaege (Agrarmarkt Austria) | per-unit crop class areas `irrigation/class_areas.csv` and crop tables (parcel year 2024) | CC BY 4.0 / "CC-BY-AT 4.0" (AMA INSPIRE metadata and EuroCrops wiki, source.coop mirror; verification section 3 table row 40 and 7.2); data.gv.at and the INSPIRE geoportal were not reachable | quoted in the repository: "Datenquelle: Agrarmarkt Austria"; AMA clause: source credit "(c) Agrarmarkt Austria as a geodata agency" (EuroCrops wiki) | O G A | partial (three secondary quotations; primary pages not reached) |
| 21 | HydroWASTE v1.0 (Ehalt Macedo et al. 2022) | wastewater plant positions and population served: `quality/plants.csv`, sites | CC BY 4.0 (figshare record, verification 6) | quoted in `site_sources.toml`: "HydroWASTE v1.0 database of wastewater treatment plants (CC BY 4.0)"; Ehalt Macedo et al. 2022, ESSD 14, 559, doi:10.6084/m9.figshare.14847786 | O G A | verified |
| 22 | EEA Industrial Reporting database (IED and E-PRTR), v16, read from the unchanged Zenodo copy (Eftekhari 2026, DTU) | industrial point sources: `quality/industry.csv`, `landscape/industry.csv` | CC BY 4.0 (EEA dataset page, verified 2026-11-23; Zenodo record `cc-by-4.0`) | quoted in verification section 10: "European Environment Agency (EEA), Industrial Reporting v16, CC BY 4.0; copy: Eftekhari 2026, Zenodo"; `site_sources.toml`: "EEA Industrial Reporting database, IED and E-PRTR: facilities reporting direct releases to water (European Environment Agency, CC BY 4.0)" | O G A | verified (the copy carries the EEA disclaimer: "The European Environment Agency (EEA) is not responsible for the accuracy or further use of this derivative work") |
| 23 | Eurostat aei_pr_gnb gross nutrient balance, Austria and seven neighbours | `quality/surplus.csv` (N and P per ha, series 2000-2023), `quality/nitrogen-units.csv` (balance and manure of the countries) | Eurostat re-use policy, CC BY 4.0 (Commission Decision 2011/833/EU) | proposed: "Source: Eurostat (aei_pr_gnb), re-use under Commission Decision 2011/833/EU". Wording required by Eurostat: not confirmed in the repository | O G A | verified (data read, verification 6) |
| 24 | HydroLAKES v1.0 points (Messager et al. 2016; hydrosheds.org), Global Dam Watch v1.0 (Lehner et al. 2024; includes GRanD), GLOBathy (Khazaei et al. 2022), national override table `reservoirs.csv` (Land Oberoesterreich lake data) | `waterbodies/waterbodies.csv`: lakes and reservoirs with area, volume, depth, year, purpose | HydroLAKES CC BY 4.0 (verified); GDW CC BY 4.0 with a request not to redistribute the data in whole in the original format; GLOBathy CC0 (verified); Land Oberoesterreich lake data: licence not stated in the repository | citations: Messager et al. 2016 (journal reference not confirmed in the repository, only author and year are named); Lehner et al. 2024 (Global Dam Watch v1.0, figshare 25988293); Khazaei et al. 2022. HydroSHEDS credit wording for HydroLAKES: not confirmed in the repository | O (waterbodies folder) and A | verified for HydroLAKES, GDW and GLOBathy; unverified for the Land OOe table |
| 25 | JRC Hydro-power plants database; WRI Global Power Plant Database v1.3.0; Open Power System Data conventional power plants (2020-10-01); `hydropower.csv` (operator pages, e.g. Verbund, Illwerke) | `landscape/hydropower/plants.csv` and, for A, the plant table and `hydropower_schemes.csv` facts | JRC CC BY 4.0; WRI CC BY 4.0; OPSD CC BY; operator facts: no licence (facts read on operator pages, one source URL per row) | proposed: "Contains data of the JRC Hydro-power database (CC BY 4.0), the WRI Global Power Plant Database v1.3 (CC BY 4.0) and Open Power System Data (CC BY)". Exact credit wording of each: not confirmed in the repository | O (hydropower plants table, if non-empty) G (not listed) T A | unverified (stated only); operator facts: not applicable (no licence stated) |
| 26 | NGP 2021 river typology, transverse structures, impoundments, residual flow, hydropeaking and river water body geometry (Umweltbundesamt / BMLUK via data.gv.at, `wisa-pressures-ngp2021`, `wisa-ecostatus` geometry GPKG) | `landscape/ecology/barriers.csv`, `reaches.csv` | CC BY 4.0 for the GPKG and pressures layers (`raw_sources.toml`) | proposed: "Contains data of Umweltbundesamt / BMLUK, NGP 2021 (CC BY 4.0, data.gv.at)". Exact wording: not confirmed in the repository | O G A | unverified (stated only; no entry in `docs/verification.md`) |
| 27 | Regional hydromorphology surveys: Land Tirol (`hymo-tirol`), Land Salzburg (`hymo-salzburg`), Land Oberoesterreich (`hymo-ooe`) | morphology class per reach in `ecology/reaches.csv` of A | CC BY 4.0 (`raw_sources.toml`, data.gv.at records; Salzburg: "licence in the OGD metadata XML") | proposed: "Contains data of Land Tirol / Land Salzburg / Land Oberoesterreich (CC BY 4.0, data.gv.at)" | A | unverified (stated only) |
| 28 | SoilGrids 2.0 (ISRIC) | soil erodibility K per unit in `sediment/units.csv` | CC BY 4.0 (ISRIC README quoted in `sediment.md`); source is not in `raw_sources.toml` | proposed: "SoilGrids 2.0, Poggio et al. 2021, SOIL 7, 217-240, ISRIC - World Soil Information, CC BY 4.0" (the pipeline writes this line into the converted files) | O G A | unverified (stated only; no entry in `docs/verification.md`) |
| 29 | Global Lakes and Wetlands Database GLWD v2.0 (Lehner et al. 2025); CORINE 411/412 (row 14) | `wetlands/potential.csv`, `peat.csv`, `present.csv` | CC BY 4.0 (figshare record 28519994; verified 2026-11-23) | Lehner et al. 2025, ESSD 17, 2277-2329, doi:10.5194/essd-17-2277-2025; data doi:10.6084/m9.figshare.28519994 | O G A | verified |
| 30 | Austrian Glacier Inventories GI 1-4 (PANGAEA; Patzelt 2015, Kuhn et al. 2015 and others) and Randolph Glacier Inventory 7.0 (RGI Consortium) | `landscape/glaciers/glacier-bands.csv`, `glaciers.json` (areas per elevation band) | GI 1-4: CC BY 3.0 (PANGAEA licence field, checked 2026-11-23); RGI 7.0: CC BY 4.0 (CDS entry and user guide 1.3) | quoted in the repository: RGI 7.0 Consortium 2023, doi:10.5067/f6jmovy5navz; GI 1: Patzelt 2015, doi:10.1594/PANGAEA.844983; GI 2: Kuhn et al. 2015, doi:10.1594/PANGAEA.844984; GI 3: doi:10.1594/PANGAEA.844985 (Fischer et al. 2015, The Cryosphere 9, 753); GI 4: Buckel and Otto, doi:10.1594/PANGAEA.887415 | T A (O has no glacier table) | verified |
| 30a | Ice thickness of the Austrian glaciers of 2006 (Helfricht, Huss, Fischer and Otto 2019) | `regions/austria/glacier_thickness.csv`: ten averages of the relative thickness by elevation over 267 glaciers; they shape the column `thickness_m` of `landscape/glaciers/glacier-bands.csv` | CC BY-SA 4.0 (PANGAEA licence field, checked 2026-12-16); the table is an adaptation and is itself under CC BY-SA 4.0, as its header states; the rest of the repository is not | Helfricht, K., Huss, M., Fischer, A., Otto, J.-C. (2019), PANGAEA, doi:10.1594/PANGAEA.898651, CC BY-SA 4.0, averaged by this project; Helfricht et al. 2019, Front. Earth Sci. 7, 68, doi:10.3389/feart.2019.00068 | A | verified |
| 31 | Glacier ice albedo from Landsat Collection 2 Level-2 (USGS) and Sentinel-2 L2A (Copernicus) | `landscape/glaciers/ice-albedo.csv` (derived late-summer albedo table) | Landsat: public domain; Sentinel-2: free, full and open | Landsat: "Landsat Collection 2 Level-2 image courtesy of the U.S. Geological Survey"; Sentinel-2: "Contains modified Copernicus Sentinel data [year]" (both quoted in verification 11) | T | verified |
| 32 | GeoSphere Austria station data (Stationsdaten-v2 1 d and 1 h) | in T and A the homogenisation of the forcing against a reference station (Obergurgl) enters `forcing.f32`; the hourly stations are fitted into `regions/austria/rain_cascade.toml` (a fitted table, ships as is) | CC BY 4.0 (`raw_sources.toml`; "commercial use with attribution", `snow-glacier.md`) | proposed: "GeoSphere Austria, Stationsdaten-v2 (1 d, 1 h), CC BY 4.0, doi 10.60669/9bdm-yq93 (hourly)" | T A (the cascade table is read by all) | unverified (stated only) |
| 33 | Statistik Austria Energiebilanzen Oesterreich 1970-2025 | `regions/austria/energy_history.csv` (read by the society game) | CC BY 4.0 (`raw_sources.toml`) | quoted in every row of the file: "Datenquelle: Statistik Austria - Energiebilanzen Oesterreich 1970-2025 (CC BY 4.0)" | A (the table is in `regions/`, read for any country game) | unverified (stated only) |
| 34 | FAOSTAT production and trade; Mekonnen and Hoekstra 2011 water footprints | `regions/austria/food_history.csv` (tonnes and virtual water per product group) | FAOSTAT CC BY 4.0 (terms read 2026-11-25, "no use to promote a business"); Mekonnen and Hoekstra: CC BY 3.0 (article) | quoted in the file header: "FAOSTAT (FAO 2026, QCL and TCL, CC BY 4.0) and Mekonnen and Hoekstra 2011 (HESS 15, 1577, CC BY 3.0)" | A | verified (FAOSTAT terms read; footprints: article licence) |
| 35 | AMECO (European Commission) and Maddison Project Database 2023 | `regions/austria/gdp.csv` (real GDP 1950 onward) | AMECO: EC reuse; Maddison: CC BY 4.0 (`raw_sources.toml`) | quoted per row: "Maddison Project Database 2023 growth, chained to AMECO 1960"; AMECO wording: not confirmed in the repository. Verification 7.3 notes "GDP 1950 ... Maddison series not reached" (older note; the later table cites it) | A | unverified (stated only) |
| 36 | GKD Bayern (Bayerisches Landesamt fuer Umwelt) | boundary inflow series of the Bavarian cuts in `landscape/boundaries/*.csv` (14 of 17 files); validation gauges | CC BY 4.0 (`gkd_download.py` docstring, `raw_sources.toml`) | proposed: "Contains data of the Bayerisches Landesamt fuer Umwelt, Gewaesserkundlicher Dienst Bayern, www.gkd.bayern.de (CC BY 4.0)" | A | unverified (stated only) |
| 37 | GeoNames `cities500` | names of towns abroad on the country map (`settlements.csv`, `industry.csv` names, ids) | CC BY 4.0 (readme.txt of the dump, verified 2026-11-24) | quoted: "This work is licensed under a Creative Commons Attribution 4.0 License"; credit GeoNames (https://www.geonames.org) | A | verified |
| 38 | GHSL GHS-BUILT-S R2023A non-residential surface (European Commission, JRC) | industrial or commercial estates abroad in `landscape/industry.csv` (source id `ghsl-nres`) | Commission Decision 2011/833/EU: "reuse is authorised, provided the source is acknowledged"; JRC catalogue lists COM_REUSE | quoted in verification 14: "provided free-of-charge (c) European Union, 2023. Reuse is authorised, provided the source is acknowledged"; citation Pesaresi, Politis (2023), doi:10.2905/9F06F36F-4B11-47EC-ABB0-4F8B7B1D72EA; `site_sources.toml` shows the credit line in the game | A | verified (tile archive terms and JRC record read) |
| 39 | BKG VG250 municipality polygons (Bundesamt fuer Kartographie und Geodaesie) | foreign (Bavarian) municipality zones behind the foreign population tables and the demand tables of A (derived values per unit; polygons not shipped) | dl-de/by-2-0 | quoted in verification 15: credit "(c) BKG (2026) dl-de/by-2-0" with the list of data sources (the exact "Datenquellen" list is not in the repository: not confirmed in the repository) | A | verified (product page, 2026-11-24) |
| 40 | Bayerisches Landesamt fuer Statistik: GENESIS-Online 12411-002 and Heft 451 (Beitraege zur Statistik Bayerns) | Bavarian municipal population series behind the foreign demand tables of A (aggregated per unit) | GENESIS: CC BY 4.0 per the Impressum (quoted below); Heft 451: no licence line in the volume, "Alle Rechte vorbehalten" on the library page | GENESIS wording quoted in `SOURCE.txt`: "Die Veroeffentlichungen und Daten des Bayerischen Landesamtes fuer Statistik stehen unter einer Creative Commons Namensnennung 4.0 International Lizenz (CC BY 4.0). Vervielfaeltigung und Weiterverbreitung, auch auszugsweise, mit Quellenangabe ist gestattet." Heft 451: "use with source attribution, ask the Landesamt before redistributing the OCR text" | A | GENESIS verified; Heft 451 open (see flag 6) |
| 41 | CUZK RUIAN (Czech Office for Surveying) and CZSO census open data (170240-17, SLDB 2021) | Czech municipality zones and census series behind the foreign demand tables of A | CC BY 4.0 for both (`raw_sources.toml`); CZSO: "derived data to be marked as such" | proposed: "Contains data of CUZK (RUIAN) and CZSO, CC BY 4.0; derived data". CUZK wording: not confirmed in the repository | A | CUZK: partial (conditions seen in search results, page not opened); CZSO: verified in the research |
| 42 | UN World Population Prospects 2024 (UN DESA) | index series for foreign groups (Slovakia, Hungary, Slovenia, Italy, Switzerland and others) before 1975 | CC BY 3.0 IGO | proposed: "United Nations, Department of Economic and Social Affairs, Population Division (2024). World Population Prospects 2024, CC BY 3.0 IGO" | A | partial (from search results; download page answered 404) |
| 43 | Compiled historic tables in `regions/austria/` (`industry_history.csv`, `wastewater_plant_history.csv`, `site_history.toml`, `supply.toml`, `world_events.toml`, `sites-country`) | historic works, plant years, supply lines and event dates (facts from Wikipedia and German Wikipedia pages, company histories, operator brochures, municipal and provincial pages, BMLFUW Lagebericht 2018) | no licence stated per row; Wikipedia text is CC BY-SA, here only years and facts are taken (`hydropower.md` states that Wikipedia-only values were removed from `hydropower.csv` because of share-alike; `industry_history.csv` still names Wikipedia as a source) | proposed: "Historic facts compiled from the pages named in the `source` columns of `regions/austria/industry_history.csv` and `wastewater_plant_history.csv`". Whether CC BY-SA attribution is needed for facts taken from Wikipedia: not confirmed in the repository | A (all packages that carry the sites history: O G A) | unverified |
| 44 | BMLUK / BMLFUW publications quoted in region tables (Nitratbericht 2024 Zusatzband, Kommunales Abwasser 2018, sewer connection shares) | values quoted in `quality.toml`, `site_history.toml` | publication; "values quoted with source" | proposed: "Source: BML Nitratbericht 2024; BMLFUW, Kommunales Abwasser, Oesterreichischer Bericht 2018" | O G A | verified (values read in the PDFs) |
| 45 | NAHosMIP monthly temperature and precipitation (Jackson et al. 2023, doi:10.5281/zenodo.14884357) and CESM1 runs with and without the Atlantic circulation (van Westen et al. 2025, doi:10.5281/zenodo.16905376) | fitted table `regions/austria/amoc_pattern.csv` (sandbox lever; region table, in no package) | CC BY 4.0 (both Zenodo records) | in the file header: names, papers, DOIs, changes made | all | ok |
| 46 | FAO Gridded Livestock of the World 4, reference year 2020 (GLW4-2020) | `quality/nitrogen-units.csv` (manure nitrogen per hectare of farmland around every unit) | CC BY 4.0 (FAO catalogue record 9d1e149b-d63f-4213-978b-317a8eb42d02, read 2026-12-17) | proposed: "Contains data of FAO, Gridded Livestock of the World 4, 2020 (CC BY 4.0)". Provider wording: not confirmed in the repository | O G A | verified (catalogue page read) |
| 47 | JRC European river flood hazard maps (European Commission, Joint Research Centre; Dottori et al. 2022) | `flood/exposure.csv` (inundated area, mean depth, share of people and damage-equivalent area per land-use class of every unit for the return periods 10 to 500 years; derived per unit, maps not shipped); km of road and railway under water by return period in `transport/link_units.csv` | CC BY 4.0 (`copyright.txt` of the JRC open-data folder, read 2026-12-19: "(c) European Union, 1995-2026 ... licensed under the Creative Commons Attribution 4.0 International (CC BY 4.0) licence") | proposed: "Contains modified data of the JRC European river flood hazard maps, (c) European Union, 1995-2026, CC BY 4.0 (Dottori et al. 2022, ESSD 14, 1549-1569)"; changes: cut to the unit grid and summed per unit | O G A | verified |
| 48 | Huizinga, de Moel and Szewczyk 2017, Global flood depth-damage functions (European Commission, JRC105688) | European depth-damage curves (`regions/common/flood_damage.toml`) and the Austrian maximum damage per land-use class (`[flood_assets]` of `regions/austria/society.toml`), folded into `flood/exposure.csv` | (c) European Union 2017, reuse authorised provided the source is acknowledged (Commission Decision 2011/833/EU) | proposed: "Flood damage functions: Huizinga, J., de Moel, H., Szewczyk, W. (2017), Global flood depth-damage functions, JRC105688, (c) European Union" | O G A | partial (JRC reuse policy; publication page not re-read for a separate licence) |
| 49 | FLOPROS flood protection standards (Scussolini, Aerts, Jongman, Bouwer, Winsemius, de Moel and Ward 2016) | `flood/protection.csv` (protection standard per unit on the flood maps: the merged river layer of the Austrian state, derived per unit) | CC BY 3.0 (supplement title page: "(c) Author(s) 2016. CC Attribution 3.0 License"; "the copyright of individual parts of the supplement might differ") | proposed: "Flood protection standards: FLOPROS (Scussolini et al. 2016, NHESS 16, 1049-1061, doi:10.5194/nhess-16-1049-2016), CC BY 3.0; aggregated per unit" | O G A | partial (supplement licence read; the shapefile carries no separate licence) |
| 50 | Statistik Austria, Bevoelkerungsprognose 2026 (25 November 2026), Bevoelkerungsbewegung 2026 (25 November 2026) and Haushaltsprognose 2026 (9 December 2026), open data `OGD_bevstprog_PR_BEVJD_11`, `OGD_bevbewegung_BEV_BEW_3` and `OGD_f1741_HH_Proj_202302` | `regions/austria/population_projection.csv` (annual mean population by Bundesland, main, growth, ageing and upper migration scenarios, 2015-2080, summed over sex and age; annual natural change and net migration of the upper migration scenario, 2015-2079): the people of the units after 2023; the household sizes after 2024 in `regions/common/zoning.toml` `[land_take]` (population over private households) | CC BY 4.0 (terms page of data.statistik.gv.at and the dataset metadata, read 2026-12-20 and 2026-12-21) | "Datenquelle: Statistik Austria - data.statistik.gv.at"; changes: summed over sex and age groups, natural change births minus deaths, net migration as the year-on-year change of the upper migration population minus natural change, ratio of population to households | A O G (region tables read by every game) | verified (terms and metadata read 2026-12-20; `OGD_bevbewegung_BEV_BEW_3` metadata read 2026-12-21) |
| 51 | OeROK-Regionalprognosen 2021, Bevoelkerung (Statistik Austria for the Oesterreichische Raumordnungskonferenz, 2022), `OeROK_Prognose_2021.ods` on statistik.at | the district rows of `regions/austria/population_projection.csv` (population on 1 January 2021-2051 by political district and Bundesland): each district's change of share within its Bundesland | no dataset licence; the statistik.at legal notice (Impressum, read 2026-12-20) allows copying and distribution for commercial and non-commercial purposes with the source "STATISTIK AUSTRIA" and a note that edited contents were edited; the OeROK terms require written consent for reproduction, adaptation, distribution and exploitation beyond copyright limits, and consent was obtained (user confirmation, 2026-12-21) | proposed: "Quelle: OeROK-Regionalprognosen 2021, Bearbeitung: STATISTIK AUSTRIA; bearbeitet (Summen der Bezirke, Anteile je Bundesland)" | A O G | verified (OEROK consent obtained 2026-12-21; statistik.at terms read 2026-12-20) |
| 52 | OpenStreetMap contributors: wind turbines of Austria (`power=generator`, `generator:source=wind`, Overpass API) | column `wind_share` of `energy/units-energy.csv` (share of every unit in the rated power of all turbines) | ODbL 1.0, share-alike: the table is a derived database under the ODbL and stays a file of its own | "(c) OpenStreetMap contributors, ODbL 1.0, https://www.openstreetmap.org/copyright" | none yet (opt-in: only packages built with the energy tables (`--energy` or `[sources] energy`)) | verified (licence); see flag 25 |
| 53 | Wiesenhofer, Schauppenlehner and Mikovits 2026 (BOKU), High-resolution polygons of photovoltaic (PV) panels from orthophoto segmentation in Austria | column `pv_share` of `energy/units-energy.csv` (share of every unit in the panel area) | CC BY 4.0 (Zenodo record 18152782) | "Wiesenhofer, Schauppenlehner and Mikovits 2026, doi:10.5281/zenodo.18152782, CC BY 4.0; changed: panel areas summed per unit" | none yet (opt-in: only packages built with the energy tables (`--energy` or `[sources] energy`)) | verified (Zenodo record) |
| 54 | Eurostat nrg_inf_epcrw, electricity production capacities for renewables and wastes | `energy/capacity.csv` (installed wind and PV by year) | Eurostat re-use policy, CC BY 4.0 (Commission Decision 2011/833/EU) | "Source: Eurostat (nrg_inf_epcrw), CC BY 4.0; changed: two series side by side" (quoted in every row of the file) | none yet (opt-in: only packages built with the energy tables (`--energy` or `[sources] energy`)) | as row 23 |
| 55 | ERA5-Land hourly wind (Copernicus Climate Change Service; row 3) | `energy/wind-shape.bin`, `wind-shape.json` (hourly wind of every federal state over the mean of the day) | as row 3 | as row 3 | none yet (opt-in: only packages built with the energy tables (`--energy` or `[sources] energy`)) | as row 3 |
| 56 | World Bank Commodity Price Data (The Pink Sheet); Eurostat ert_bil_eur_a; Ember, European wholesale electricity prices | `regions/austria/energy_prices.csv` (gas, coal, oil and German day-ahead price by year; read only with the hourly balance on) | CC BY 4.0 for all three (Ember: footer of the data page, read 2026-12-23; World Bank: dataset terms, not re-read); Ember takes the prices from ENTSO-E (flag 24) | proposed: "World Bank, Commodity Price Data (The Pink Sheet), CC BY 4.0; Eurostat (ert_bil_eur_a); Ember, European wholesale electricity price data, CC BY 4.0; changed: converted to EUR per MWh and averaged by year" | A (region table, in no package) | Ember verified, others stated only |
| 57 | DEHSt, Auktionierung, Jahresberichte 2015 to 2024 (Umweltbundesamt, Germany) | ten yearly mean auction prices of EU emission allowances in `regions/austria/power_balance.toml` | no dataset licence; single published figures with their source | "Deutsche Emissionshandelsstelle (DEHSt), Auktionierung, Jahresberichte 2015 to 2024" | A (region table, in no package) | verified (values read in the PDFs) |
| 58 | ENTSO-E Transparency Platform through Open Power System Data, Time series 2020-10-06 | averages fitted on it: load by hour and day type (`[load_shape]`) and the response of the neighbours' price (`[foreign_price_shape]`) in `regions/common/power_balance.toml`; fitted wind parameters in `regions/common/power.toml`; the series is not shipped | unclear, see flag 24 | proposed: "Fitted on data of the ENTSO-E Transparency Platform, Open Power System Data, Time series 2020-10-06" | all (region tables, read only with the hourly balance on) | OPEN |
| 59 | Eurostat: input-output table `naio_10_cp1700`, national and regional accounts, business surveys, structural business statistics, foreign affiliates, business demography, exchange rates; `env_wat_ind` and `nama_10_a64` of Germany | `economy/` of a package with the economic model (opt-in): `coefficients.csv`, `cells.csv`, `trade.csv`, `cycle.csv`, `residuals.csv`, `record.csv`; birth rates, employment elasticity and water weights in `regions/*/economy2.toml` | CC BY 4.0 (Eurostat copyright notice; Austrian, German and euro-area data only) | proposed: "Source: Eurostat, 2026; modified (regional split, estimates)" | opt-in, no package yet | verified (`docs/research/economy-data.md`) |
| 60 | Oesterreichische Nationalbank, ratios of annual accounts | `economy/firm_ratios.csv` (quartiles by section, mean of 2022 to 2024) | CC BY 4.0 (catalogue entry on data.gv.at) | proposed: "Source: Oesterreichische Nationalbank, CC BY 4.0; modified" | opt-in, no package yet | verified |
| 61 | European Commission, Ageing Report 2027, country fiches | `economy/trend.csv` (growth of potential output and population, Austria) | CC BY 4.0 (European Commission) | proposed: "(c) European Union, Ageing Report 2027, CC BY 4.0" | opt-in, no package yet | verified |
| 62 | Wikidata, GLEIF register of legal entities, US SEC (XBRL frames) | `economy/firms.csv` and `economy/world_companies.csv` (names, activity, state, revenue class; company names are trademarks of their owners, their future in the game is simulated) | CC0 1.0 (Wikidata, GLEIF), public domain (SEC) | none required; named with thanks | opt-in, no package yet | verified |
| 63 | Statistik Austria, workplaces by municipality (`OGDEXT_AEST_GEMTAB_1`) | `economy/unit_states.csv` (persons and workplaces of every unit by state) | CC BY 4.0 (Statistik Austria open data) | proposed: "Source: Statistik Austria, CC BY 4.0; modified" | opt-in, no package yet | verified |
| 64 | OpenStreetMap contributors through the Prebuilt Electricity Network for PyPSA-Eur v0.7 (Zenodo 10.5281/zenodo.18619025) | `regions/austria/grid_ties.csv` (thermal ratings of the 220 and 380 kV lines summed between states and to the neighbours) | ODbL 1.0, share-alike: a derived database under the ODbL, a file of its own | "(c) OpenStreetMap contributors, ODbL 1.0, https://www.openstreetmap.org/copyright" | release (`regions/`, outage model off) | verified (record page; MD5 sums of the files equal) |
| 65 | Statistik Austria, Energiebilanzen der Bundeslaender 1988-2025 (30 October 2026) | `regions/austria/outage_states.csv` (electricity by state: sectors, losses, generation, 2025) | no licence on the page; general terms allow use with the source named, open data CC BY 4.0 (as the national energy balance) | "Source: STATISTIK AUSTRIA, Energiebilanzen; changed: generation summed over plant classes" | release (`regions/`, outage model off) | terms as read for the national balance |
| 66 | Single published figures: E-Control outage statistics; BML and Umweltbundesamt, survey of water suppliers 2023; Reichl, Schmidthaler and Schneider (APOSTEL); CEPA for ACER 2018; Petermann et al. 2011 (TAB); BML and Umweltbundesamt, factsheet on sewage without electricity (reference year 2022); inquiry reports on 16 blackouts (`blackout-reports`) | `outage_water.csv`, `outage_sectors.csv`, `outage_services.csv` (region tables), `sewage_kept` and the restoration laws in `outage.toml` (own estimates from the curves); `outage_statistics.csv` and `outage_water_plants.csv`, `restoration_cases.csv` and `restoration_curves.csv` for tests and fits only, in the source tree (`sim/upstream-game/src/outage/testdata/`), in no release | no dataset licences; figures quoted with their source. To be cleared before the outage model is switched on in a release | the titles above, quoted in the files | release (`regions/`, model off); the test tables: none | values read in the documents, some from charts (marked in the files) |
| 67 | Applied Technology Council 1991, Seismic Vulnerability and Impact of Disruption of Lifelines in the Conterminous United States (ATC-25), published as FEMA 224 | two columns of table 6-2 (importance of electricity and water by sector) in `regions/common/economy2.toml` `[shocks]` | no licence stated; report made for the Federal Emergency Management Agency; single published values with their source | "Applied Technology Council, ATC-25 (FEMA 224), 1991" | all (region table, read only with the economic model on) | values read in the PDF; terms not found |
| 68 | Eurostat: producer prices `sts_inppd_q`, import prices `sts_inpi_q` (Germany), consumer prices `prc_hicp_midx`, `prc_hicp_inw`, labour cost index `lc_lci_r2_q` | `economy/prices.csv` (cost shares, weights, residuals of import prices) and the estimates in `[prices]` of `regions/common/economy2.toml` | CC BY 4.0 (Eurostat copyright notice) | "Source: Eurostat; modified" | opt-in packages; region table | read 2026-12-23 |
| 69 | Bolt and van Zanden 2024, Maddison Project Database 2023, doi:10.34894/INZBF2 | offline test; one calibrated interval with its source in `regions/common/economy2.toml` `[cycle]` | CC BY 4.0 | "Maddison Project Database, version 2023. Bolt, J. and van Zanden, J. L. (2024)" | none of the data ships | read 2026-12-23 |
| 70 | Eurostat: value added by federal state and section `nama_10r_3gva`, nights by state `tour_occ_nin2` | `economy/state_shocks.csv` (part of the growth of the states that their structure does not explain); nights only in the test | CC BY 4.0 (Eurostat copyright notice) | "Source: Eurostat; modified" | opt-in packages | read 2026-12-23 |
| 71 | Eurostat: water use of manufacturing by branch `env_wat_ind`, abstraction `env_wat_abs`, value added `nama_10_a64` | trends of the water per unit of output in `regions/common/economy2.toml` `[water]` | CC BY 4.0 (Eurostat copyright notice) | "Source: Eurostat; modified" | the trends only | read 2026-12-23 |
| 72 | Core data of Austrian public buyers under the BVergG 2018 (ANKÖ, ASFINAG, BBG, ÖBB, vemap, kerndaten.at), data.gv.at | `economy/builders.csv`: names of companies with two or more awards for civil engineering | CC BY 4.0 | "Datenquelle: data.gv.at, Kerndaten der öffentlichen Auftraggeber; bearbeitet" | opt-in packages; **open: legal check of real company names in a game** (as the named firms) | read 2026-12-23 |
| 73 | Eurostat Comext: exports of goods reported by Austria by partner and CPA product `DS-059366`; World Bank, World Development Indicators: GDP growth `NY.GDP.MKTP.KD.ZG`, list of countries | `economy/partner_growth.csv` (growth of groups of partners against the euro area), `economy/country_groups.csv` | CC BY 4.0 (Eurostat copyright notice: only data declared by Austria at eight digits are excluded, not used here); CC BY 4.0 (World Bank) | "Source: Eurostat; World Bank, World Development Indicators; own calculations" | opt-in packages | read 2026-12-23 |
| 74 | Eurostat: price indices `prc_hicp_aind`, national accounts `nama_10_gdp`, `nama_10_a64`, `nama_10_a64_e` (Austria); OeVGW, Abschlussbericht Benchmarking 2003/2004 and 2025; Benchmarking fuer Klaeranlagen, Oeffentlicher Bericht 2021; Technische Herausforderungen in der Siedlungswasserwirtschaft 2012; BMLUK, Investitionskostenerhebung 2026; OeVGW Benchmarking 2006; IRENA, Renewable Power Generation Costs in 2021; Ehgartner and Grabner 2003, diploma thesis, TU Graz | `regions/common/economy2.toml` `[water_costs]` and `[work_costs]`: estimates and single cited figures | CC BY 4.0 (Eurostat copyright notice); the reports have no open licence and are cited only, no table of them ships | "Source: Eurostat; own calculations" | estimates only | read 2026-12-23 |
| 75 | Eurostat: imports of the input-output table `naio_10_cp1700`, Comext imports of goods reported by Austria by partner and CPA product `DS-059366`, enterprises by size class `sbs_sc_ovw` | `economy/import_coefficients.csv`, `economy/partner_shares.csv` (shares of groups of partners in imports and exports by product), `economy/firm_sizes.csv` (number and share of turnover of the enterprises with 250 and more persons by product) | CC BY 4.0 (Eurostat copyright notice) | "Source: Eurostat; own calculations" | opt-in packages | read 2026-12-25 |
| 76 | Office for National Statistics: Annual Business Survey, UK non-financial business economy, sections A to S (release of 26 May 2026) | `shocks.stock_days_by_product` in `regions/common/economy2.toml` (days of turnover held as stocks by industry, 2015 to 2019); switched off | Open Government Licence v3.0 | "Contains public sector information licensed under the Open Government Licence v3.0. Source: Office for National Statistics; modified" | the values of the rule only | read 2026-12-25 |
| 77 | Graphenintegrations-Plattform (GIP), routing export of Austria (Intermodales Verkehrsreferenzsystem Oesterreich) | `transport/links.csv`, `transport/link_units.csv` (length, hours, tunnels and place of the main roads and railways between 59 nodes) | CC BY 4.0 (data.gv.at) | "Datenquelle: gip.gv.at, CC BY 4.0; modified" | packages with `transport/` | read 2026-12-25 |
| 78 | Eurostat: road freight `road_go_na_rl3g`, `road_go_na_ru3g`, `road_go_na_dctg`, railway freight `rail_go_grpgood`, `rail_go_intcmgn`, `rail_go_intgong`, `rail_go_trsorde`, `rail_go_total`; Comext `DS-045409`; regional accounts `nama_10r_2gdp` | `transport/flows.csv` (modelled tonnes between the nodes), shares of the places abroad in `regions/austria/transport.toml` | CC BY 4.0 (Eurostat copyright notice) | "Source: Eurostat; modified" | packages with `transport/`; the region table is in the repository | read 2026-12-25 |
| 79 | Statistik Austria: Gueterverkehr auf Oesterreichs Strassen 2024, Schienengueterverkehr 2024, Verkehrsstatistik 2023 | totals, tonnes by state, partner and country pair in `regions/austria/transport.toml`; `transport/flows.csv` | published single figures; general terms allow use with the source named and edits marked | "Source: STATISTIK AUSTRIA; edited" | packages with `transport/`; the region table is in the repository | read 2026-12-25 |
| 80 | EAWS micro regions of Austria (European Avalanche Warning Services, `gitlab.com/eaws/eaws-regions`) | `avalanche/regions.csv`, `avalanche/region_names.csv` (German names), `avalanche/region_cells.csv` (release terrain of a warning region by unit and band) | CC0 1.0 | none required; proposed: "Warning regions: EAWS" | opt-in packages, none yet | read 2026-12-25 |
| 81 | Austrian torrent and avalanche control service (WLV), avalanche catchments `WLV_EZG_LA`, state 2026-12-18 | `avalanche/paths.csv`, `avalanche/path_cells.csv` (name and release terrain of 8,527 mapped paths by unit, band and aspect), `avalanche/link_release.csv`; event cadastre `WLV_Ereignisse`: weights of the release law in `[release]` of `regions/austria/avalanche.toml` (fitted numbers) | INSPIRE field "noConditionsApply" (data.gv.at) | proposed: "Datenquelle: Forsttechnischer Dienst fuer Wildbach- und Lawinenverbauung; modified" | opt-in packages, none yet | **open**, flag 27 |
| 82 | Avalanche Warning Service of the Province of Tyrol, danger levels 1993 to 2011 (avalanche.report) | weights and limits of the law of the danger level in `regions/austria/avalanche.toml` (fitted numbers) | CC BY 4.0 (open data page) | "Avalanche Warning Service of the Province of Tyrol, CC BY 4.0; modified". Adapted versions must not look official | the region table is in the repository | read 2026-12-25 |
| 83 | Closures of the Danube: statistical yearbooks 2013 to 2019 of the Danube Commission; lists of closed sections of the Austrian shipping authority (DORIS), August 2020, September 2024 | `closures.flood_days_water` and `protection.water_years` in `regions/common/transport.toml` (single figures) | no licence stated; verdict: single facts used, **open** (flag 29) | "Source: Danube Commission; DORIS, Oberste Schifffahrtsbehoerde" | the parameters only | read 2026-12-25 |
| 84 | Events of debris flows and closed lines: Ereignisdokumentation 2013, 2017, 2019, 2023, 2024 of the Austrian torrent and avalanche control (BOKU, Federal Ministry); investigation report of the train accident of 17 June 2012 (Sicherheitsuntersuchungsstelle des Bundes); situation report of the State of Styria of 22 July 2012; press reports (vol.at, salzburg24.at, ORF, wetter.at) | `closures.debris_per_km`, `debris_days`, `flood_days_*` and `snow_days` in `regions/common/transport.toml` (dates and days of single closures) | no licence for reuse found; verdict: single facts used, **open** (flag 29) | "Sources: WLV/BMLUK; BOKU; SUB; Land Steiermark; press" | the parameters only | read 2026-12-25 |
| 85 | Statistik Austria, commuters 2024 by municipality (Abgestimmte Erwerbsstatistik): open data table OGDEXT_AEST_GEMTAB_1, and the ODS tables and sheets of statistik.at | trips of the market `work` in `regions/austria/passengers/pairs.csv`, added up to the nodes of the transport links and completed by a rule | CC BY 4.0 for the open data table; the sheets under the terms of the site, use with source; verdict: used, **open** (flag 30) for the sheets | "Source: Statistik Austria; modified" | the tables of the region are in the repository | read 2026-12-25 |
| 86 | "Österreich unterwegs 2013/2014", report and tables (Federal Ministry, bmimi.gv.at) | totals behind the trips in `regions/austria/passengers/pairs.csv`, occupants of a car in `regions/common/passengers.toml` | no licence stated; verdict: published figures used as facts, **open** (flag 30) | "Source: Österreich unterwegs 2013/2014, BMIMI" | sums only, no microdata | read 2026-12-25 |
| 87 | ASFINAG, monthly counts of the permanent counting stations | vehicles of the lines with `kind` = `count` in `regions/austria/passengers/links.csv` | no licence for reuse found; verdict: used as facts, **open** (flag 30) | "Source: ASFINAG" | means of a year by link | read 2026-12-25 |
| 88 | Eurostat: railway and road passenger tables, trains by network section 2020 (rail_tf_ns20_at), consumer prices, population, GDP per head | `regions/austria/passengers/links.csv`, `pairs.csv`, `history.csv` | CC BY 4.0 | "Source: Eurostat; modified" | the tables of the region are in the repository | read 2026-12-25 |
| 89 | ÖAMTC, mean fuel prices by year since 1970 | column `fuel` of `regions/austria/passengers/history.csv` (as an index of real prices) | no licence stated; verdict: used as facts, **open** (flag 30) | "Source: ÖAMTC" | the index only | read 2026-12-25 |
| 90 | ÖBB-Infrastruktur, annual and network condition reports 2025; ASFINAG annual report 2024; cost of maintenance of the states | need, value and starting condition of the lines, repair costs in `regions/common/passengers.toml` (single figures) | no licence stated; verdict: single facts used, **open** (flag 30) | "Sources: ÖBB-Infrastruktur, ASFINAG" | the parameters only | read 2026-12-25 |
| 91 | European Union Agency for Railways (ERA), common safety indicators 2006 to 2025 | broken and buckled rails for a km and season in `regions/common/passengers.toml` | terms not checked; verdict: counts used as facts, **open** (flag 30) | "Source: ERA" | the parameters only | read 2026-12-25 |

Sources in the table that carry no per-run or per-row evidence in the repository beyond a licence name are marked
"unverified (stated only)". The number of distinct shipped data sources is 47 (rows 52 to 58 belong to the opt-in hourly electricity balance,
rows 59 to 63, 67 to 79, 83 and 84 to the economic model, on by default since 2026-12-25 on packages with `economy/`, rows 64 to 66 to the opt-in outage model; they are not counted).

### Used offline only, not shipped

These feed fits, calibration, validation or the build and leave only derived numbers in the packages (or nothing).

| Source | Reason it is offline only |
|---|---|
| CMIP6 raw output (Pangeo `cmip6-pangeo`, `cmip6-pangeo-monthly`) | raw model output stays offline by project policy; only fitted coefficients ship (rows 5, 6) |
| EURO-CORDEX raw runs (`euro-cordex`, `euro-cordex-austria`, `euro-cordex-austria-r2`) | `SOURCE.txt`: "Offline pipeline only; the game ships the fitted pattern table" |
| ISIMIP3b (`isimip3b`, CC0) | group `unused`: the region uses `cmip6-pangeo`; not read |
| OpenStreetMap, Geofabrik Austria (`osm`, ODbL 1.0) | docs say road length per unit is "derived offline, not shipped"; the current packages nevertheless contain `landscape/quality/roads-units.csv` (flag 3) |
| GLHYMPS 2.0 (`glhymps`, CC BY 4.0) | `aquifer = "lithology-table"`, GLHYMPS rasters kept for comparison only; no `glhymps` file in the packages |
| Farinotti et al. 2019 ice thickness (CC BY-NC-SA 4.0) | not downloaded; thickness is computed in Rust at run start, for the country from the volume-area scaling of Chen and Ohmura 1990 and the profile of row 30a |
| Passenger travel study (`docs/research/mobility.md`), open licences: Eurostat passenger tables, ÖBB-Infrastruktur GeoNetz 2024 (CC BY 3.0 AT, "Datenquelle: OeBB-Infrastruktur AG"), Statistik Austria open data, GeoSphere Austria `klima-v2-1d` (CC BY 4.0), MeteoSwiss SMN and NIME (CC BY), DWD daily stations (GeoNutzV, CC BY 4.0), deutsche-bahn-data archive (piebro, CC BY 4.0), Fintraffic road stations and trains (CC BY 4.0, "Source: Fintraffic / digitraffic.fi, license CC 4.0 BY"), Finnish Meteorological Institute (CC BY 4.0, page not re-read) | prototype and fits only; no package holds anything of them yet. Fitted numbers taken over by `transport.toml` need these credits |
| Passenger travel study, terms unclear: OeBB punctuality and annual reports, Schienen-Control reports, passenger rights agency (apf), ASFINAG counts, "Oesterreich unterwegs" 2013/14, Kordonerhebung Wien, commuter sheets of Statistik Austria, OeAMTC prices, press reports of closed lines, Swiss actual data (opentransportdata.swiss terms: results may be published with the source; raw data only if kept current) | single facts and comparisons; **open**, flag 30 |
| Railway station places of trainline-eu/stations (ODbL) | join of the German record only; must not ship |
| ESDAC RUSLE2015 layers (JRC) | not used: terms forbid passing the data to third parties |
| GISCO LAU 2021 (`gisco-lau-2021`, "no commercial use") | group `unused`, not used (licence policy) |
| WGMS Fluctuations of Glaciers (`wgms`, open access with citation), WGMS PANGAEA balance (`wgms-pangaea`, CC BY 3.0), PANGAEA Rofental totalizers (CC BY 3.0), PANGAEA Vernagtbach and Hintereis radiation (CC BY 3.0) | validation and calibration of mass balance, precipitation gradient and albedo; not shipped (`snow-glacier.md`). The averages in `regions/austria/glacier_accumulation.csv` (WGMS winter balances, cited in its header) belong to an option that is off |
| eHYD water temperature, spring data, groundwater, suspended load (`ehyd`, CC BY 4.0) | validation and the fit of sediment ratings (`sediment_boundaries.csv` is a fitted table, committed as a region table, header cites eHYD CC BY 4.0, GKD CC BY 4.0) |
| WISA ecological status tables (`wisa-ecostatus` status tables, BMLUK) | status table "no licence stated, Impressum allows reprint except for commercial purposes": validation only; only the CC BY 4.0 geometry feeds the build |
| GeoSphere INSPIRE Geologic Units 1:200,000, NGP `stau.gpkg` for the sediment option | dolomite and impoundment tests, "not adopted" |
| Moorkataster 1911 and Moorschutzkatalog 1992 (`wetlands/moore-at`) | only `wetland_rasters.py mires`, "not in the builds" |
| GZUEV monitoring stations (`gzuev-stations`), BML Nitratbericht values | validation only, except three nitrate means quoted as boundary concentrations in `regions/austria/quality.toml` |
| Nitratbericht 2024 (BMEL and BMUV, Germany), appendix B | single station means quoted with their source as boundary concentrations in `regions/austria/quality.toml`; the report is not redistributed |
| River biology and chemistry of the provinces: Land Oberoesterreich (`ooe-biology`, `ooe-chemistry`) and Land Kaernten (`ktn-biology`), CC BY 4.0 (data.gv.at records) | validation only (`ecology_biology_obs.py`, `quality_obs_nitrate_ooe.py`); not shipped |
| H2O Fachdatenbank (Umweltbundesamt, GZUEV raw data with the biology) | not used: its terms allow reuse for non-commercial purposes only |
| Groundwater bodies of the plan of 2021 (Umweltbundesamt, `gwk-ngp`), CC BY 4.0 | validation only (`quality_groundwater_at.py`); not shipped |
| E-Control operating statistics (`e-control`) | "none stated; please reference E-Control; offline validation only" (`econtrol_national.py`: not shipped); `hydropower_national.csv` is model output, not E-Control data |
| Statistik Austria Energiebilanz folder (`statistik-austria-energiebilanz`) | the raw file is offline; the table `energy_history.csv` is row 33 |
| German and Czech water supply publications (`de-water-supply`, `cz-water-supply`) | "not stated; do not redistribute": cited figures only, nothing reads the folder |
| Economic research data of 2026-12-23 that the model does not read (`economy-pwt`, `economy-links`, `economy-esef`, OECD, FIGARO) | offline only; licences by source in `docs/research/economy-data.md`. FIGARO values of countries outside the EU, EFTA and the candidates, and the ESEF reports, must stay offline. The terms of the OECD ICIO tables 2026 are not settled (the dissemination guide is marked "Restricted Use" and names none): nothing derived from them ships, and the converted tables stay under `data/processed` (`pipeline/economy_icio.py`) |
| Eurostat env_wat_pop (`eurostat-env-wat-pop`) | quoted in `water_use.toml`, nothing reads the folder |
| Ember (`ember-yearly`), powerplantmatching (`ppm`) | group `unused`, cross-check only |
| Austrian nitrate report (`at-nitrat`), HYDE, LUH2, Wikidata, MODIS | quoted or not used |
| Landsat and Sentinel-2 scenes, ERA5-Land soil temperature, DWD soil data (`soil-temperature`, `satellite-albedo`) | validation and the albedo fit; only the derived `ice-albedo.csv` ships (row 31) |
| UTrack monthly files | deleted after extraction; only the aggregated links ship (row 16) |
| Raw eHYD, SPARTACUS, ERA5-Land, HYRAS files | the packages hold per-unit series only (the repository does not say whether per-unit aggregated series are "derived"; see flag 11) |
| Danger ratings of the services besides Tyrol per micro region (avalanche.report, `eaws-ratings`) | the open data page excludes them from its CC BY licence: **not to be shipped or used for a fit** |
| Highest danger levels and warning regions of the Alps (EnviDat 53, Techel et al. 2018, ODbL) | only the check of the danger level; use in a package would need the ODbL for the derived database (flag 28) |
| Event cadastre of the control service (`WLV_Ereignisse`), avalanches | the events do not ship; the fitted numbers of the release law do (row 81, flag 27) |
| SLF manual stations and fatal accidents (WSL Institute for Snow and Avalanche Research SLF, www.slf.ch, CC BY 4.0), snow avalanche data Davos (EnviDat 134, ODbL) | only the check of the release law (`docs/research/avalanche.md`, section 17); the daily means of 13 SLF stations in `docs/research/avalanche-bern/` are derived from the manual stations |
| SNOWGRID-CL (GeoSphere Austria, CC BY 4.0), snow water equivalent in January and February 1999 and 2019 | only the check of the snowfall (`docs/research/avalanche.md`, section 15) |
| Hazard zone plans of the control service (`WLV_GZP`) | only research so far; may enter the tables of phase 2 (flag 27) |
| Protection forest map, protected forests | not downloaded: the licence field is empty |

### Flags for a public release

1. Copernicus DEM GLO-90 (country package A, and the 5 km variant). The repository records a "free licence" with an
   attribution sentence, but says: "Commercial use is not stated on the pages read; the ESA licence and mission annex must
   be read before a release ships the derived terrain" (verification 12; also in `raw_sources.toml`, `country.md`,
   `dem_copernicus.py`). Minimal action: read the ESA/Copernicus DEM licence and the mission annex, then add the
   quoted DLR/Airbus attribution sentence to CREDITS.md; do not ship A before this is done.
2. HydroSHEDS family. No HydroSHEDS core data, HydroRIVERS or HydroBASINS are read by the pipeline (not in
   `raw_sources.toml`); only HydroLAKES points (CC BY 4.0, verified) enter O and A through `waterbodies.csv`. Verification
   records that the HydroSHEDS v1 licence (distribution only incorporated into Derivative Works) and the HydroRIVERS and
   HydroBASINS licence texts "not opened". Minimal action: keep HydroSHEDS products out of the packages; credit HydroLAKES
   as listed. The statement that no HydroSHEDS product is shipped rests on `raw_sources.toml` and the manifests, not on a
   file-by-file check of `waterbodies.csv`.
3. OpenStreetMap / ODbL 1.0 (O, G, A). The docs (`quality.md`, `region.toml`, `verification.md` 7.2) say road length per
   class and unit is derived offline and "not shipped". The exported packages nevertheless contain
   `landscape/quality/roads-units.csv` (24 rows for O, 39 for G, 1217 for A): `landscape_export.rs` copies `loads/roads-units.csv`
   whenever it exists (lines 363-368). Verification 7.2 states the aggregate case is "not found" in the OSMF guidelines and
   a legal reading is needed. Minimal action: either remove `roads-units.csv` from the release packages (exclude it in the
   exporter or delete it before packing) or obtain a legal reading and add "Contains data (c) OpenStreetMap contributors,
   ODbL 1.0" with the share-alike consequences. Until then treat the packages as blocked for public release.
4. INVEKOS (O, G, A). CC BY 4.0 / CC-BY-AT 4.0 from three secondary quotations; data.gv.at and the INSPIRE geoportal were
   not reachable (verification 3, 7.2). Only per-unit crop class areas ship. Minimal action: read the AMA licence on
   data.gv.at and keep the attribution "Datenquelle: Agrarmarkt Austria".
5. WISA / ecological status (O, G, A). The status tables of the BMLUK carry no licence and the Impressum allows reprint
   "ausser zu kommerziellen Zwecken"; the repository keeps them "validation only, not shipped". The CC BY 4.0 geometry and
   pressure layers (NGP 2021) are shipped as `ecology/barriers.csv` and `reaches.csv`. The commercial licence of the
   status table is unclear; the status of the pressure layers is "stated only". Minimal action: confirm that no
   status-table value enters the packages (the repository says only geometry feeds the build; this was not checked file
   by file) and verify the CC BY 4.0 statement for the NGP layers on data.gv.at.
6. Bayern GENESIS and Heft 451 (A). GENESIS 12411-002 is CC BY 4.0 by the Impressum (quoted). Heft 451 carries no licence in
   the volume ("Alle Rechte vorbehalten" on the library page) and `SOURCE.txt` says to ask the Landesamt before the extracted
   table is redistributed. Shipped: only values aggregated per unit in the demand tables; `population_abroad.toml` holds
   source strings, not the census rows, but the census values enter the per-unit demand history. Minimal action: ask the
   Landesamt, or drop the 1950 and 1987 census rows of Heft 451 (replace by the Kreis proxy) before shipping A.
7. GHSL (O, G, A). GHS-POP and GHS-BUILT-S R2023A: reuse authorised with acknowledgement (Decision 2011/833/EU), verified
   2026-11-24. Minimal action: add the acknowledgement and citation; no restriction found.
8. GeoNames (A). CC BY 4.0, verified. Minimal action: credit GeoNames; names appear in the game map.
9. CORDEX and CMIP5 acknowledgement (O, G, A). Verification 7.4 lists the acknowledgement as "open": the CORDEX
   acknowledgement sentence (WCRP-WGRC/WGCM, the modelling groups, ESGF) and a table of the groups, and the CMIP5 sentence,
   must go into the credits; the exact sentences are not in the repository. Per-run "unrestricted" status rests only on the
   CDS list; the centres' own statements were not retrieved. The CDS licence was not accepted (legal act of the user).
   Minimal action: copy the sentences and the table from the CORDEX terms of use (2 May 2013) and the PCMDI CMIP5 terms.
   For CMIP6: the WCRP table lists CC BY 4.0 for every model checked, but the archived stores still carry the older CC BY-SA
   and CC BY-NC-SA text for some centres (GFDL, MRI, NCC, CSIRO, IPSL). `climate-game.md` (line 215) says the Ybbs package
   is "for development, not for distribution" because of that. Minimal action: re-read the CMIP6 table entry for each of
   the 15 models, credit the models, and confirm the status of the `climate-game.md` note (its status after verification 7.2
   is not stated in the repository).
10. eHYD, GKD Bayern, SPARTACUS, HYRAS, GeoSphere geology and station data (all packages). CC BY 4.0, but only SPARTACUS
    and HYRAS have a licence statement in the repository from the provider (docstring, file attribute); eHYD, GKD, the
    geological map and the station data are "stated only". The provider attribution wording is not in the repository.
    Minimal action: read the data.gv.at / provider licence pages and fill in the wording.
11. ERA5-Land (all packages). Copernicus licence; attribution sentence "Contains modified Copernicus Climate Change Service
    information" is quoted from the CDS page, but the CC-BY version is "not stated" there. The CDS licence for
    `reanalysis-era5-land-timeseries` must be accepted by the account holder once (docs). Minimal action: add the sentence
    with the year; confirm the licence text.
12. Global Dam Watch (O, A). CC BY 4.0, but the provider asks not to redistribute the data "in whole in the original
    format elsewhere" (`raw_sources.toml`: "not to be redistributed whole"). The documentation text is the pre-release delta
    version. Shipped: a filtered, reduced `waterbodies.csv` (selected reservoirs, derived columns). Minimal action: keep the
    package from containing the original GDW attribute table whole; credit Lehner et al. 2024.
13. E-Control (none shipped). "None stated; please reference E-Control"; offline validation only. No flag unless a table
    from E-Control is added to a package.
14. CZSO, CUZK (A). CC BY 4.0; CZSO requires derived data to be marked as such; the CUZK page was not opened (conditions
    from search results). Minimal action: add "derived data" to the credit line; open the CUZK conditions.
15. BKG VG250 (A). dl-de/by-2-0, verified on the product page: credit "(c) BKG (2026) dl-de/by-2-0" with the list of data
    sources. The list of data sources is not in the repository: not confirmed in the repository. Minimal action: copy the
    BKG attribution block from the product page. Note: the BKG credit string also needs a "changed" note because values are
    aggregated (not confirmed in the repository whether dl-de/by-2-0 requires it).
16. Natural Earth (all packages, and the drawing of Europe). Public domain; no attribution required; the string is already in `borders.json`.
17. Newspaper pictures (assets of the game, all packages). `frontend/assets/news/CREDITS.md` lists CC BY-SA 2.0, 2.0 FR,
    3.0 and 4.0 pictures (chernobyl, world_wide_web, copernicus, zwentendorf, hainburg, iron_curtain, danube_convention, wfd,
    flood_2002) next to CC BY 2.0 (financial_crisis, smos). Share-alike applies to the pictures only (each as
    distributed, with its credit line), not to the game code or data; whether a resized copy ("scaled to at most 640 x 480
    px") counts as an adaptation that must stay under the same licence: not confirmed in the repository. Minimal action:
    ship the Attribution column of the table in CREDITS.md and keep the licence name and link per picture.
18. SoilGrids 2.0 and BEV ALS (O, G, T, A). Both are shipped (K per unit; terrain) and both are claimed CC BY 4.0 in
    docstrings or tables, but neither is in `raw_sources.toml` and neither has a verification entry. Minimal action: verify
    the licences on the provider pages, add them to `raw_sources.toml`, and fill the attribution wording.
19. Wikipedia-derived facts in region tables (A, and the site tables of O and G). `industry_history.csv`,
    `site_history.toml`, `supply.toml` and `world_events.toml` cite Wikipedia and German Wikipedia pages as sources of
    years and facts. `hydropower.md` records that Wikipedia-only values were removed from `hydropower.csv` because of
    share-alike, but the same removal for the other tables is not recorded. Minimal action: decide whether the row-level
    sources need a CC BY-SA credit, or replace Wikipedia-only rows with primary sources.
20. Land Oberoesterreich lake data (`reservoirs.csv`, O and A) and operator-page facts (`hydropower.csv`,
    `hydropower_schemes.csv`, A): no licence stated in the repository. Minimal action: confirm that individual facts
    (area, volume, year, capacity) may be reused, or drop the rows that have no open source.
21. GDP and energy tables (A): AMECO (EC reuse wording not in the repository) and Statistik Austria Energiebilanzen
    (CC BY 4.0, attribution quoted in every row). Minimal action: add the quoted credit line; check the AMECO terms.
22. Combined derived tables. CC BY 4.0 attribution applies to adapted data as well; the packages contain per-unit
    aggregates of about 40 sources. The repository nowhere states which licence the packages as a whole may carry; this
    draft does not choose one. The share-alike candidates found are the OSM roads table (flag 3), the CMIP6 stores' old
    CC BY-SA attributes (flag 9) and the Wikipedia-derived tables (flag 19); the non-commercial candidates found
    (PRIMAP-hist v2.7+, RCMIP v5.1.0, Farinotti, GISCO LAU) are recorded as not used.

Resolved 2026-12-21: OeROK-Regionalprognosen 2021 (flag 23, row 51). The OEROK terms require written consent for
reproduction, adaptation, distribution and exploitation beyond copyright limits; the OEROK consent has been obtained
(user confirmation, 2026-12-21), so the district shares remain in `regions/austria/population_projection.csv` and no
fallback removal is needed. Keep the written consent with the release records.

24. ENTSO-E data behind the hourly electricity balance (region tables; off by default). **Open, not decided.** The load and
    price shapes of `regions/common/power_balance.toml` and the wind parameters of `power.toml` are fitted on hourly series of the
    ENTSO-E Transparency Platform (through Open Power System Data, whose page of the package 2020-10-06 states no licence for them), and
    Ember's price means (row 56) come from the same platform. Only averages and fitted numbers are in the repository. Minimal
    action: read the terms of the Transparency Platform and decide whether these averages may ship.
25. Wind turbines of OpenStreetMap (opt-in packages). `energy/units-energy.csv` is a derived database under the ODbL: it must be offered
    under the ODbL with the attribution when a package with it is published. The PV column of the same file (CC BY 4.0) comes under
    the same licence. Minimal action: name the licence of this file in the release and decide together with flag 3.
26. Names of real companies with simulated futures (A, with the economic model, which is on by default since 2026-12-25; rows 59 to 63, 72). Open: a
    legal check is needed before a release, because the simulation can let a real company fail. The interface must label
    the future as simulated and give no invented reason. Fallback: `firms.names = "generated"` in
    `regions/common/economy2.toml`.
27. Data of the torrent and avalanche control service (row 81: mapped paths and, in the fitted release law, the event cadastre; the hazard zones once they are used). **Open.** The records on
    data.gv.at say "no conditions apply"; nothing was asked. The user decided on 2026-12-25 to use the data now and to settle the licences at the end of the
    project. Minimal action: ask the control service for a confirmation and the wording of the credit. Fallback: leave out the path tables and the
    table `[release]`; the model runs on the release terrain from the terrain model.
28. EnviDat 53 (ODbL). **Open only if it is ever shipped.** Nothing derived from it is in a package or a region table.
29. Closures of transport links (rows 83 and 84; B). Parameters rest on single facts from reports, official lists and press pages without a stated licence. The project
    owner decided on 2026-12-25 to use such sources now and to clear their terms before a release. Fallback: the values stay as estimates without the named source.

30. Passenger travel (rows 85 to 87 and 89 to 91, and the study in the table "Used offline only"). Several sources state no licence for reuse; single facts are used in the research page. The owner decided on
    2026-12-25 to use such sources now and to clear their terms before a release. Sources that exclude automated use (OTS, ORF, vol.at) are not used.
    Fallback: Eurostat and Statistik Austria totals, and the fitted values of the openly licensed records; without the counts every road takes the load of the rule.

### Unresolved shipped-or-offline decisions

- OSM road lengths: docs say offline and not shipped, but the exported packages contain `roads-units.csv` (flag 3).
- WISA status table: docs say "validation only"; not confirmed in the repository whether any `ecology/reaches.csv` column
  is derived from it (the module page lists only the pressure layers and geometry).
- HydroSHEDS products: no use found; not confirmed in the repository by a file-by-file inspection of `waterbodies.csv`.
- GDW: shipped as a filtered table; whether this counts as "in whole" is not confirmed in the repository.
- Hydropower `plants.csv` in G: the G manifest has a hydropower input only through the shared region tables; whether G
  carries a plants table was not confirmed (the folder listing of G shows no `waterbodies` or hydropower folder).
