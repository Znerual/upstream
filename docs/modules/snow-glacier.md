# Snow and glaciers (roadmap module 5, part 1)

Status: `snow.rs` and `glacier.rs` are the stand-alone physics; glaciers are coupled into the
basin model (`glacier_layer.rs`, `basin.rs`, integration steps 6 to 8 below, section "Glacier
coupling in the basin") and have a data pipeline (RGI 7.0, section "Glacier data and pipeline").
The snow layer of steps 1 to 5 is wired into `basin.rs` as `SnowLayer` (see `docs/validation.md`).
This page lists the equations, parameters, data needs and the integration points.

## Why

`docs/validation.md`: the degree-day routine needs snow correction factors up to the bound
(1.29 to 1.49) to close the water balance, and cannot respond to radiation, humidity, wind or
albedo (so no sunny-versus-cloudy melt, no sublimation, no climate-change response beyond
temperature). Glaciers are absent, although Alpine glacier melt matters for late-summer flow.

## `snow.rs`

One `Snowpack { swe, liquid, cold_content, albedo }`, advanced by
`Snowpack::step(&SnowParams, &SnowInput) -> SnowFluxes`. Four melt models in the enum
`MeltModel` (all share the rain/snow partition, albedo scheme and liquid water holding):

| Model | Equation | Source |
|---|---|---|
| `DegreeDay` | `M = DDF (T - Tm)` | classic; same as `land.rs` |
| `Hock` | `M = (MF + RF I) T`, `T > Tm`, `I` clear-sky radiation (here FAO-56 Rso) | Hock 1999, J. Glaciol. 45(149), 101-111, eq. 2 (model 2; eq. 5 is the variant with measured global radiation; the earlier eq. 5 reference was wrong) |
| `Pellicciotti` | `M = TF T + SRF (1 - alpha) G`, `T > TT`, else 0 | Pellicciotti et al. 2005, J. Glaciol. 51(175), 573-587, eq. 3 (model D, table 2) |
| `EnergyBalance` | single-layer pack: SW, LW, sensible, latent, precipitation heat, cold content, liquid water, refreezing | after Tarboton and Luce 1996 (Utah Energy Balance), Walter et al. 2005, J. Hydrol. 300, 65-75 |

Energy balance terms (daily, `Ts = min(Ta, 0)`): net shortwave `(1 - alpha) Rs`; incoming
longwave with Brutsaert (1975, WRR 11, 742-744) clear-sky emissivity `1.24 (e/T)^(1/7)` and a cloud
fraction from `Rs/Rso` (FAO-56 eq. 39 cloudiness term); sensible and latent heat by neutral bulk
transfer with `r_a = ln(z/z0)^2 / (k^2 u)`; latent heat of sublimation over an ice surface
(Magnus form, Alduchov and Eskridge 1996). Albedo: aging, snowfall reset, thin-pack blending after
Oerlemans and Knap (1998, J. Glaciol. 44(147), 231-238).

Published-constant checks in the tests: Pellicciotti table 2 (TF 0.05 mm/h/K, SRF 0.0094 m2 mm W-1 h-1,
TT 1 C; Hock form MF 0.082, RF_snow 0.00052, RF_ice 0.00106), all verified in the paper (2026-11). Hock's
own Storglaciaren values (table 1, read from the PDF text layer): MF 1.8 mm d-1 K-1, RF_ice 0.0008 and
RF_snow 0.0006 m2 W-1 mm h-1 K-1. `MeltModel::pellicciotti_published()` converts the
hourly values to daily units by multiplying with 24: the daily mean temperature and radiation stand in
for every hour and the diurnal cycle (hours below the threshold) is ignored; recalibrate at daily
resolution (the factors are hourly-calibrated, Pellicciotti et al. 2005 table 2 and Hock 1999 table 1).

Known simplifications of the energy balance (all documented in the source): daily time step
with `Ts = min(Ta, 0)` instead of the iterative surface temperature; no atmospheric stability
correction; one layer; pack temperature limited to `min(Ta, 0)` from below (the excess is
reported as `energy_dissipated`, energy closure is tested including it); no ground heat flux;
no snow densification or depth; cloud emissivity a linear blend (my choice, not from a paper).
Caveat: the hourly Pellicciotti and Hock constants applied to daily means ignore the diurnal
cycle (night hours below the threshold). They are placeholders and need calibration at daily
resolution. With them the temperature-index glacier loses much more mass than the energy-balance
one in a synthetic run, so both need calibration against observed glacier balance before use.

Inputs (`SnowInput`): precipitation, mean temperature, shortwave and clear-sky shortwave
(MJ m-2 d-1), vapour pressure, wind at 2 m, pressure, underlying albedo.
`SnowInput::from_weather(&climate::DailyWeather, lat, doy, elevation, terrain_factor, albedo)`
builds it from the ERA5-Land daily weather of `climate.rs`. `terrain_factor` is the optional slope
and aspect correction (clear-sky direct radiation ratio of the slope to the horizontal plane);
it comes from the terrain module once available, 1.0 for flat ground. Precipitation correction
factors (the snow and rain corrections of `land::Params`) are applied by the caller before
`step`, as today.

Calibration of the layer on the Ybbs at Opponitz (`docs/validation.md`, 2026-11-23): temperature
index melt is the optimum, the radiation factors go to about zero; the layer's liquid holding and
refreezing (defaults 0.05) cost skill when uncalibrated (`--snow-holding 0 --snow-refreeze 0`).
The energy balance calibrates roughness length and the two albedos (`snow_bounds`).

### Height bands of the land column

A unit of the country is about 100 km2 and can span 2,000 m, but its land column had one height: all its snow melted at once and rain fell on all of it. With `land::HeightBand`
(`land::Params::bands`) the column keeps one snow store per band, each with its own temperature and share of the rain (means of the unit unchanged), melts them with the same degree-day factor
and gives the sum to its one soil. `State::snow` stays the mean of the unit, so views and avalanches read what they read before; `State::band_snow` is saved. No bands: the code of one height.
The country package has five bands (`docs/modules/country.md`, "Flood form"); glacier ice keeps its own bands. The land tiles of the land cover use the same function (`land::snow_day`).

## `glacier.rs`

`Glacier { bands: Vec<GlacierBand> }`; a band holds `elevation_m`, `area_km2`,
`ice_thickness_m`, its own `Snowpack` and the ice melt of the year.

- `Glacier::step(&GlacierParams, &SnowInput, reference_elevation_m) -> GlacierFluxes` (daily).
  Weather is lapsed to each band (lapse rate, precipitation gradient, constant relative
  humidity, standard-atmosphere pressure). Snowpack first; ice melts only with the share of the
  day's melt demand that found no snow (`SnowFluxes::unmet_fraction`); ice melt is
  `Pellicciotti eq. 3` with ice albedo. Runoff = pack outflow + ice melt, in mm over the glacier area.
- `Glacier::end_of_year(&GlacierParams) -> YearBalance` (once per hydrological year): surviving
  snow becomes ice, the glacier-wide balance gives `dV` (ice, 900 kg m-3), and geometry changes by
  `Retreat::DeltaHBySize` (the delta-h class of every outline from its own area: below 5, 5 to 20,
  above 20 km2, Huss et al. 2010; the default of the basin coupling), `Retreat::DeltaH(class)` (Huss et al. 2010, HESS 14, 815-829, eqs. 1 to 3; coefficients for large,
  medium and small Swiss glaciers) or `Retreat::VolumeArea { gamma }` (Bahr et al. 1997, JGR 102,
  20355-20362, `V = 0.034 A^1.375`, used relatively). Mass is conserved exactly; bands whose ice runs
  out disappear and the remaining loss moves to the other bands. No advance into lost bands; gains
  thicken uniformly.
- Outlines. A unit can hold several glaciers; every band carries the index of its outline
  (`GlacierBand::outline`, names in `GlacierLayer::outline_ids`) and `end_of_year` closes every
  outline on its own: own balance, own delta-h function over its own elevation range, own size class,
  no mass moves between outlines. `YearBalance::by_outline` and `GlacierYearEnd::by_outline` return the
  balance and areas per outline. This is what lets a modelled glacier be compared with the measured
  glacier instead of with the mean of all glaciers of the basin (see "Calibration with glaciers").
  Before, all outlines of a unit shared one elevation range, one delta-h class (medium) and one balance.
- Surface type feedback, `IceParams::firn_melt_ratio` (off by default, `--glacier-firn on`). After
  Huss and Hock 2015 (Front. Earth Sci. 3, 54, section 3.1.4 and eq. 3, verified in the paper): when the
  snow has melted, a band shows firn if its mean annual balance over the preceding five years is
  positive, else ice; the firn degree-day factor is the mean of the snow and ice factors, so firn melts
  with `r = (f_snow + f_ice) / (2 f_ice)` times the ice melt (`GlacierBand::firn`, `balance_history_mm`).
  The first surface type is firn above the area-weighted median elevation of the outline (as in their
  initialisation). The first year-end of a run closes a partial year and is not used; the first full
  year seeds the history. In the radiation model (Pellicciotti et al. 2005 use one temperature factor
  for snow and ice and let the albedo carry the difference) the firn differs from ice by its albedo:
  0.53 against 0.34 (Oerlemans and Knap 1998), also as the albedo beneath a thin snowpack.
- Helpers: `bahr_volume_km3`, `bahr_area_km2`, `DeltaHClass::{from_area_km2, dh}`, `enable_firn`.

Tests (`cargo test -p upstream-sim`, 72 pass in total): mass closure of the pack for all four
melt models over 10 years; energy closure of the energy balance; non-negative stores; Pellicciotti
hourly worked example (3.07 mm/h at T 5 C, G 500 W/m2, albedo 0.4) and Hock constants; more melt at
equal temperature with more radiation; cold pack must warm before melting; liquid holding; albedo
decay and reset; glacier water balance (snow + ice storage versus fluxes) over 15 years for both
retreat methods and both snow models; area shrinks under sustained negative balance; ice melts only
when the snow is gone; ice melt versus the published formula; Bahr volume-area reference
(10 km2 holds 0.81 km3); delta-h functions about 0 at the top and 1 at the terminus; delta-h removes
exactly the mass change; outlines close their years separately (balances, mass per outline); the delta-h class follows
the whole outline; firn melts with the mean of the snow and ice factors until the five-year balance turns negative (published
ratio) and differs from ice by its albedo in the radiation model (Oerlemans and Knap 1998 albedos).

## Glacier coupling in the basin

Implemented in `sim/upstream-sim/src/glacier_layer.rs` and a small, delimited set of edits in
`basin.rs` (steps 6 to 8 of the integration proposal below).

- `GlacierLayer { params, index_params, use_weather, glaciers: Vec<Option<Glacier>>, latitude,
  elevation, year_start_doy }` attached with `Basin::with_glaciers`. One `Glacier` per unit (all
  outlines inside the unit; bands of different outlines stay separate bands).
- Land share. The unit's land column covers `1 - glacier area / unit area`; fluxes, storage and
  the basin means are weighted by it. When the glacier retreats at a year end, the freed area
  returns to the land column and the stored water volume is spread over the larger area
  (volume conserved); if the land share vanishes the water moves into the reach.
- Glacier runoff (rain through the pack, snow melt, ice melt; mm over the glacier) times the
  glacier share enters the unit's reach runoff on the same day, after the karst step: it skips
  soil, karst and aquifer. Open question 5 (partial aquifer recharge) is unchanged.
- Year-end hook. `Basin::step_weather` calls `Basin::end_of_hydrological_year` before the step of
  the day equal to `GlacierLayer::year_start_doy` (day of the 365-day calendar; 274 is
  1 October). The start is configuration: `hydrological_year_start` in the `[glaciers]` table of
  `regions/<country>/region.toml`, passed through `glaciers/<units>/glaciers.json` to
  `upstream-cli basin --glaciers` (or `--hydro-year-start MM-DD`). The hook converts surviving
  snow to ice, applies the retreat parameterisation (delta-h by default) and returns the summary in
  `BasinDay::glacier_year_end`; per-unit balances stay in `GlacierLayer::last_year`.
  The basin's clock is a 365-day cycle; the CLI sets it from the date for glacier runs (the leap
  day repeats 28 February), so the year end falls on the same calendar day in every year. The
  first year end of a run closes a partial year (the model starts without snow, on 1 January for
  SPARTACUS): its balance is too negative by the missing autumn accumulation; skip it in
  comparisons (the CLI score starts one year later).
