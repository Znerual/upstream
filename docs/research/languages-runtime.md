# Research: languages, licences, runtime cost and Rust feasibility for a climate/hydrology game backend

Date of research: 2026-11-23. Tags: [V] = stated in the cited source (or read directly from it), [I] = my inference or derivation (arithmetic, background knowledge, or extrapolation). Where I could not read a primary source, the row says "unverified".

## 0. Bottom line (read this first)

1. **No full ESM land model (CLM5, JULES, ORCHIDEE, E3SM/ELM) fits a 5-20 minute global 1-degree year on a desktop.** CLM5 BGC-crop cost is hours per simulated year on tens of cores [I]. A reduced regional run (one country, 0.25 degree, 8-12 cores) is borderline feasible for CLM5 and comfortable for lighter models [I].
2. **ML atmosphere emulators are fast enough** (ACE2 about 1 min per simulated year on an H100 [V]; SpeedyWeather T63 about 4-10 s per year on one CPU core [V]). But **none of them takes land cover, vegetation or irrigation as input.** ACE2 takes only land/ocean/sea-ice fractions and orography [V]; NeuralGCM treats land with a learned embedding and the authors say land coupling needs reformulation [V]. They can show effects of CO2 and SST, not of player land-use decisions.
3. **Licensing blocks embedding of JULES** (non-commercial research use, registered access [V]); GPL/AGPL models (PCR-GLOBWB 2, CWatM, LPJmL) constrain distribution if linked into a closed game, but a separate process is a safer boundary [I].
4. **Rust is viable for the game, the orchestration and a self-written reduced hydrology/land layer**; it is not viable for porting any big Fortran ESM. There is no mature Rust land-surface or hydrology model [V, search-based].
5. **Recommended architecture**: a Rust game process (Bevy or Godot+gdext) plus separate sidecar worker processes for the heavy models, exchanging NetCDF/Zarr/flat binary files. Precompute offline everything that does not depend on player decisions (details in section 6).

## 1. Model table: language, build, dependencies, licence

