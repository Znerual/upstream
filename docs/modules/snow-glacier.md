# Snow and glaciers (roadmap module 5, part 1)

Status: implemented as stand-alone modules `sim/upstream-sim/src/snow.rs` and
`glacier.rs`; not yet wired into `land.rs`, `catchment.rs` or `basin.rs`. This page lists the
equations, parameters, data needs and the exact integration points.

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
  `Retreat::DeltaH(class)` (Huss et al. 2010, HESS 14, 815-829, eqs. 1 to 3; coefficients for large,
  medium and small Swiss glaciers) or `Retreat::VolumeArea { gamma }` (Bahr et al. 1997, JGR 102,
  20355-20362, `V = 0.034 A^1.375`, used relatively). Mass is conserved exactly; bands whose ice runs
  out disappear and the remaining loss moves to the other bands. No advance into lost bands; gains
  thicken uniformly.
- Helpers: `bahr_volume_km3`, `bahr_area_km2`, `DeltaHClass::{from_area_km2, dh}`.

Tests (`cargo test -p upstream-sim`, 72 pass in total): mass closure of the pack for all four
melt models over 10 years; energy closure of the energy balance; non-negative stores; Pellicciotti
hourly worked example (3.07 mm/h at T 5 C, G 500 W/m2, albedo 0.4) and Hock constants; more melt at
equal temperature with more radiation; cold pack must warm before melting; liquid holding; albedo
decay and reset; glacier water balance (snow + ice storage versus fluxes) over 15 years for both
retreat methods and both snow models; area shrinks under sustained negative balance; ice melts only
when the snow is gone; ice melt versus the published formula; Bahr volume-area reference
(10 km2 holds 0.81 km3); delta-h functions about 0 at the top and 1 at the terminus; delta-h removes
exactly the mass change.

## Integration proposal (no edit to `land.rs` or `basin.rs` was made)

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
5. Should glacier runoff partly recharge the aquifer instead of going directly to the reach?
6. Debris-covered glaciers and avalanche or wind redistribution are ignored.