- Storage accounting. `Basin::storage_mm` includes `Glacier::water_storage_km2_mm` (snow plus ice
  net of the year's ice melt), so the basin balance `P - ET - Q = dS` closes including ice and
  retreat (test `basin_water_balance_closes_with_glaciers_including_ice_and_retreat`, both
  retreat methods, with and without radiation forcing, bands melting out).
- Outputs. `BasinDay` gains `glacier_melt` (ice melt), `glacier_snow_melt`, `glacier_runoff`
  (mm over the basin), `ice_volume_km3`, `glacier_area_km2` and `glacier_year_end`. Glacier rain and
  snowfall count in `precipitation`, `rain`, `snowfall`; sublimation counts as evapotranspiration.
- Forcing. With daily weather (`Basin::step_weather(forcing, Some(weather))`, the forcing package's
  ERA5-Land radiation, humidity and wind) the glacier runs `GlacierParams` (Pellicciotti ice melt,
  any snow melt model); precipitation and temperature come from the unit's SPARTACUS-based `Forcing`,
  as for `SnowLayer`. Without weather, or with `use_weather = false` (`--glacier-model degree-day`),
  it runs `index_params`: degree-day snow and ice (`temperature_index_params`).
- Ice thickness. `volume_area_thickness`: Bahr et al. 1997 volume-area scaling of the whole outline,
  perfect-plastic shape over the bands (see the module documentation); an optional `thickness_m`
  column of the band table (for example Farinotti et al. 2019, offline only, CC BY-NC-SA 4.0)
  replaces it.
- Known simplifications: the delta-h size class follows every outline (`Retreat::DeltaHBySize`, the
  basin coupling's default; set `Retreat::DeltaH(class)` for one class), bands of an outline that
  spans several units are closed per unit, not as one glacier; no advance; the water-body code in `basin.rs` (`set_waterbody`) does not
  know the glacier share (a unit with both is slightly inconsistent in the flooded-land volume).

Tests of the shared configuration and the terrain (`cargo test -p upstream-sim glacier`): the temperature-index layer of
`GlacierConfig` equals the game's former construction bit for bit and ignores handed-over weather and climatologies; weather
handed to the layer equals weather passed to the basin; the radiation model with snow radiation melt, terrain factors and slope
thickness closes the basin water balance over 25 warm years and retreats; the climatology keeps the radiation model on days without
weather; terrain factor of flat ground 1, of an equator-facing slope against Klein (1977), winter shading by a ridge; slope thickness
keeps the Bahr volume; band aggregation and parsing of the terrain columns; structure lines round trip. Game
(`cargo test -p upstream-godot glacier`): a radiation `params.txt` gets the radiation layer, the day's package weather and a closed
balance in the season loop. `glacier_campaign_to_2100` (ignored) plays a package to 2100 and writes the glacier area per year.

Tests (`cargo test -p upstream-sim glacier_layer`): Bahr volume reproduced by the band thickness,
Bahr published reference (10 km2: 0.81 km3, 81 m), partly outside outlines, cell aggregation,
band table parsing, basin balance with ice and retreat (four configurations), year-end on the
configured day once a year, area share leaving and returning to the land, degree-day ice melt
`M = DDF T` through the basin, more late-summer flow than without glaciers.

## Calibration with glaciers

Glacier parameters join the basin calibration vector (`GlacierSetup::bounds`): the ice melt factors
(radiation model: temperature and shortwave factor; degree-day model: `ice_degree_day_factor`, 3 to 12
mm K-1 day-1), `glacier_snow_degree_day_factor` (1.5 to 6) and `glacier_precip_gradient` (0 to
0.001 per m above the unit mean elevation). Snow on the glacier has its own degree-day factor
because the land column's factor is tuned for forest and soil and, when low, lets glacier snow pile up
for ever (evidence below).

Objective names. `--objective` takes `kge`, `kge-logkge` or `kge-logkge-mam7`, each optionally with
the suffix `-balance` or `-balance-var` (for example `kge-logkge-mam7-balance-var`; `balance` and `balance-var`
alone fit the glacier term only). `-balance-var` adds the variability ratio `1 - |s_sim / s_obs - 1|` of the KGE
(Gupta et al. 2009, J. Hydrol. 377, 80-91) to the two terms below, because the correlation does not see a model
with half the observed climate sensitivity. `--glacier-balance` takes several comma-separated files (mean of the
terms), `--balance-years Y0-Y1` sets the years of the term (default: calibration years). The suffix `-balance`; the suffix needs `--glaciers` and
`--glacier-balance FILE` (header `hydro_year_end,balance_mm`, mm w.e. per hydrological year; region
data: `[[glacier_balance]]` in the catchment configuration, named in `[calibration] glacier_balance`).
The glacier term is averaged in with the same weight as one discharge term. It is the mean of
(a) `1 - |B_sim - B_obs| / s` for the mean annual balance over the calibration years where both series
exist, with `s` the standard deviation of the observed annual balances in those years (at least 300 mm
w.e.; the term is floored at -4) and (b) the correlation of the annual balances. The earlier form
`1 - |B_sim / B_obs - 1|` saturated, and so gave no gradient, whenever the observed mean was small
(Vernagtferner -149 mm w.e. against a simulated -1043 scored the floor). `basin` prints `at bound:`
for every parameter within 2 % of its range of a bound, July to September discharge scores next to the
yearly ones, and the modelled and observed mean balance for the calibration and validation periods.

Outlines and observed series. A balance series is compared with the modelled balance of its own glacier when the
outline is named (`--balance-outlines NAME=ID,...` with `NAME` the file stem, for example
`vernagtferner-balance=2133`; region data: `outline = "2133"` in `[[glacier_balance]]`, the identifier of the
band table, here the Austrian Glacier Inventory number). Without an outline the counterpart is the area-weighted mean of all
glaciers in the basin, which is only a constraint on the mean level and the variability: in the Oetztaler Ache that comparison
made the precipitation gradient and the degree-day factor sit at their bounds (`docs/validation.md`, "glacier physics").
Series sources: `pipeline/pangaea_balance.py` (PANGAEA, CC BY 3.0, ends 2011 and 2014) or `pipeline/wgms_balance.py` (`wgms_id`, WGMS
Fluctuations of Glaciers database 2026-02-10, doi:10.5904/wgms-fog-2026-02-10, open access with citation, to 2025; used offline only);
the two agree over the common years. Further options: `--glacier-firn on` (surface type feedback above),
`--glacier-snow-model radiation|degree-day`, `--glacier-terrain on`, `--glacier-thickness slope|plastic`,
`--glacier-ice-albedo A` (radiation model options, section "One glacier model in every driver"),
`--glacier-temp-factor-min F` (lower bound of the radiation model's temperature factor on the calibration vector; an experiment),
the objective suffix `-balance-trend` (the `-balance-var` terms plus `1 - |dB_sim - dB_obs| / s` for the change of the mean balance
from the first to the second half of the balance years; it did not help, `docs/validation.md`) (pipeline keys
`glacier_snow_model`, `glacier_terrain`, `glacier_thickness`, `glacier_ice_albedo`, and `glacier_bands` for a band table built
elsewhere),
`--glacier-holding`, `--glacier-refreeze` (snowpack liquid holding and temperature-index refreezing of the glacier
snow), `--glacier-gradient-max` (upper bound of the precipitation gradient on the calibration vector), `--glacier-gradient G`
(a measured gradient, per m, fixed instead of calibrated; recorded as `glacier_precip_gradient_fixed = 1`; pipeline key
`glacier_precip_gradient`), `--pet hargreaves` and
`--from-year` for a forcing package (the package starts in 1950; the glacier start geometry belongs to the 1960s). The parameter file
stores the structure flags (`glacier_firn`, `glacier_radiation` and the radiation options), which a later `--params` run, the country
model and the game take as defaults; all three rebuild the same layer from it (`GlacierConfig`).

Result, Oetztaler Ache at Tumpen (`docs/validation.md`, "glacier physics"): with the outline comparison, WGMS to 2023, an ice
factor of 6.8 (calibrated, inside 5 to 10) and the firn surface type, the validation balance is -843 (Vernagtferner) and -940
(Hintereisferner) against -875 and -1137 mm w.e., validation KGE 0.927, MAM7 4.24 against 3.78 m3/s. Which physics was
tested and what each added: the surface type feedback and the radiation model both move the balance by far less than
the calibration ridge of the ice factor does; refreezing is a small term. Observed albedo from Landsat and Sentinel-2
was added later (section "Glacier albedo from satellite imagery", `docs/validation.md` "glacier albedo"): the bare ice
of the catchment has a late-summer albedo of 0.23 with no trend since 1985, and no albedo variant improved the HEF
balance or the retreat timing beyond a plain recalibration, so the final model keeps the constant albedo. Retested with
the layered soil (2026-11-24, `docs/validation.md`, "layered soil and new donors"): the radiation model with observed ice
albedo (variant B) is the only one better on discharge in both seeds (validation NSE 0.90 against 0.76 to 0.88) and moves
the Hintereisferner calibration balance closer (-548 to -645 against -631 to -652 mm w.e.), but loses validation balance on
both glaciers; the game and the country model run the temperature-index layer without observed albedo, so the constant
albedo stays. The radiation model now runs in the game and the country model (2026-11-24, `docs/validation.md`, "radiation glacier
model in the game and the country model"): with snow on the glacier melting by the same radiation model, the terrain factor and a
constant ice albedo of 0.23 it fits discharge better (also on the glacier rivers of the country model), meets the HEF calibration
balance and the observed area of 1998, but in every variant and seed its validation balance is 100 to 480 mm w.e. per year short of
the observed one and its balance follows the warming at a quarter to three fifths of the observed change; carried to the rest of
Austria its glaciers gain ice until the 1990s. It is not adopted and stays selectable; the temperature-index model stays the
default.
A turbulent heat flux of the melting surface (section "Turbulent heat flux of the melting surface"; `docs/validation.md`,
"turbulent heat flux in the radiation glacier model", 2026-11-24) keeps the discharge gain (validation KGE 0.90 to 0.94) but closes
only a quarter to a third of the validation balance gap (VF -691 to -767, HEF -806 to -878 against -875 and -1137) and raises the
sensitivity of the HEF balance to summer temperature from -235 to -250 to -245 to -301 mm w.e. per K (observed -506); not adopted, off by
default.

### Glacier albedo from satellite imagery

Observed surface albedo as model input and as a check of the mass-balance gradient (`docs/validation.md`,
"glacier albedo"). Python only downloads and converts; every value is computed in Rust
(`upstream_sim::glacier_albedo`, `upstream-cli glacier albedo`).

Data (licences in `docs/verification.md`, section 11):

1. `pipeline/satellite_albedo_download.py`: Landsat 4/5/7/8/9 Collection 2 Level-2 surface reflectance
   (`landsat-c2-l2`, 30 m, 1984 on, USGS public domain) and Sentinel-2 Level-2A (`sentinel-2-l2a`, 10 to 20 m,
   2015 on, Copernicus Sentinel data terms) from the Microsoft Planetary Computer STAC API, anonymous (the
   assets are signed with the anonymous SAS token endpoint). Only the window around the glaciers is read from the
   cloud-optimised GeoTIFFs; the bands (blue, green, red, near infrared, the two shortwave infrared bands and the
   quality band: Landsat QA_PIXEL, Sentinel-2 SCL) are resampled onto the 25 m terrain grid and stored as the
   product's digital numbers for the cells of a mask (glacier in any inventory or RGI, plus 200 m, plus 5 x 5 cells
   around two weather stations): `data/raw/satellite-albedo/<catchment>/cells.bin` and one `.bin/.json` pair per
   acquisition (sun elevation and azimuth from the STAC item, scale and offset). Landsat: May to October 1984 to
   2025, scene cloud cover below 80 %; Sentinel-2: June to September 2015 to 2025, below 60 %, the two MGRS tiles
   of a datatake merged, the newest processing baseline kept. An acquisition is skipped when less than a quarter of
   the mask is clear in its own quality band.
2. `pipeline/pangaea_radiation.py`: incoming and reflected shortwave (10 min) of the PANGAEA weather stations
   Vernagtbach (2640 m, 2002 to 2012, Escher-Vetter et al. 2014) and Hintereis (3026 m, on rock next to the glacier,
   2010 to 2012, Stocker-Waldhuber et al. 2013), CC BY 3.0. No on-glacier radiation record is downloadable without
   a request: the University of Innsbruck stations on Hintereisferner (2014 to 2018, 2021 on) are delivered by
   e-mail after a form, the Vernagtferner AWS of the Bavarian Academy of Sciences (2017 on) only as plots.
3. `pipeline/wgms_balance.py --field ela`: WGMS equilibrium-line altitude (Vernagtferner, Hintereisferner,
   Kesselwandferner).

Processing per cell and scene (`upstream-cli glacier albedo`):

- Quality mask: Landsat QA_PIXEL bits 0 to 4 (fill, dilated cloud, cirrus, cloud, cloud shadow) must be 0
  (USGS Landsat Collection 2 Level-2 science product guide LSDS-1619, table 6-2 and the QA band page);
  Sentinel-2 SCL classes 0 (no data), 1 (saturated), 2 (dark area or topographic shadow), 3 (cloud shadow), 8 to 10
  (clouds, cirrus) are dropped. Reflectance `rho = DN scale + offset`: Landsat 2.75e-5 and -0.2; Sentinel-2 1e-4 and,
  for processing baseline 04.00 and later, -0.1 (BOA_ADD_OFFSET -1000). A cell with a band above 1 (saturated) is
  dropped; roll-over saturation of the Landsat TM/ETM+ visible bands over fresh snow is not detected (QA_RADSAT is not
  downloaded), so TM/ETM+ snow albedo can be low.
- Illumination: slope `s` and aspect `a` of the terrain model (Horn 1981, third-order differences), solar incidence
  `cos i = cos Z cos s + sin Z sin s cos(phi - a)`. Cells with `cos i` below 0.3 (incidence above 72.5 degrees; Klok
  et al. 2003 used 66 degrees, which leaves too few cells on the north-facing Oetztal glaciers in late summer, with no
  change of the results) or in the cast shadow of the terrain model (ray marching towards the sun, 10 km) are not used.
  The Level-2 reflectance assumes a horizontal surface; the slope reflectance is
  `rho_s = rho_h ((1 - d) cos Z + d) / ((1 - d) cos i + d (1 + cos s) / 2)` with diffuse fraction `d` = 0.15, the
  direct/diffuse form of Klok et al. (2003, J. Glaciol. 49(167), 491-502, eq. 3) without their terrain-reflected term
  (the diffuse fraction is an assumption for clear skies at 3000 m; Klok et al. take it from 6S). The surface is
  treated as Lambertian (no anisotropy correction). The terrain model is Austrian only (BEV ALS DTM), so Italian
  ridges cast no shadow; the grid convergence of EPSG:3035 (under 1 degree) is ignored.
- Broadband albedo (narrow-to-broadband conversion): Landsat TM/ETM+ Liang (2001, Remote Sens. Environ. 76, 213-238,
  eq. 11) `alpha = 0.356 b1 + 0.130 b3 + 0.373 b4 + 0.085 b5 + 0.072 b7 - 0.0018`; OLI the same weights on bands 2, 4,
  5, 6, 7 (Naegeli et al. 2017, Remote Sens. 9, 110, eq. 4; Naegeli et al. 2019, The Cryosphere 13, 397-412, eq. 1);
  Sentinel-2 MSI the snow-free shortwave coefficients of Li et al. (2018, Remote Sens. Environ. 217, 352-365)
  `alpha = 0.2688 b2 + 0.0362 b3 + 0.1501 b4 + 0.3045 b8A + 0.1644 b11 + 0.0356 b12 - 0.0049` (taken from the
  Copernicus HR-Albedo ATBD, eqs. 14 to 16, which prints a sign typo on b2; the paper itself was not reachable), or
  with `--msi-formula liang` Liang's weights on bands 2, 4, 8A, 11, 12. Values outside 0.05 to 1 are not used
  (Naegeli et al. 2019).
- Classes: NDSI `(green - swir1) / (green + swir1)` (Hall et al. 1995) below 0.4 is neither snow nor ice (debris,
  rock, outline error); otherwise snow or firn at albedo 0.4 and above, bare ice below. 0.4 lies between the ice and
  firn albedos of Oerlemans and Knap (1998, 0.34 and 0.53) and was chosen against the WGMS ELA: with Klok et al.'s
  (2003) 0.5 the exposed firn counts as ice and the end-of-summer snowline lies 130 to 240 m above the ELA, with 0.4 the
  mean differences are +45 to +70 m (`docs/validation.md`, "glacier albedo"). Naegeli et al. (2019) call albedo above
  0.55 certainly snow and below 0.25 certainly ice and resolve the band between per scene.
- A cell is glacier in a scene when it is glacier in the latest Austrian inventory not after the scene (1969, 1998,
  2006, 2015); it is named by its outline in the 1969 inventory, the band table of the model run.

Outputs (`data/processed/<catchment>/albedo/`):

- `glacier-scenes.csv` per scene and glacier (outlines of at least 1 km2 and `all`): illuminated, clear, ice, snow
  and other cells, median and mean bare-ice albedo, mean snow albedo and the transient snowline altitude (`at`;
  `below` when all is snow, `above` when no snow is left), the elevation that minimises snow cells below plus ice
  cells above (my formulation of a best-separating line; Naegeli et al. 2019 use the steepest albedo gradient). A
  glacier counts in a scene when at least 30 % of its illuminated cells are clear and a fifth of it is illuminated.
- `ice-albedo.csv`, the model input: late-summer bare-ice albedo per glacier and year, the mean over the scenes of
  1 August to 30 September with at least 20 ice cells of the per-scene median; `landsat` and `sentinel2` columns
  give the two sensor families separately.
- `snowline.csv` and `snowline-ela-<glacier>.csv`: highest late-summer snowline per glacier and year, against the WGMS
  ELA (end-of-summer snowline approximates the ELA on Alpine glaciers, Rabatel et al. 2005).
- `snow-albedo-season.csv`: snow albedo of all glaciers by half month and sensor; `stations.csv`: satellite albedo of
  the 3 x 3 cells around a station against the station's daily albedo (sum of reflected over sum of incoming
  shortwave, days with at least 80 % of the records and a mean incoming shortwave of 50 W m-2).

Model coupling (all off by default; off is bit-identical, test
`observed_ice_albedo_off_is_bit_identical_and_dark_ice_melts_more`, and the CLI output of the final parameters is
byte-identical to the code before the change):

- `basin --glacier-albedo albedo/ice-albedo.csv` (`glacier_albedo` in `[calibration]`): every band gets the observed
  albedo of its outline for the calendar year (`GlacierLayer::set_year`; outlines without their own series take the
  `all` series), linearly interpolated between observed years, held at the last value afterwards and, before the
  first, the first value (`--glacier-albedo-before first`) or the least-squares trend of the observed years
  (`trend`), limited to 0.05 to 0.6.
- Radiation model (`--glacier-model radiation`): the observed value replaces the ice albedo 0.34 in
  `M = TF T + SRF (1 - alpha) G` (Pellicciotti et al. 2005 eq. 3).
- Temperature-index model: the ice degree-day factor becomes `f ((1 - w) + w (1 - alpha_obs) / (1 - alpha_ref))`
  with `alpha_ref` = 0.34 (Oerlemans and Knap 1998), so the calibrated `f` is the factor of ice of albedo 0.34, and
  `w` = 1 by default (`--glacier-albedo-weight`): melt proportional to the absorbed shortwave share. This is my
  simplification; in a degree-day factor only the radiative part of the melt energy follows the albedo.
- Snow on the glacier: `--glacier-snow-albedo 0.53` (`glacier_snow_albedo`) scales the snow degree-day factor by
  `(1 - alpha) / (1 - 0.53)` with the albedo of the snow layer's scheme: decay after snowfall
  `alpha = alpha_firn + (alpha_fresh - alpha_firn) exp(-t / t*)` (Oerlemans and Knap 1998, eq. 4: 0.75, 0.53,
  t* = 21.9 days, table 2), reset by snowfall, thin-pack blending towards the (observed) ice albedo (their eq. 5).
  `--glacier-snow-albedo-aging brock` uses Brock et al. (2000, J. Glaciol. 46(155), 675-688, eq. 2)
  `alpha = 0.713 - 0.112 log10(T_acc)` instead, with `T_acc` the sum of positive daily mean temperatures since snowfall
  (they sum daily maxima; the forcing has means only), limited to 0.85 and the firn albedo.
  `--glacier-snow-albedo-days` changes `t*`. `glacier albedo-check` compares the modelled snow albedo with the
  satellite snow albedo on the scene dates.
- Game: the glacier view shows the observed bare-ice albedo at level 3 (`docs/modules/views.md`); it does not change
  the game's simulation.
- Map: the ice area of every unit is drawn on its highest display cells in the Terrain view and wherever a view
  shows the plain terrain, and retreats uphill as the modelled glaciers shrink (`views/ice.rs`,
  `docs/modules/views.md`, Glacier ice).

### One glacier model in every driver (calibration, country model, game)

`upstream_sim::glacier_config::GlacierConfig` holds the structure of the glacier layer and its fitted values, and builds the
`GlacierLayer` (`GlacierConfig::layer`, or `glaciers` once plus `layer_from` per evaluation in a calibration). The calibration
(`upstream-cli basin --glaciers`, `GlacierSetup`), the country model (`upstream-cli country run`) and the game
(`sim/upstream-godot/src/landscape.rs`) all build their layer with it from the same parameter file, so the temperature-index and
the radiation model run identically everywhere. The parameter file stores the fitted values (names of `GlacierConfig::bounds`) and
the structure (`GlacierConfig::structure_lines`, names in `glacier_config::NAMES`):

| Name | Meaning |
|---|---|
| `glacier_radiation` | 1: radiation model (Pellicciotti et al. 2005 eq. 3 for ice), 0: temperature index |
| `glacier_firn` | surface type feedback (Huss and Hock 2015) |
| `glacier_snow_radiation` | 1: snow on the glacier melts by the same equation and factors as ice with the albedo of the snow layer (Oerlemans and Knap 1998 decay, firn 0.53, thin-pack blending); 0: glacier snow degree-day factor |
| `glacier_terrain` | 1: shortwave radiation of every band times its terrain factor (below) |
| `glacier_thickness_slope` | 1: initial thickness shaped by the band slope (below), else the plastic profile |
| `glacier_band_area_exponent`, `glacier_even_thinning` | exponent of the narrowing bands and even share of the thinning, 0 = off ("Geometry that keeps its tongues") |
| `glacier_ice_albedo` | constant bare-ice albedo of the radiation model (default 0.34, Oerlemans and Knap 1998) |
| `glacier_albedo_weight` | the fit used an observed ice albedo series (`--glacier-albedo`; the game reads the package's `glaciers/ice-albedo.csv`, the country model `--glacier-albedo`; refused when missing) |
| `glacier_snow_albedo`, `glacier_snow_albedo_days`, `glacier_snow_albedo_brock`, `glacier_holding`, `glacier_refreeze` | options of the albedo work and of the glacier snow, as the CLI options of the same name |
| `glacier_turbulent`, `glacier_turbulent_stability`, `glacier_wind_factor`, `glacier_z0_ice`, `glacier_z0_snow`, `glacier_z0_scalar_ratio` | radiation model only: turbulent heat flux of the melting surface on and its settings (stability 0 neutral, 1 bulk Richardson, 2 Monin-Obukhov; section "Turbulent heat flux") |
| `glacier_hourly`, `glacier_old_snow_albedo` | 1 (with `glacier_radiation = 1`): hourly energy balance instead of the daily melt models, with the stability, wind and roughness settings above; albedo of old snow (section "Hourly energy balance") |

Weather. The radiation model needs the daily shortwave radiation (and, for the energy balance snow model, humidity, wind and
pressure) of each unit. All drivers build it from the six values of the forcing package with `glacier_layer::unit_weather`
(precipitation, minimum and maximum temperature, vapour pressure, solar radiation, wind at 2 m; pressure of the standard
atmosphere at the unit's mean elevation); precipitation and temperature stay those of the unit forcing. The calibration passes it to
`Basin::step_weather`; the game and the country model hand it to the layer alone (`GlacierLayer::set_day_weather`, used once and
cleared after the day), so the other layers (quality, land cover) see the same inputs as before. The game hands over the package's
values of the day in `Landscape::before_day`, which are the record, the warmed record or the generated weather of the campaign. Days
stepped without weather (the spin-up, the preview ensembles, the annual maxima of the flood statistics) take the mean weather of
the calendar day over the package record (`GlacierLayer::fit_climatology`), so the radiation model never falls back to the
temperature-index set there. The temperature-index layer ignores weather and climatology (tested bit for bit).

### Terrain factor of the radiation

The forcing radiation (ERA5-Land, about 9 km) belongs to an open horizontal surface. `upstream_sim::glacier_terrain` computes per
band the radiation its cells receive per unit of map area over that of an open horizontal surface, for the 15th of every month,
from the 25 m terrain model (`upstream-cli glaciers --latitude grid/dem_lat.bin` writes `slope_deg` and `radiation_01` to
`radiation_12` into the band table; the daily factor is interpolated linearly):

- direct radiation per map area `S (s_up - g_e s_e - g_n s_n)` for the sun vector `s` (declination of FAO-56 eq. 24) and the cell's
  Horn (1981) gradient `g`, which is `cos i / cos(slope)`; zero when the sun is behind the slope or below the cell's horizon;
- horizon: highest elevation angle in 32 directions up to 10 km (steps of one cell, beyond 50 cells 2 % of the distance);
- the day integrated in 144 hour-angle steps, summed over the band's cells, divided by the sum of an open horizontal surface
  (extraterrestrial geometry, as the daily `R_b` of Klein 1977, Solar Energy 19, 325-329, which the test reproduces within 1 %
  for a 30 degree equator-facing slope);
- diffuse share `d` = 0.15 (the clear-sky value of the albedo processing; an assumption), isotropic, reduced by the sky-view factor
  of a horizontal surface `mean cos^2(h)` over the horizon directions (Dozier and Frew 1990, IEEE TGRS 28(5), 963-969);
  factor `(1 - d) R_b + d V`.

On the Oetztal glaciers (1969 outlines) the area mean is 0.64 in January, 0.95 in June and 0.90 in August (most glaciers face north);
Hintereisferner 0.96 and 0.94 in June and August, Vernagtferner 0.98 and 1.01. Simplifications: one diffuse share for all days (on
overcast days the terrain matters less than the factor says, but they bring little melt), no radiation reflected by the
surrounding terrain, no change of the atmospheric path with the sun's elevation; the Oetztal terrain model is Austrian only
(BEV ALS DTM), so Italian ridges cast no shadow (the country model's Copernicus GLO-90 grid covers them).

### Hourly energy balance

`upstream_sim::glacier_hourly`, selected with `--glacier-model energy-balance` (`glacier_hourly = 1` together with
`glacier_radiation = 1` in a parameter file; off by default). Every elevation band steps through the 24 hours of the day
with the energy fluxes at the surface temperature that balances them, so that the surface can melt in the afternoon
and freeze at night.

- **Hours from the daily forcing** (no hourly data are read; the weather generator and all packages are daily). Temperature:
  a cosine between the daily minimum and maximum with the maximum at 14:00 (Foerster et al. 2016, Geosci. Model Dev. 9,
  2315-2333, eq. 1, method T1a); shortwave: the daily sum spread with the extraterrestrial radiation of the hour (Allen et
  al. 1998, FAO-56, eq. 28), times the terrain factor of the band; vapour pressure, wind and precipitation constant over the
  day, the vapour pressure at most saturated over ice or water. Rain and snow are separated by the daily mean as in the
  daily models.
- **Fluxes**: `Q(Ts) = (1 - alpha) SW + eps (LW_in - sigma Ts^4) + H(Ts) + LE(Ts) + Q_rain`. Incoming longwave after Brutsaert (1975)
  with the cloud share from the shortwave ratio, as in `snow.rs`; the turbulent fluxes of the next section over a
  surface at `Ts`, with the bulk Richardson correction (Braithwaite 1995).
- **Surface temperature**: the equilibrium approach of the Utah Energy Balance model (Tarboton and Luce 1996, eqs. 44 to 46):
  `Q(Ts) = K (Ts - T)` with the temperature `T` of the store below, linearised, three steps per hour. A solution above 0 C
  means melt at 0 C. `K` is 5.2 W m-2 K-1 for snow (their `Ks` = 0.02 m h-1) and 12 W m-2 K-1 for ice (conductivity over the penetration depth
  of the daily wave). The store is the snow and the uppermost 360 mm w.e. of ice (their depth of 0.4 m) with one cold
  content. Liquid water refreezes in a cold store.
- **Fitted parameters** instead of melt factors: `glacier_wind_factor` (1 to 10; wind over the glacier over the package wind)
  and `glacier_old_snow_albedo` (0.4 to 0.65), and the precipitation gradient as before.
- **GPU** (`glacier_hourly_batch.rs`, `upstream_gpu::glacier_hourly`, `--glacier-gpu ADAPTER`): see `docs/modules/gpu.md`.

Result on the Oetztal (`docs/validation.md`, "Hourly glacier energy balance"): **not adopted, off by default.** Against the degree-day
model the held-out discharge KGE rises from 0.92 to 0.93 to 0.95, the calibration meets the balances of both calibration glaciers, and the
catchment's ice area in 1998 to 2015 is closer to the inventories. But the mean absolute error of the held-out annual balances rises on
all three glaciers (HEF 241 to 324 to 338 mm w.e.), and the balance of the HEF responds less to warming (-330 to -373 against -399, observed
-506 mm w.e. per K). A control without the daily cycle has the same discharge KGE and the stronger response (-429), so the gain
comes from the energy balance and not from its hours. As donor on the country the model leaves 349 to 365 km2 in 2015 (inventory
329, adopted set 333). Time for 63 years of the catchment: 90 s on one CPU thread and 4 to 10 s with the GPU, against 2 to 4 s with the
degree-day model.

Checks (tests in `glacier_hourly.rs`, `upstream-gpu/tests/glacier_hourly.rs`): the hours keep the daily mean temperature and
radiation sum; water and energy of a band close every day within 1e-9 mm and MJ m-2 over ten years at three elevations, with
non-negative stores; a clear day with a mean of 0 C melts by day and freezes at night; the fluxes of a surface at 0 C equal
`turbulent::melting_surface`; the GPU agrees with the CPU on every adapter (gpu.md, section 6).

### Turbulent heat flux of the melting surface

`upstream_sim::turbulent`, switched on with `--glacier-turbulent richardson|monin-obukhov|neutral` (`glacier_turbulent = 1` in the
parameter file; radiation model only, off by default). On days with a daily mean band temperature above 0 C the surface melts
(`T_s` = 0 C, `e_s` = 0.611 kPa) and the sensible and latent heat of the air add to the melt energy of snow and ice:

`M = TF T + SRF (1 - alpha) G + (H + LE) / L_f` (for `T > TT` the first two terms, Pellicciotti et al. 2005 eq. 3; the sum floored at 0),

- `H = rho c_p C_H u (T_a - T_s)`, `LE = rho L_v (0.622 / p) C_E u (e_a - e_s)`: the bulk aerodynamic method of Hock and Holmgren (2005,
  J. Glaciol. 51(172), 25-36, eqs. 13 and 14, p. 30) and Braithwaite (1995, J. Glaciol. 41(139), 562-571, eq. 6), with `L_v`
  = 2.514e6 J kg-1 (Hock and Holmgren), `k` = 0.4, `rho = p / (R_d T)`.
- Neutral exchange `C_H = C_E = k^2 / (ln(z / z0m) ln(z / z0T))` (Braithwaite 1995 eq. 7; Sauter et al. 2020, Geosci. Model Dev. 13,
  5645-5662, eqs. 19 and 20), `z` = 2 m.
- Stability (`glacier_turbulent_stability`): **1, bulk Richardson** (default and the calibrated variant), `Ri = g T z / (T_K u^2)`
  (Braithwaite 1995 eq. 10, `T` the air temperature above the melting surface), factor 1 below `Ri` = 0.01, `(1 - 5 Ri)^2` from 0.01
  to 0.2 and 0 above (Braithwaite 1995 eq. 12, after Webb 1970 and Oke 1978; the same in Sauter et al. 2020 eq. 21, the COSIPY model;
  the factor jumps from 1 to 0.90 at 0.01 as published); **2, Monin-Obukhov** with the stable functions of Beljaars and Holtslag (1991)
  as in Hock and Holmgren (2005) eqs. 15 to 18, `-psi_m = a zeta + b (zeta - c/d) exp(-d zeta) + b c / d`,
  `-psi_h = (1 + 2 a zeta / 3)^1.5 + b (zeta - c/d) exp(-d zeta) + b c / d - 1`, `a` = 1, `b` = 2/3, `c` = 5, `d` = 0.35 (the
  coefficients are taken from a secondary source, Basu 2017, arXiv:1712.02180, eq. 10; Hock and Holmgren do not print them and the 1991
  paper was not reachable), iterated from the neutral state; six times slower than the Richardson form, so not calibrated; **0, neutral**.
  Hock and Holmgren (2005) note that stability corrections underestimate the fluxes on sloping glaciers, where the glacier wind keeps the
  layer mixed.
- Roughness (`glacier_z0_ice`, `glacier_z0_snow`, `glacier_z0_scalar_ratio`): `z0m` = 2.24 mm on ice (mean of Brock et al. 2006, J. Glaciol.
  52(177), 281-297, section 7.2) and 2 mm on melting snow (they find a few millimetres in mid to late season; Greuell and Böhm 1998 use
  2.3 mm for wet snow on the Pasterze); `z0T = z0q = z0m / 100` (Hock and Holmgren 2005, after Holmgren 1971 and Ambach 1986). Fixed,
  not calibrated, so the calibration cannot switch the term off.
- Mass: the latent heat moves vapour, `E = LE / L_v` (positive: condensation). On snow it enters the pack (condensate as liquid,
  evaporation from the liquid, then from the snow); on bare ice the condensate runs off with the melt water and evaporation takes the
  melt water first, then ice. It counts as evapotranspiration of the basin.
- Days at or below 0 C: no turbulent term. The temperature-index pack has no cold content and the surface temperature is unknown;
  the daily mean surface of a cold day is colder than the air, so the sign of the winter sublimation is not determined by the daily
  means (my simplification).
- Wind (`glacier_wind_factor`): the forcing package has the ERA5-Land wind, converted from 10 m to 2 m (FAO-56 eq. 47). Over the Oetztal
  units its June to September mean is only 0.55 to 0.65 m s-1, far below glacier winds: the stations of the PANGAEA records next to the
  glaciers measured 3.2 m s-1 (Vernagtbach, 2640 m, 2 m sensor, 1342 days 2002 to 2012) and 3.6 m s-1 (Hintereis, 3026 m, 4 m sensor,
  244 days 2010 to 2012), against 0.63 and 0.62 m s-1 of the package on the same days (ratios 5.1 and 5.8, 5.2 for the Hintereis
  station after a logarithmic reduction to 2 m; daily correlation 0.5 to 0.6). On the Pasterze the summer glacier wind is 3.9 to 4.4 m s-1
  (Greuell and Böhm 1998, fig. 1). The band wind is the unit's package wind times `glacier_wind_factor` (default 1, the package as is;
  the Oetztal runs use 5.1); the factor is a property of the reanalysis over steep terrain, set per region. The script
  `data/processed/glacier-flux/stationwind.py` (not in git) computed the ratios.

Result on the Oetztal (`docs/validation.md`, "turbulent heat flux in the radiation glacier model"): with the glacier wind the term
supplies about 400 mm w.e. per year of the HEF melt, but its share does not grow with the warming (the stability factor flattens `H`
above about 6 K, the faster retreat removes the tongues), so the recalibrated model stays well short of the observed warming
response; not adopted, off by default.

Checks (tests in `turbulent.rs`, `glacier.rs`, `glacier_config.rs`): the neutral coefficient and the sensible heat of Braithwaite (1995)
fig. 1 (z0 = 0.17 mm, 90 kPa, 9 m s-1, 10 K: 189 W m-2; here 182 W m-2 with the ideal-gas density at 10 C, within 5 %); the stability
factor of eq. 12 at the mean conditions of his table 3 against the ratio of his log-linear to log-profile means (0.75 against 0.74 on
Nordbogletscher, 0.85 against 0.84 on Qamanarssuaq); signs (warm air heats, dry air evaporates, humid air condenses); the Monin-Obukhov
and Richardson coefficients reach the neutral one in strong wind; energy closure (ice melt times `L_f` equals eq. 3 plus `H + LE`, vapour
times `L_v` equals `LE`; the pack's energy closes every day); mass closure of the glacier over 15 years for both retreat methods and on
days when the evaporation exceeds the melt; the basin water balance with the term over 25 warm years; without the term every layer is
bit-identical to the code before (hashes of runs recorded on that code), and the CLI output of the current model and of R2 s1 is
byte-identical.

### Initial thickness shaped by the slope

`ThicknessShape::Slope` (`glacier_thickness_slope = 1`, `--glacier-thickness slope`) spreads the volume-area volume of every outline
(Bahr et al. 1997, unchanged) over its bands in proportion to `1 / sin(slope)`, the shape of the perfect-plastic shallow-ice relation
`h = tau / (f rho g sin alpha)` (Haeberli and Hoelzle 1995, Annals of Glaciology 21, 206-212; applied band-wise along flow lines by
Linsbauer et al. 2012, J. Geophys. Res. 117, F03007) with one basal shear stress per glacier; band slopes below 5 degrees count as
5 degrees (my choice). Flat tongues get thick ice and steep upper slopes thin ice, where the plastic profile over the elevation
range made the tongue thinnest.

### Start geometry

The glacier state starts at the first simulated day, but outlines are of one date (RGI 7.0: about 2000). A run
from 1961 on the 2000 outline begins about 26 % too small (Oetztaler Ache: 98.6 against 133.9 km2 in 1969) and
loses its low, most negative bands too early. The pipeline (`pipeline/glacier_inventory_download.py`,
`[sources] glacier_inventories`, `[glaciers] inventories` in the country file) builds band tables per dated
inventory under `glaciers/inventory-<year>/units-N/`; `[calibration] glacier_start_inventory = <year>` picks the
one for the calibration. Austrian Glacier Inventories GI 1 (1969), GI 2 (1998), GI 3 (2006), GI 4 (2015),
PANGAEA 10.1594/PANGAEA.844983 / .844984 / .844985 / .887415, all CC BY 3.0 (license field checked 2026-11-23);
Austria only. The inventory areas inside the catchment also check the modelled area in `--glacier-series` (final
run of the glacier fix: 117, 109 and 98 km2 in 1998, 2006 and 2015 against 114, 102 and 82; after the glacier physics 97, 86 and
74: too fast before 1998, too slow after 2006).

**Surface of the inventory date.** The bands take their elevation from the terrain model (BEV ALS DTM, state flights of
the 2010s), but an old outline covers ice whose surface lay far higher: the tongues have thinned by up to 150 m since
1969. On the terrain model's surface the 1969 Hintereisferner had 1.18 km2 below 2,700 m, against 0.35 km2 in the WGMS
band areas of 1965 to 1975 (Fluctuations of Glaciers 2026-02-10, `mass_balance_band`), and its tongue melted at the
temperatures of the ground it left. `upstream-cli glaciers --surface-later GRID` raises every band of an outline by the
ice lost until a later inventory (`glacier_layer::surface_lowering_m`): the lost volume is the difference of the
volume-area volumes of the outline's area and of the part of it that is still ice in the later inventory (Bahr et al.
1997), spread over the bands by the delta-h function of the outline's size class (Huss et al. 2010, eq. 1), the inverse
of the retreat the model runs forward. The pipeline builds these tables for the inventories older than `[glaciers]
surface_inventory` of the region (Austria: 2015, the inventory nearest the terrain model's survey; assumed) under
`glaciers/inventory-<year>-surface/`; `[calibration] glacier_start_surface = true` starts from them. Oetztaler Ache: the
bands rise by 23 m on average, the tongues of the Hintereisferner and the Vernagtferner by 150 and 118 m, and the
Hintereisferner keeps 0.52 km2 below 2,600 m (WGMS 0.35). Recalibrated on the raised bands (2026-11-25, docs/validation,
"... Hintereisferner start surface ..."; seed 3 of three adopted): HEF -621 / -1049 against -380 / -1137 mm w.e. in
1963-1992 / 1993-2023 (before -619 / -977), its warming sensitivity -399 against -506 mm w.e. per K (before -360), VF
-142 / -995 against -149 / -875 (before -155 / -929), discharge KGE 0.953 / 0.927. The calibration-period bias of the HEF
stays; the measured precipitation gradient of the Rofental totalisers (4.9 % per 100 m) adds accumulation only to the
Vernagtferner, which lies 233 m above its unit's mean elevation, and is not used. The country model takes the same
correction (`[glaciers] start_surface = true` of the country table, round 2 of 2026-11-25: +20.5 m on average on the
country grid); its glacier donor was recalibrated on the raised bands, but the recorded seed rule picked a seed whose
glaciers shrink faster and the round-8 donor is kept (docs/validation, "Round 2 of the water accuracy"). The country
glaciers lost area too fast (252 against 329 km2 in 2015). The start on 1 January 1950 with the outlines of 1969 explains
only 11 km2 of that; the rest is the mass balance (next two sections, 2026-12-15).

**Geometry before the survey.** The country package starts in 1950, nineteen years before the survey of its outlines.
Observed Austrian glaciers were near balance in those years: geodetic changes of Schlegeiskees, Hornkees,
Schwarzensteinkees, Sulzenauferner, Gepatschferner and Vernagtferner between 1950 and 1971 are small or positive, only the
Hintereisferner lost ice (WGMS, Fluctuations of Glaciers 2026-02-10, doi:10.5904/wgms-fog-2026-02-10). The surveyed
geometry is therefore also the best available estimate of 1950, and the model keeps it until the survey:
`GlacierLayer::survey_year` leaves area, thickness and elevation unchanged at the year ends up to and including that
year; snow, melt, balance and surface type run as usual. Running with a fixed geometry until the inventory date is the
`fixed_geometry_spinup_yr` of the Open Global Glacier Model (Maussion et al. 2019, Geosci. Model Dev. 12, 909-931). The
balance the ice does not take is reported (`GlacierYearEnd::withheld_km3`) and enters the water balance of the season
report. The year comes with the band table (`geometry_held_until` in `glaciers.json`, from `[glaciers] hold_until_survey` of
the country table) or from `--glacier-hold-until YEAR`; without it nothing changes.

The alternative, a start state from which the model melts down to the surveyed geometry (`glacier_start.rs`,
`upstream-cli country glaciers --match-date`; inverse initialisation as in Eis et al. 2019, The Cryosphere 13, 3317-3335, with the
Little Ice Age outlines of Fischer et al. 2015 as the largest extent), was built and is not used: it needs 700 km2 and
38.8 km3 in 1950 against 542 km2 and 26.9 km3 at the survey, a loss that no observation supports. It only hides the
balance error in ice.

**Precipitation factor per glacier.** One parameter set, calibrated in one catchment, gives the country's glaciers balances
that are up to about 1 m w.e. per year off. Glacier models without a balance record per glacier fit a precipitation factor per
glacier to an observed change, before any melt parameter (Huss and Hock 2015, Front. Earth Sci. 3, 54, section 4.1.2, range
0.8 to 2.0). `glacier_balance_fit.rs` does so with the area of a later inventory: for every outline of at least 1 km2, and for the
smaller ones together per mountain group, it bisects the factor until the modelled area on 1 October 1998 is the part of
the 1969 outlines that is still ice in the inventory of 1998. The factor multiplies all precipitation on the bands of
the glacier (`precipitation_factor` column of the band table, CPU and GPU) and adds water to the basin. The pipeline step
`glacier_balance` (`[glaciers] balance_inventory`) writes the table under `glaciers/inventory-<start>-surface-balance-<year>/`; rerun
it after the glacier donor or the forcing changes. The inventories after 1998 and all balance series stay for validation.

Result on the country (`docs/validation.md`, "Country glaciers from 1950"), area in km2 on the country grid:

| Variant | 1969 | 1998 | 2006 | 2015 | 2022 |
|---|---|---|---|---|---|
| Inventories | 544 | 470 | 413 | 329 | 285 |
| Before | 450 | 338 | 297 | 252 | 215 |
| Held until 1969 | 542 | 376 | 320 | 263 | 223 |
| Held, factor per glacier (used) | 542 | 450 | 400 | 339 | 291 |

The factors in use must be those of the present weather and donor. Those of 2026-12-16 were not: with the rain day of 2026-12-18, the
later donor set and the corrected unit temperatures of 2026-12-26 they left 374 km2 in 2015 where the survey has 310. Fitted again: 449,
400, 339 and 284 km2 in 1998, 2006, 2015 and 2022 (survey 450, 399, 310 and 278; ice inside the outlines of 1969, therefore other
survey values than in the table above), mean factor by area 1.26 instead of 1.35 (validation entry 2026-12-26-14).

A donor calibrated on this table gains 0.01 to 0.03 KGE in the Oetztal and at Innsbruck but loses ice area and balances after
1998, so the stored donor stays (validation entry 2026-12-16; recipe in `docs/modules/calibration.md`, "Glacier donor"). The drop
at Tumpen on the 10 km map is the outlet the gauge is scored at (882 against 786 km2); on the 5 km map, with the right outlet, it
has 0.899 / 0.920.

The fit does not cure the weak response to warming: in 2016-2023 the modelled balances lie 75 to 655 mm w.e. per year above
the observed ones at nine of the ten glaciers with series (Hallstaetter Gletscher 387 below).

### Geometry that keeps its tongues

Until 2026-12-16 the country's glaciers responded too weakly to warming, and the cause was their geometry, not their melt.
With the outlines and surfaces of the inventories of 2006 and 2015 held fixed, the same melt factors and precipitation
factors reproduce the measured balances of the Hintereisferner and the Pasterze; with the modelled geometry of the same
years they do not. Two errors added up. The start thickness grew from the terminus to the top (plastic profile), so the
tongues were thinnest; and a band kept its full area until its last ice had melted, so the tongues vanished as a
whole while the upper bands never narrowed. A glacier without its tongue has a higher mean elevation and a less negative
balance: the warming was hidden by ice that had disappeared too early.

Three changes, all for the country's glaciers:

- **Thickness from mapped ice** (`glacier_thickness.rs`; `upstream-cli glaciers --volume-scaling C,GAMMA
  --thickness-profile CSV`; `[glaciers] volume_scaling`, `thickness_profile` of the country table). The band table carries
  `thickness_m`. Volume per outline: `V = 0.0285 A^1.357` (km3, km2; Chen and Ohmura 1990, IAHS Publ. 193, 127-135, fitted to
  glaciers of the Alps) instead of the global scaling of Bahr et al. (1997). Thickness by normalised elevation: the mean
  profile of the 267 Austrian glaciers of at least 0.2 km2 in the calibrated ice thickness of Helfricht et al. (2019, Front.
  Earth Sci. 7, 68), thin below the headwalls (0.65 of the mean) and thickest at three quarters of the way down (1.12),
  `regions/austria/glacier_thickness.csv`. The surface of the inventory date uses the same volumes.
- **Bands that narrow** (`GlacierParams::band_area_exponent`, `glacier_band_area_exponent` of the parameter file; 0 = off).
  While the ice of a band is below the volume of its survey, its area is `A = A_s (V / V_s)^p` and its surface sinks by the
  change of its maximum depth. This is the change of width of a valley cross-section, as in Huss and Hock (2015, Front. Earth
  Sci. 3, 54, section 3.3), who assume a parabolic bed (`p = 1/3`); `p = 1/2` is a triangular one. The mapped thickness,
  lowered evenly within bands of 50 m, gives 0.1 to 0.2 after the loss of one fifth of the volume and 0.4 when one fifth is left.
- **The smallest factor for an unchanged outline** (`glacier_balance_fit.rs`). Two glaciers have the same outline in 1969 and
  1998. Every precipitation factor from some value on keeps such an outline, and the fit took the upper bound of 2.0, so
  their ice grew through the 21st century. They now take the smallest factor that keeps the outline.

A fourth option stays off: `GlacierParams::even_thinning` (`glacier_even_thinning`) spreads a share of the volume change evenly over
the glacier and the rest by the delta-h function of Huss et al. (2010). Measured elevation changes of Austrian glaciers (WGMS,
`change_band`) support a share of 0.43 before 1995 and 0.20 after; on the calibration glaciers it does not help.

The exponent was chosen on four glaciers (Hintereisferner, Vernagtferner, Stubacher Sonnblickkees, Goldbergkees) and judged on
seven others with at least 15 years of balances; the melt factors, the melt threshold, the gradients, the firn and the limits of snow and rain were tested one at a time on
the new geometry and stay as calibrated (docs/validation, "Response of the glaciers to warming"). Tools: `upstream-cli country
glaciers --variants` (parameter sets and futures), `pipeline/glacier_response.py` (comparison with the WGMS series),
`pipeline/glacier_geodetic.py` with `--geodetic` (factor from the measured balance of 2000 to 2019 instead of the area of 1998;
not used: tested with the volumes of the Alps it gives 421 km2 in 1998 against 450 observed).

### Accumulation by elevation

The precipitation of a glacier is the same on all its bands, but for the small gradient. Against the balances per elevation band of the WGMS
the uppermost 30 % of a glacier gain too much: 9 of 11 glaciers, on average 493 (three calibration glaciers) and 382 mm w.e. a year (eight others).
That part outlasts the warming. The cause is the summer, not the winter: the model has less winter snow at the top than measured
(1,162 against 1,310 mm w.e.) and loses far less of it (845 against 1,389).

**Option, off:** `[glaciers] accumulation_profile` (`country glaciers --fit-date --accumulation-profile CSV`) spreads the snow of every outline by
relative elevation before its factor is fitted; `glacier_thickness::profile_accumulation` keeps the mean, so no snow is added.
`regions/austria/glacier_accumulation.csv` is the measured over the modelled relative winter balance of the Hintereisferner, Vernagtferner and Goldbergkees
(`pipeline/glacier_accumulation.py`, 78 glacier years): 0.83 at the top, 1.09 at half the elevation range, 0.78 at the terminus. It improves
the annual and summer balances per band and makes the winter balances per band and the score of the calibration glaciers worse. It takes
snow from bands that already have too little and so hides the missing summer loss. It was not adopted.

Tested in the same entry and not adopted (docs/validation, "Glacier balance by elevation"): a precipitation factor for the winter only, a melt
factor per glacier with a given precipitation factor, a lower melt threshold of the snow on the glacier (`snowmelt` of `--variants`), and the
factor from the outlines of 1998 and 2006 and the geodetic balance together.

### Feedbacks of the ice surface

`upstream_sim::glacier_feedback` multiplies the degree-day factor of bare ice by up to three factors: darkening with the loss of the last five
years, darkening within the season (dust and debris; Oerlemans et al. 2009, J. Glaciol. 55(192), 729-736), and the loss of the cold air
layer as a glacier shrinks and breaks up (Shaw et al. 2025, Nat. Clim. Change 15, 1212-1218). **Not adopted, off:** the darkening makes the
annual balances worse on calibration and held-out glaciers; the fragmentation helps the held-out glaciers, but the calibration glaciers do not select it, the gain does not stand a
leave-one-out test, and it changes the ice of 2100 by 1 to 4 % of the ice of 2017. The energy-balance donors were tried on the new geometry as well
and respond less to warming than the degree-day donor. Only `country glaciers --variants` sets the factors (`dark`, `season`,
`recouple`); no parameter file does, and the GPU path refuses them. Numbers, and the biases that remain (balance from 2016 on, above all 2022; too much ice in
2100): docs/validation, "Response of the glaciers to warming".

## Glacier data and pipeline

Source `rgi7` (`[sources] glaciers = "rgi7"` in `regions/<country>/region.toml`), step `glaciers` of
`pipeline/build_region.py`:

1. `pipeline/rgi_download.py`: RGI 7.0 vector outlines. The NSIDC original (NSIDC-0770) needs an
   Earthdata login, so the pipeline uses the Copernicus Climate Data Store copy "Glaciers
   distribution data from the Randolph Glacier Inventory for year 2000" (`insitu-glaciers-extent`,
   version `rgi_7_0`, product `vector`, DOI 10.24381/cds.553f1387; same CDS account as ERA5-Land).
   **Licence: CC BY 4.0** on the CDS catalogue entry (`license` field, 2026-11) and in the RGI user
   guide section 1.3 (attribution: RGI 7.0 Consortium 2023, doi:10.5067/f6jmovy5navz). The outlines
   may ship with attribution.
2. `pipeline/rasterize_glaciers.py`: outlines to a uint32 index raster on the terrain grid
   (`glaciers/glacier-grid.bin/json`; format conversion only).
3. `upstream-cli glaciers <units_dir> --dem ... --glacier-grid ... --out ...`
   (`glacier_cmd.rs`, `glacier_layer::aggregate_cells`): intersects the raster with the unit labels,
   cuts every (unit, outline) into elevation bands of `band_m` (default 50 m, `[glaciers] band_m`)
   from the terrain model and writes `glaciers/units-N/glacier-bands.csv`
   (`unit,glacier,elevation_m,area_km2,outline_area_km2[,thickness_m]`) plus `glaciers.json` with
   the hydrological year start. No table is written for a catchment without ice.
4. Thickness is computed in Rust when the run starts (see above), never in Python.

Observed mass balance for calibration and validation (`pipeline/pangaea_balance.py`, PANGAEA,
CC BY 3.0, offline, not shipped): Reinwarth et al. 2015, Vernagtferner 1964-2014
(doi:10.1594/PANGAEA.854639) and Fischer et al. 2013, Hintereisferner 1952/53-2010/11
(doi:10.1594/PANGAEA.818898, one dataset per year).

Monthly precipitation of the twelve totalizing gauges of the Rofental (1,900 to 3,080 m; Juen, Kaser and Niedertscheider
2017, PANGAEA 10.1594/PANGAEA.876522 to .876533, CC BY 3.0, supplement to Strasser et al. 2018, ESSD 10, 151-171;
`data/raw/pangaea-rofental-totalizers`, offline only) give the measured precipitation-elevation gradient (4.9 % per 100 m)
and the check of the forcing against the gauges on the glaciers. WGMS band areas and balances (`mass_balance_band`) give
the hypsometry of the Hintereisferner by year.

Not used: Farinotti et al. 2019 thickness (CC BY-NC-SA 4.0, ETH Research Collection
10.3929/ethz-b-000315707) is only an optional offline input through the `thickness_m` column; the
Austrian Glacier Inventory GI 4 (CC BY 3.0, newer outlines) could replace RGI as a second source
name.

### Homogenised precipitation

SPARTACUS daily precipitation is interpolated from the station network of each day, and the network over the upper
Oetztal changed: until 1977 the grid follows the valley station Vent (1,908 m, closed in 1977), from 1979 on denser
and higher stations. The ratio of the forcing to the Obergurgl gauge (GeoSphere station 66, 1,941 m, continuous since
1953) at Obergurgl's unit is about 0.75 before 1978 and 1.12 from 1979 on, while the Vernagtferner winter balance
(WGMS) and the gauge stay level: the forcing is 25 to 40 % too dry over the glaciers before 1979, more in winter than
in summer. Temperature has no such step (June to September forcing minus Obergurgl: -4.66, -4.54, -4.41 and -4.34 K
over 1963-1977, 1978-1992, 1993-2007 and 2008-2023, the lapse rate to the higher units).

`upstream-cli homogenise <forcing_dir> --reference <station.csv>` (`homogenise.rs`, `homogenise_cmd.rs`) corrects
it by relative homogenisation: per unit the ratio of the annual (hydrological-year) precipitation to the reference
is tested with the standard normal homogeneity test (Alexandersson 1986), several breaks by binary segmentation
(Scott and Knott 1974), critical values by simulation, segments of at least five years, breaks before
`--last-break-year` only (default 1990; later breaks would come from the reference itself, whose record
continues as a new station, GeoSphere id 17301, from 1999). Every segment before the last break is scaled to the level of the last segment by
the ratio method (Peterson et al. 1998), separately for October to March and April to September; the scaled
reanalysis years before 1961 take the factors of the oldest segment. The command keeps the original as
`forcing-raw.bin` and records the breaks and factors in `forcing.json`. The pipeline runs it after the forcing
step when the catchment sets `[climate] homogenise_reference = <GeoSphere station id>` (and optionally
`homogenise_last_break_year`); the reference comes from `pipeline/geosphere_daily_download.py` into
`data/raw/geosphere-daily/` (GeoSphere Austria, Stationsdaten-v2 1 d, `klima-v2-1d`, CC BY 4.0, commercial use
with attribution).

The country model does the same valley by valley (`build_country.py`, step `homogenise`, also at the end of the step
`climate`): every `[[homogenise]]` entry of the country table names a reference station and its units (`units` or
`upstream_of_hzb`, the catchment of a gauge), and the command adjusts only those units (`--units`), each from the
unadjusted precipitation, so entries with other references add up (`forcing.json`, `homogenisation.groups`). Austria:
the ten units of the Oetztal above Tumpen against Obergurgl (round 8, 2026-11-25; eight adjusted, winter factors 1.31
to 1.71 before 1968 and 1.21 to 1.40 from 1968 or 1973 to 1978, summer 1.10 to 1.25 and 1.02 to 1.07). `--test-only 1`
screens units without writing: the other high-Alpine valleys against their nearest long GeoSphere station
(docs/validation, round 8) show breaks too, but their references are combined records with station changes of their own
(Galtuer 1989, Brenner 1992, Rudolfshuette and Weisssee 1978), so no independent measurement decides which series moved;
they are not adjusted.

### How to add a region

1. In `regions/<country>/region.toml` set `[sources] glaciers = "<source name>"` and add a
   `[glaciers]` table with `hydrological_year_start = "MM-DD"` (the local balance year start; 10-01 for the Alpine fixed-date system, other glacier regions use other dates, so take it from the regional monitoring programme) and `band_m`.
2. RGI 7.0 is global: the existing `rgi7` source works for any region (the bounding box comes from
   the terrain grid). A different outline source (national inventory) needs one function in
   `pipeline/build_region.py` that writes the same uint32 raster and sidecar JSON
   (`{index, id, area_km2}` per outline) and a new source name; nothing changes in Rust.
3. Add a catchment configuration; `build_region.py` runs `glaciers` after `network`, and
   `calibrate` adds `--glaciers` when a band table exists. Optionally list observed balance series
   under `[[glacier_balance]]` and name the calibration series in `[calibration] glacier_balance`.
4. Check the log line `N bands, M units with glaciers, A km2 of ice inside the catchment` against
   the inventory area.

## Integration proposal (steps 6 to 8 implemented as described above; 1 to 5 see `basin.rs` `SnowLayer`)

1. `land.rs`, `Params` (line 18): add `pub snow_model: Option<crate::snow::SnowParams>`
   (None keeps today's degree-day routine bit for bit, so the existing tests and calibration stay
   valid). Not part of `PARAM_BOUNDS` until calibrated.
2. `land.rs`, `State` (line 143): keep `snow: f64` and add `pub snowpack: crate::snow::Snowpack`
   (or replace `snow` by it, and make `State::total` use `snowpack.water()`).
3. `land.rs`, `Forcing` (line 163): add `pub snow: Option<crate::snow::SnowInput>` (radiation, humidity,
   wind). `precipitation` and `temperature` stay and are authoritative for the degree-day path.
4. `land.rs`, `step_with` snow section (lines 218 to 232): when `params.snow_model` is `Some`, replace
   the block by
   ```rust
   let mut input = forcing.snow.expect("snow forcing required");
   input.precipitation_mm = p;               // after correction: scale p by the two correction factors
   let sf = state.snowpack.step(model, &input);
   f.rain = sf.rain * rain_correction; f.snowfall = sf.snowfall * snow_correction;
   f.melt = sf.outflow;                      // liquid water leaving the pack enters the soil routine
   state.snow = state.snowpack.water();
   ```
   `Fluxes::input()` stays `rain + snowfall`; add `Fluxes::sublimation = -sf.vapour.min(0.0)` and
   `condensation` so the column balance `input - ET - runoff - sublimation = d(store)` closes.
   The correction factors multiply precipitation before the pack call (so SWE sees corrected snow).
   Note `f.melt` becomes the pack outflow, which includes rain passing the pack, so the soil line
   `liquid = f.rain + f.melt` (line 236) must use `f.melt` only (not add `f.rain` again) on this path.
5. `catchment.rs`, `Band` (line 11): add `latitude_deg`, `terrain_factor` and `elevation` for
   `SnowInput::from_weather`; per-band forcing is built from the cell weather lapsed to the band mean
   elevation. `Catchment::step` (line 44) is unchanged apart from the extra forcing field.
6. Glaciers in `basin.rs`: `Basin` gets `pub glaciers: Vec<Option<Glacier>>` (one per unit; units
   without ice hold `None`) and `glacier_params: GlacierParams`; builder `Basin::with_glaciers`.
   The land column of a unit covers the non-glacier area, `1 - area_glacier / area_unit`. In `Basin::step`
   after `land::step_with` (line 183) add
   ```rust
   if let Some(g) = &mut self.glaciers[i] {
       let gf = g.step(&self.glacier_params, &snow_input[i], ref_elev[i]);   // mm over glacier
       let share = gf.area_km2 / reach.area_km2;
       runoff[i] = (1.0 - share) * flux.runoff() + share * gf.runoff;       // mm over the unit
   }
   ```
   (`runoff` is the vector pushed at line 189; apply the same glacier share to `day.runoff`, and
   `day.precipitation`, `day.snow`.) Glacier runoff skips soil and aquifer: it enters the reach of the unit
   (optionally it could recharge the aquifer cell with a fixed share). A once-per-year hook
   `Basin::end_of_hydrological_year()` calls `Glacier::end_of_year`, and the unit's glacier share used for
   next year's weights is refreshed from `Glacier::area_km2`.
7. `basin::simulate*` drivers: call the year-end hook on the day after the last day of the hydrological
   year (1 October start in the Alps; configurable, not hard-coded).
8. Storage accounting: `Basin::storage_mm` adds `Glacier::water_storage_km2_mm() / unit_area_km2` per unit,
   so basin water balance tests cover the glaciers. Ice volume is a slow store; run balance checks over
   full years.

Order of work: (a) steps 1 to 4 with `None` default, validate against `validation.md` (expect lower
snow corrections with `Pellicciotti`/`EnergyBalance`); (b) steps 5 and 6 for glacierised units.

## Data for Austria (offline pipeline, not in this code)

Inputs of the module are bands: elevation, area, mean ice thickness per band per unit catchment.
Licences checked 2026-11 (details in `docs/verification.md`). Rule from AGENTS.md: no non-commercial data in the game.

| Data | Use | Source | Licence (to verify) |
|---|---|---|---|
| Randolph Glacier Inventory 7.0 | outlines, area, ids | NSIDC-0770, DOI 10.5067/F6JMOVY5NAVZ | **CC BY 4.0**: user guide section 1.3 "The RGI may be used freely under the Creative Commons Attribution 4.0 International License with due acknowledgement"; the NSIDC page states only a citation requirement; outlines derive from GLIMS and comply with the GLIMS licence agreement |
| Farinotti et al. 2019 consensus ice thickness | thickness per RGI glacier | ETH Research Collection, DOI 10.3929/ethz-b-000315707, Nature Geoscience 12, 168-173 | **CC BY-NC-SA 4.0** (record's Rights / License field): NOT usable in the shipped game (non-commercial and share-alike); offline calibration only, outputs only where the terms allow, or replace by a thickness estimate of our own (for example volume-area scaling, already in `glacier.rs`) |
| Austrian Glacier Inventory GI 3 (2006) / GI 4 (2015) | national outlines, newer than RGI | PANGAEA, Fischer et al. 2015 (The Cryosphere 9, 753), GI 3 DOI 10.1594/PANGAEA.844985; GI 4 by Buckel and Otto, DOI 10.1594/PANGAEA.887415 | **CC BY 3.0** for both (PANGAEA metadata JSON-LD license field) |
| DEM | hypsometry per glacier | already in the terrain pipeline | per DEM |

Pipeline sketch (Python via `uv`, only converts): intersect glacier outlines with unit catchments,
bin the glacierised DEM cells in 50 m bands, take mean thickness per band from the thickness raster,
write `regions/<region>/glaciers.csv` (unit id, band elevation, area km2, thickness m). Glacier
names or coordinates are never in code.

## Open questions

1. Hydrological year start for the year-end update (1 October used in Alpine practice).
2. Daily recalibration of the Pellicciotti/Hock constants (hourly published). Which calibration target:
   glacier mass balance (WGMS/Austrian records) or runoff only?
3. Glacier area advance (positive balance) is not modelled; acceptable for a century-scale warming game?
4. Delta-h coefficients are for Swiss glaciers (Huss et al. 2010, fig. 3b, verified; samples of 8, 12 and 14 glaciers); keep or refit for Austria from repeated inventories?
5. Should glacier runoff partly recharge the aquifer instead of going directly to the reach? Tested (share
   `glacier_runoff_aquifer_share` of `regions/common/groundwater.toml`, validation entry 2026-12-21-08): negative on
   the Oetztal (low flows rise, overall KGE falls); stays 0.
6. Debris-covered glaciers and avalanche or wind redistribution are ignored (an option for the latter: "Accumulation by elevation").
7. In summer the high ice loses less in the model than measured (top of the glaciers 845 against 1,389 mm w.e.), and so do the tongues. No melt
   law driven by temperature closed the gap without losing the response to warming; radiation on cold days, sublimation and the
   loss of summer snow are open.
8. Outlines below 1 km2 keep too much ice (88 against 63 km2 in 2015): they share one factor per mountain group.
