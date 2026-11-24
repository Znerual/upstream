# Weather after the record: generator or emulator

Decision record for design roadmap item 9 (section 5.1). Status: decided for now, 2026-11-23.

## Question

The record ends in 2023. The user decided that later weather is simulated, not resampled.
Two routes: (A) a multi-site stochastic daily weather generator trained per region on the forcing
package (1950-2023, all units, six variables), conditioned on season and a large-scale state;
(B) an ML atmosphere emulator (ACE2, NeuralGCM) or a physics model (SpeedyWeather.jl) run as a
sidecar, with statistical downscaling to the units.

## Decision

Default: (A), in Rust (`sim/upstream-sim/src/weather/`). A documented interface
(`MonthConditioning`, `ClimateChange`) lets an emulator later drive it with monthly large-scale
anomalies and the climate layer with warming. (B) stays optional.

## Evidence

| Criterion | Generator (A) | Emulator sidecar (B) |
|---|---|---|
| Speed | about 10 ms per simulated year for 38 units (release build); a season is instant | ACE2 about 1 min per year on an H100 (reported), consumer GPU 1-8 min per year (estimate, not measured); SpeedyWeather T63 about 4-10 s per year per CPU core but low regional realism |
| Determinism and seeds | exact, same seed same weather, state is a few hundred floats | GPU float non-determinism, drift risk over decades, no land inputs |
| Local statistics at 5 km | reproduces unit-level wet-day frequency, spells, extremes, inter-site correlation by construction (validation.md) | 1 degree output needs downscaling and bias correction, which is itself a generator |
| Climate change | pattern-scaled deltas (`pgw.rs`); no new circulation response | can carry CO2 and SST response; ACE2 authors caution that SST and CO2 sensitivities are not fully realistic |
| New physics | none: variability is statistical, circulation changes are not simulated | yes in principle |
| Licences | all code written here from published equations | ACE2 code Apache-2.0 and the ACE2-ERA5 checkpoint (about 1.8 GB) carries `license: apache-2.0` on its Hugging Face card (checked 2026-11-23; the card says research tool, not for operational prediction); NeuralGCM code Apache-2.0 and weights CC BY-SA 4.0; SpeedyWeather.jl EUPL-1.2. Training data ERA5 has its own Copernicus terms. |
| Inputs | the region's forcing package | SST and sea-ice scenario, CO2, orography masks; Python/PyTorch (ACE2) or Julia runtime |

ACE2, NeuralGCM and SpeedyWeather were not installed: the frameworks are large, and the numbers above are
from `docs/research/languages-runtime.md` and the model cards. The consumer-GPU speed is unmeasured.
An emulator run needs about 2 GB weights, a CUDA GPU with at least 8 GB and the PyTorch stack; it
cannot be shipped in the game loop, so it would be an offline or background sidecar.

Method literature behind (A): Richardson 1981 and Wilks 1999 (multivariate AR(1)), Wilks 1998 and
Bardossy and Plate 1992 (multi-site censored Gaussian occurrence and amounts), Rajagopalan and Lall
1999 and Brissette et al. 2007 (k-nearest-neighbour resampling, the alternative considered),
Hosking and Wallis 1987 (tail), Katz and Parlange 1993 and Hansen and Mavromatis 2001 (slow
modulation of a daily generator), Yuan et al. 2021 and Nguyen et al. 2024 (generators conditioned on
climate change, from `divergence.md`).

Why not k-NN of whole-basin days: coherence is perfect, but the record has 74 years of days: no
extremes beyond the record, no low-frequency control, and the user asked for simulated weather.
The parametric generator extrapolates its tails (generalised Pareto) and has an explicit slow state.

## Role of an emulator later

1. Run offline for a scenario (SST, CO2), take monthly basin-scale anomalies of temperature and
   precipitation.
2. Convert them with `Generator::anomaly_to_score` (physical anomaly divided by the training
   standard deviation of the monthly mean) and pass as `MonthConditioning` per month: the
   generator then produces the daily weather inside that month, with the right local structure.
3. Statistical consistency check: monthly emulator anomalies should have the training variance;
   otherwise rescale.

## Training cost

Training is offline and scales with the square of the number of units (pair statistics, the
`(5 units)^2` residual correlation) and partly with its cube (matrix factorisations). The fit runs in
parallel with results identical to the serial fit: 38 units in about 7 s, 300 units in 90 s instead of
12 minutes, 600 units in 4.5 minutes instead of 51, and all 1,216 units of Austria in 26 minutes on 10
threads instead of about 5 hours serially (extrapolated; a serial run had not finished after 6.5
hours); measurements in `docs/modules/weather-generator.md`, "Fit cost".

## Open points

- Circulation change (storm tracks, blocking) is not in a generator; only mean warming, heavy-day
  scaling and an optional wet-day frequency change.
- Emulator drift and consumer-GPU speed: unverified.