| Model | Language / build / dependencies | Licence | Embeddable in a game? |
|---|---|---|---|
| CESM/CTSM (CLM5) | Fortran; repo carries CIME, CESM_share and ccs_config as submodules [V: https://github.com/ESCOMP/CTSM]. MPI, NetCDF, ESMF are the usual CIME stack [I]. | UCAR permissive licence: permission to use, copy, modify, distribute, sublicense and sell, with notice and no-endorsement clauses [V: https://raw.githubusercontent.com/ESCOMP/CTSM/master/LICENSE] | Licence yes. Practically no: CIME is an HPC case-management system [I]. |
| JULES | Fortran [I]; code on GitHub MetOffice/jules from v8.0, repo was private to registered users [V: https://metoffice.github.io/jules/vn8.1/release_notes/JULES8-0.html, https://jules-lsm.github.io/access_req/JULES_access.html] | "Freely available to any researcher for non-commercial use" under JULES Terms and Conditions; Fair Use and Publication Policy also applies [V: https://catalogue.ceda.ac.uk/uuid/1f2d8d035fde4c24b5aec8b1a093ec66/ and Met Office JULES page, via search results]. I could not read the licence PDF (https://github.com/jules-lsm/jules-lsm.github.io/blob/master/access_req/JULES_Licence.pdf), so redistribution wording is **unverified**. Access page says new requests were suspended and the repo would go public with vn8.2 [V]. | **No (do not assume).** Non-commercial wording makes redistribution inside a distributed game unsafe; ask the Met Office [I]. |
| Noah-MP (v5.x refactored) | Modern Fortran rewrite, released March 2023; all future development only in v5 [V: https://raw.githubusercontent.com/NCAR/noahmp/master/README.md]. Coupled with HRLDAS, LIS, MPAS, ERF [V]. Core is a column model driven by a host, so it is easy to wrap [I]. | UCAR terms: non-exclusive royalty-free licence to use, create derivatives, publish, distribute, transfer, modify [V: https://raw.githubusercontent.com/NCAR/noahmp/master/LICENSE.txt, beginning of file only read]. | Licence looks permissive; read the rest of the text before shipping [I]. |
| ORCHIDEE | Fortran; two compile methods, one via fcm; XIOS used for output by default in v6, offline IOIPSL output possible [V: https://forge.ipsl.fr/igcmg_doc/wiki/Doc/Models/ORCHIDEE via search results] | CeCILL (French free-software licence, GPL-compatible family) [V: https://forge.ipsl.fr/orchidee/export/5712/tags/ORCHIDEE_1_9_6/ORCHIDEE/ORCHIDEE_CeCILL.LIC] | Copyleft; run as separate process [I]. |
| LPJmL | C; MPI optional, json-c required, NetCDF and udunits optional [V: https://raw.githubusercontent.com/PIK-LPJmL/LPJmL/master/README.md] | AGPL-3.0 [V, same URL] | AGPL: do not link into a distributed closed binary; separate process still carries source-offer duties for the modified model [I]. |
| ICON | Fortran/C with MPI [I]. | BSD-3-Clause since 31 Jan 2024, commercial use allowed [V: https://www.empa.ch/web/s604/icon-weather-climate-model, https://www.meteoswiss.admin.ch/about-us/media/press-releases/2024/milestone-in-climate-and-weather-research.html, via search] | Licence fine; model is an HPC atmosphere model, not a desktop candidate [I]. |
| E3SM / ELM | Fortran; ELM descends from CLM [I]. | 3-clause BSD with some separable pieces under other terms [V: https://raw.githubusercontent.com/E3SM-Project/E3SM/master/LICENSE] | Same HPC build issues as CESM [I]. |
| MODFLOW 6 | Fortran; builds as a standalone executable and a shared library with the BMI/`libmf6` interface [I]. | Public domain in the US (USGS material) with some notices [V: https://raw.githubusercontent.com/MODFLOW-ORG/modflow6/develop/LICENSE.md] | Yes: freely redistributable; call as a subprocess or via libmf6 [I]. |
| PCR-GLOBWB 2 | Python with PCRaster, NumPy, netCDF4, GDAL; 5 arcmin parallelised by 53 basin groups as separate processes [V: https://gmd.copernicus.org/articles/11/2429/2018/] | GPL-3.0 [V: https://raw.githubusercontent.com/UU-Hydro/PCR-GLOBWB_model/master/LICENSE] | GPL; keep as separate process/data pipeline [I]. |
| CWatM | C++ and Python [V: https://csdms.colorado.edu/wiki/Model:CWatM] | GPL-3.0 [V: https://raw.githubusercontent.com/iiasa/CWatM/master/LICENSE] | As PCR-GLOBWB. |
| WaterGAP 2.2e | Fortran [I]; 0.5 degree daily [V: https://gmd.copernicus.org/articles/17/8817/2024/gmd-17-8817-2024.pdf via search] | LGPL v3.0 per the ISIMIP listing only [V: https://www.isimip.org/impactmodels/details/313]; single source, no licence file seen | LGPL allows dynamic linking [I]; but it is a monthly/daily 0.5 degree global model, fine as precomputed data. |
| VIC | C [V: GitHub language field, https://github.com/UW-Hydro/VIC] | MIT [V: same] | Yes, licence-wise; C code is easy to FFI or port [I]. |
| mHM | Fortran [V: GitHub language field, https://github.com/mhm-ufz/mHM]; licence shown as "other/NOASSERTION" by GitHub, I recall LGPL-3 [I, unverified]. | unverified | Check licence file before use. |
| LISFLOOD | Python (OS) [V: GitHub language field, https://github.com/ec-jrc/lisflood-code] | EUPL-1.2 [V: https://raw.githubusercontent.com/ec-jrc/lisflood-code/master/LICENSE] | Copyleft, compatible list includes GPL/LGPL [I]. |
| CaMa-Flood | Fortran [V: https://github.com/global-hydrodynamics/CaMa-Flood_v4] | Apache-2.0 [V: https://raw.githubusercontent.com/global-hydrodynamics/CaMa-Flood_v4/master/LICENSE] | Yes, licence-wise; river routing is a good port candidate [I]. |
| mizuRoute | Fortran [V: https://github.com/ESCOMP/mizuRoute] | Apache-2.0 [V: GitHub licence API for ESCOMP/mizuRoute] | Yes, licence-wise; good port candidate [I]. |
| DynQual | Python (UU-Hydro/DYNQUAL) [V: GitHub search result]; paper: daily water temperature, TDS, BOD, faecal coliform [V: https://gmd.copernicus.org/articles/16/4481/2023/]; code on Zenodo 10.5281/zenodo.7932317 [V] | **Not found** in repo via API (unverified) | Need licence check; relevant to drinking-water quality [I]. |
| SpeedyWeather.jl | Julia; NetCDF output; Enzyme and Reactant integration; GPU via CUDA/AMD/Metal [V: https://github.com/SpeedyWeather/SpeedyWeather.jl] | EUPL-1.2 [V, same URL] | Needs a Julia runtime sidecar [I]. |
| NeuralGCM | Python/JAX with Haiku and Gin [V: https://neuralgcm.readthedocs.io/en/latest/, https://github.com/neuralgcm/neuralgcm] | Code Apache-2.0; weights CC BY-SA 4.0 [V: https://github.com/neuralgcm/neuralgcm] | Share-alike on weights/derived weights; fine for a hobby project [I]. |
| ACE2 (Ai2) | Python `fme` package (pip) [V: https://github.com/ai2cm/ace] | Code Apache-2.0 [V: https://raw.githubusercontent.com/ai2cm/ace/main/LICENSE]; weights licence **unverified** | Sidecar [I]. |
| GraphCast / GenCast | Python/JAX; TPU recommended, non-Mini models need H100-class GPU VRAM, Mini models run on a P100 [V: https://github.com/google-deepmind/graphcast] | Code and notebooks Apache-2.0, "all other materials" CC BY 4.0; weights licence not stated on the page [V]. I remember non-commercial terms for GraphCast weights in older releases [I, unverified]. | Weather-only, 0.25 degree; not suitable (see section 3) [I]. |
| Aurora | Python/PyTorch [I] | Code MIT [V: https://raw.githubusercontent.com/microsoft/aurora/main/LICENSE.txt]; Hugging Face page lists MIT [V: https://huggingface.co/microsoft/aurora] | Weather/air-quality foundation model, not a climate model [I]. |
| FaIR | Python [V: GitHub language field, https://github.com/OMS-NetZero/FAIR] | Apache-2.0 [V: https://raw.githubusercontent.com/OMS-NetZero/FAIR/master/LICENSE] | Yes: a reduced-complexity model (emissions to global temperature) is cheap and reimplementable in Rust [I]. |

## 2. Runtime cost

### 2.1 Numbers found

**CTSM/CLM5 (land only)**
- Wall time of the land component at f09 (about 1 degree), 600 tasks, 1850 cold start (clm4_5_3_r149, Nov 2015): CLM4CN 0.328 s per model day; CLM5 default (BGC-CROP with glc_mec) 4.002 s per model day, ratio 12.2 [V: https://github.com/ESCOMP/CTSM/wiki/Performance-Notes]. The page does not state the machine.
- My derivation from that: about 59 simulated years per day, about 1460 s wall per year on 600 cores, about 240 core-hours per simulated year (LND only) [I, my arithmetic].
- Forum report for I2000Clm50SpGs (DATM, MOSART, stub components, resolution not clearly stated): about 1.7 simulated years per day on 32 CPUs, 3.2 on 64, 6.3 on 128, about 10 on 512 [V as a search-reported user post, not primary: https://bb.cgd.ucar.edu/cesm/threads/running-speed-difference-between-spinup-and-hist.12036 via search].
- Land-use file I/O can dominate: a regional transient historical run with a large land-use file took about 5 model-minutes per model day vs 1 for spin-up on 416 processes [V, same search result set; forum thread, secondary].
- NWP configuration is about 10 times faster than BGC-crop [V: https://docs.google.com/document/d/1vWLLFCkPlahJtne6tlyzGCROLIXGWpq9vvk-WcEcISU/export?format=pdf, via search].
- I found no 0.25 degree throughput numbers for CTSM in primary sources. Single-point/regional runs are supported by CTSM [V: https://escomp.github.io/CTSM/users_guide/index.html, table of contents].

**JULES**: no run-time figures found (global runs documented on JASMIN with a 35-year spin-up in one Reading suite) [V: https://research.reading.ac.uk/landsurfaceprocesses/?p=1144 via search]. Timestep typically 30 or 60 min [V: https://jules-lsm.github.io/vn6.1/namelists/timesteps.nml.html]. Cost is of the same order as CLM-SP, since both are column models [I].

**Noah-MP**: no run-time numbers found. It is a column-physics LSM designed to be cheap inside WRF/NWM [I].

**SpeedyWeather.jl** (official benchmark page; PrimitiveWetModel, 8 layers, simulated years per day) [V: https://speedyweather.github.io/SpeedyWeatherDocumentation/dev/benchmarks]:

| Hardware | T32 | T64 | T128 |
|---|---|---|---|
| Apple M3, 1 thread | 1308 | 152 | 14 |
| AMD EPYC 9554, 1 thread | 796 | 100 | 11 |
| H100 (CUDA) | 8349 | 3354 | 423 |
| H100 via Reactant | 33951 | 11068 | 2383 |

Resolution labels are T32/T64 on the page, not T31/T63. Float32 vs Float64 differ by only 5-20 percent on CPUs [V]. README claims "5-50x faster" on GPU, T512 10 days in about 4 min on one Nvidia GPU [V: https://github.com/SpeedyWeather/SpeedyWeather.jl]. So a T64 year costs about 4-6 s on one modern CPU core [I, arithmetic]. No consumer-GPU numbers found; an RTX 4090 should fall between the CPU and H100 columns [I].

**ACE2**: about 1,500 simulated years per day on one H100-80GB; 1° grid, 8 layers, 6-hourly, about 450 M parameters; trained 4.5 days on 8 H100 [V: https://arxiv.org/html/2411.11268]. Ai2: 2200 years in 33 hours on one H100 [V: https://allenai.org/blog/new-applications-of-ace2]. A year takes about 58 s on an H100 [I]. Weights of 450 M parameters are about 1.8 GB in fp32 [I], so VRAM is not the constraint on 8-24 GB cards; throughput on an RTX 4070/4090 is probably several times lower than an H100 (my guess: 3-8x), giving 1-8 min per year [I, unverified]. One search snippet gave about 800 years per day on an A100 [V as search-reported: https://arxiv.org/pdf/2610.09770, not read by me].

**NeuralGCM**: one-TPU-v4-core speeds: 2.8° 350,000 simulated days/day, 1.4° ensemble 69,000, 0.7° 7,300 [V: paper resource table, as reported via search of https://arxiv.org/pdf/2311.07222]; per-year equivalents about 960, 190, 20 [I]. Text of the paper: "NeuralGCM-1.4° simulates 70 000 simulation days in 24 hours using a single TPU" [V: https://arxiv.org/html/2311.07222]. No GPU benchmark found; AMD published a tutorial for running it on Instinct GPUs [V: https://rocm.blogs.amd.com/artificial-intelligence/neuralgcm-inference/README.html]. JAX on CUDA works in principle [I]. Consumer-GPU speed and VRAM: unverified.

**GraphCast/GenCast**: non-Mini models need H100-class VRAM; Mini models run on a P100 [V: https://github.com/google-deepmind/graphcast]. They are medium-range weather models, not stable climate emulators [I].

**MODFLOW 6**: I found no published wall-clock figures for a regional model. Release notes contain a "Run-Time Comparison" section I could not read [https://water.usgs.gov/water-resources/software/MODFLOW-6/release_6.5.0.pdf]. From experience a 10^5-10^6 cell regional model on monthly stress periods takes seconds to minutes on one core [I, unverified]. Treat as cheap; the groundwater model is not the bottleneck.

**PCR-GLOBWB 2** (5 arcmin, Cartesius): at least 36 h serial for a global year; about 1 h wall per year with travel-time routing and 53 parallel processes; about 6 h with kinematic wave; 30 arcmin version about 1 h per year unparallelised [V: https://gmd.copernicus.org/articles/11/2429/2018/]. CWatM: no run-time figures found [V: CSDMS page blank].

### 2.2 Does one simulated year fit in 5-20 min on the desktop?

Assume 12 cores, 32 GB, one consumer GPU. All estimates [I] unless stated.

**(a) Whole world, about 1 degree**

| Component | Verdict |
|---|---|
| CLM5 BGC-crop / JULES full | **No.** About 15,000 land cells and about 240 core-h per year (derived above) means about 20 h on 12 cores, unless the 2015 machine was far slower than a desktop core. Even a 10x cheaper NWP/SP configuration gives about 2 h. |
| SpeedyWeather T64, CPU | **Yes** (seconds to a minute) but it only has simple land. |
| ACE2 on consumer GPU | **Probably yes** (1-8 min), not measured. |
| NeuralGCM 1.4° | **Uncertain**: about 190 years/day on a TPU core corresponds to about 8 min/year there; consumer GPU speed unknown. |
| Simplified global hydrology (bucket model + routing, Rust) | **Yes**. |
| PCR-GLOBWB 2 at 5 arcmin | **No** (hours even on a cluster); 30 arcmin possible (about 1 h/yr unparallelised in 2018) but still beyond 20 min without parallel runs; precompute offline. |

**(b) A country/basin at 0.1-0.25 degree**

My arithmetic: 240 core-h / about 15,000 cells is about 58 core-seconds per cell-year for CLM5 BGC-crop on the 2015 benchmark.
- Austria (about 84,000 km2): about 150 cells at 0.25°, about 950 cells at 0.1°. CLM5 BGC-crop: about 2.4 core-h (about 12 min on 12 cores) at 0.25°, about 15 core-h (about 75 min) at 0.1°.
- Germany (about 357,000 km2): about 640 cells at 0.25°, about 3,600 at 0.1°: about 10 core-h (50 min) and about 58 core-h (5 h).
- Therefore: **0.25° for a small/medium country: feasible with a trimmed CLM/Noah-MP/JULES-class column model; 0.1° or large countries: only with a lighter model** (VIC, mHM, a Rust bucket model) or an SP/NWP-style configuration. Forcing and I/O add overhead, and CLM's land-use file I/O can dominate [V as above].
- Missing from these numbers: spin-up. CLM5 BGC needs long spin-up (centuries of model time) before use [I, widely known]; the game must ship a spun-up restart state for each country.
- MODFLOW 6 for the national aquifer: not a bottleneck [I].

## 3. Can ML emulators take land-use or vegetation inputs?

| Emulator | Land treatment | Inputs relevant to the player | Source |
|---|---|---|---|
| ACE2 | Prognostic: surface pressure, land and sea-ice surface temperature, 2 m T and humidity, 10 m winds, 3D T/q/wind on 8 layers; **soil moisture and snow not mentioned** | Forcings: SST, global-mean CO2 (spatially uniform), top-of-atmosphere solar, **land, ocean and sea-ice fractions**, orography. **No vegetation or land-use input.** | [V: https://arxiv.org/html/2411.11268 (first 100k characters read)] |
| ACE2-SOM | Slab ocean interactive; trained on 1x/2x/4x CO2 equilibrium runs; reproduced warming pattern for a 3x CO2 climate not seen in training | CO2 | [V: webinar slides https://ruiapostolo.github.io/webinar_slides/2025-04-22_Oliver_Watt-Meyer.pdf, via search summary] |
| NeuralGCM | Land via separate surface-embedding networks (constant learned embedding for land in 1.4° and 0.7°; small networks of lowest-level T and q in 2.8° and 1.4° ensemble) | SST and sea-ice concentration (prescribed). Static: land-sea mask, orography, learned location embedding. **No CO2/aerosol input found; authors say coupling land and adding greenhouse gases/aerosols "would require reformulation".** | [V: https://arxiv.org/html/2311.07222] |
| GraphCast, GenCast, Aurora | Weather forecasters with static fields (land-sea mask, orography) | Initial conditions only | [I; the GraphCast README describes the weather models: https://github.com/google-deepmind/graphcast] |

Conclusions:
- Atmospheric emulators **cannot** convert "deforest this region" or "build irrigation here" into a different atmosphere. Land fraction, a binary-ish mask, is the only land variable [V for ACE2]. You could in principle change land fraction (nonsense for forests) but the model was never trained on land-cover-varying data [I].
- They **can** carry global forcing: CO2 (ACE2 family), SST patterns (both) [V]. Aerosols are not an input in either [V for NeuralGCM statement; I for ACE2 by omission].
- Land-use effects have to come from a land/hydrology layer you run yourself, or from statistical emulators of land-cover response such as TIMBER, a statistical emulator of the biogeophysical temperature response to tree-cover change [V: https://gmd.copernicus.org/articles/16/4283/2023/], and LPJ-GUESS forest-carbon emulators [V: https://gmd.copernicus.org/articles/18/4317/2025/].
- Design implication [I]: use the atmosphere emulator only for large-scale climate variability (ENSO-like, seasonal weather generation) conditioned on CO2/SST; let your land+hydrology layer take land use and feed back via simple parameterised terms (local temperature/evapotranspiration offsets, recycling) that are explicitly labelled as game abstractions.

## 4. Rust feasibility

### 4.1 Crates (version, last update, all from crates.io API on 2026-11-23) [V: https://crates.io/api/v1/crates/<name>]

| Area | Crate | Version / updated | Note |
|---|---|---|---|
| Arrays | ndarray | 0.17.2 / Jan 2026 | 150 M downloads; pre-1.0 but ubiquitous |
| Linear algebra | nalgebra 0.35.0 (May 2026); faer 0.24.4 (Jun 2026) | | faer is a fast pure-Rust dense/sparse LA library [I] |
| Parallelism | rayon 1.12.0 | | stable, 690 M downloads |
| GPU compute | wgpu 30.0.2 (Nov 2026); cudarc 0.19.10 (Sep 2026) | | wgpu portable (Vulkan/DX12/Metal); cudarc is CUDA bindings, Nvidia only [I] |
| ML inference | ort (2.0.0-rc.x only, no stable on crates.io; docs point to rc.15; ONNX Runtime 1.31) [V: https://github.com/pykeio/ort]; burn 0.22.1; candle-core 0.11.1; tch 0.27.0 (libtorch binding) | | ort is the practical route for ONNX with CUDA [I]; candle and burn have limited model coverage for novel climate nets [I] |
| IO | netcdf 0.12.1 (Jul 2026); zarrs 0.23.14 (Aug 2026); gdal 0.19.0 (Dec 2025); hdf5 0.8.1 (last update Nov 2021) | | netcdf/gdal wrap C libraries (libnetcdf, libgdal) [I]; hdf5 crate effectively stale |
| FFI helpers | libloading 0.9.1, cmake 0.1.58 | | |
| Engines | bevy 0.20.1 (Oct 2026); godot (gdext) 0.5.6 (Nov 2026) | | both pre-1.0 |

### 4.2 Existing climate/hydrology code in Rust [V: search results; all small]
- RSCM, a proof-of-concept Rust simple climate model framework (rscm-core 0.1) [https://rust-digger.code-maven.com/crates/rscm-core]; DynaClim/ebm, a Rust energy-balance model [https://github.com/DynaClim/ebm]; GR6J rainfall-runoff model [https://github.com/s-simoncelli/GR6J]; rs-route, Muskingum-Cunge routing with Rust kernel next to Fortran/C [https://docs.rs/crate/rs_route/0.3.0]; PATS convective parcel model [https://github.com/pats-model/pats-model]; weathergraph-rs, Rust inference of the Keisler 2022 GNN [https://sguzman.github.io/projects/weathergraph-rs/].
- **No mature land surface model in Rust found** (search-based, so not exhaustive) [V].

### 4.3 Fortran from Rust
Calling Fortran through `iso_c_binding` and a thin C-ABI wrapper, then `extern "C"` or `bindgen` with `cc`/`cmake` build scripts, is standard [I, background knowledge, no primary source fetched]. MODFLOW 6's libmf6/BMI is designed for this [I]. CTSM/CESM lack such an API (LILAC exists in the CTSM repo for coupling to atmospheric models but I did not read its docs) [V that the lilac dir exists: https://github.com/ESCOMP/CTSM]; running them as processes via files is more realistic [I].

### 4.4 Engines
- **Bevy**: 0.20.1, breaking changes each release, pre-1.0 [V: https://crates.io/api/v1/crates/bevy; search summary of an Apr 2026 guide https://www.strayspark.studio/blog/bevy-rust-game-engine-2026-indie-guide says 0.18 shipped Mar 2026 and Tiny Glade is its flagship commercial example]. No editor. Entity-component-system fits simulation-heavy games and keeps everything in Rust [I].
- **Godot + gdext**: mature editor and 3D/UI; bindings cover "the vast majority of Godot APIs", breaking changes occasionally with migration guides, crates.io lags master, MPL-2.0 licence, Wasm/Android/iOS experimental [V: https://github.com/godot-rust/gdext]. For a low-poly top-down map with lots of UI (menus, tooltips, charts) Godot's editor is a large productivity gain [I]. Heavy simulation stays in Rust threads or external processes either way [I].
- My pick: Godot+gdext if the UI burden is high; Bevy if you want a pure-Rust stack and accept API churn [I]. For a hobby project, either is fine.

## 5. Gaps and caveats
- JULES licence PDF, mHM and DynQual licences, ACE2/GraphCast weight licences: not read, unverified.
- No primary-source CLM5 0.25° or single-point timing; the only timing is the 2015 Performance Notes row (machine unknown) and one forum post.
- No MODFLOW 6, Noah-MP, JULES or consumer-GPU emulator timings found. The consumer-GPU estimates in section 2 are guesses and must be measured (a 2-hour benchmark on the target box settles it).
- Several statements in section 2 come from search snippets of papers I did not read in full (ACE2 800 SYPD on A100, NeuralGCM TPU table); they are marked.

## 6. Recommendation

**Port to Rust (own code, small, game-specific):**
1. Reduced global/regional **water balance**: bucket or VIC-like soil moisture + snow degree-day + ET, driven by monthly climate; about a few thousand lines [I]. Input fields: land use, irrigation, imperviousness, from the player's map.
2. **River routing** (Muskingum-Cunge, as in rs-route; or a CaMa-Flood/mizuRoute-style scheme, both Apache-2.0 [V]) on a flow-direction grid.
3. **Water demand/allocation and the game logic**, plus simple **water quality** terms (temperature, TDS, BOD, faecal indicators) modelled on DynQual's variable set [V: DynQual paper] once its licence is checked.
4. **Reduced-complexity global climate** (FaIR-style emissions-to-temperature response, Apache-2.0 [V]) and the pattern-scaling glue.
5. The Rust-side data layer: `netcdf`, `zarrs`, `gdal`, `ndarray`, `rayon`.

**Call via FFI or as a local subprocess (native, permissive licences):**
- **MODFLOW 6** for the national/regional aquifer (public domain [V]), via `libmf6` or subprocess with text input files [I].
- Optionally a trimmed **Noah-MP** column (licence permissive [V], read rest first) as the high-fidelity land scheme for the active region, wrapped in a small iso_c_binding shim [I].

**Run as separate sidecar processes (any language, files in/out, started and killed by the Rust host):**
- **ACE2** (Python/PyTorch, Apache-2.0 code) for global climate variability driven by CO2 and SST; or **SpeedyWeather.jl** (Julia, EUPL-1.2) if you want a physics model that runs on CPU in seconds per year and has no weight-licence problem [V]. Both are accessed by files, with downscaling to the game grid done in Rust [I].
- Anything GPL/AGPL (PCR-GLOBWB 2, CWatM, LPJmL) if you ever use it: separate process or, better, offline only.

**Precompute offline and ship as data:**
- Spun-up land state (soil moisture, snow, carbon pools) per country; baseline climatology and downscaled climate scenarios; ACE2/NeuralGCM ensemble statistics for several CO2 pathways; a lookup of land-use response functions (e.g. from CLM/JULES/LPJmL runs or TIMBER-style emulators [V: TIMBER paper]) so the real-time layer interpolates instead of simulating.
- Global products: WaterGAP/PCR-GLOBWB-style baseline runoff and groundwater recharge at 0.5 degree, HydroSHEDS drainage network [V: PCR-GLOBWB data list], DynQual global output datasets (5 arcmin monthly, Zenodo) [V: https://gmd.copernicus.org/articles/16/4481/2023/].

**Do not:** embed JULES (licence), port CLM5 or ICON to Rust, run CLM5 BGC-crop globally in the background, or use GraphCast-class weather models as climate generators.

**Background-compute pattern for the "compute Y+1 while the player plays Y" idea** [I]: the sidecar job queue runs at low priority with 4-6 cores and a bounded GPU slice; the Rust host defines a checkpointable state (NetCDF/Zarr) per season so that a run can resume if the player makes a decision that invalidates the pending year; ship a fast fallback (the Rust reduced model) that always produces a result within a few seconds, while the heavier sidecar only refines it.
