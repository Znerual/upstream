# 2026-11-24: weather fit with the pair statistics on the GPU (wgpu) against the CPU fit


Branch `research/gpu-weather-fit`. The pair stages of the weather-generator fit (dry co-occurrence,
tetrachoric correlations, masked moments of the wet-amount scores, cross products of the residual
scores) run on the GPU with `wgpu` (crate `sim/upstream-gpu`, f32 kernels with Kahan sums, exact
integer counts, tetrachoric pairs with |rho| >= 0.99 refined on the CPU in f64); everything else
as in the CPU fit. Compared with the unchanged fit (`upstream_sim::weather::fit::fit`) parameter by
parameter at f64 (`cargo run --release -p upstream-gpu --example fit_pairs -- <forcing> --reference
--repeat`, or `--save`/`--compare-with` for the statistics-only runs; that example ran a copy of
the serial fit and was removed when the GPU stages were wired into `fit.rs`, commit 46cae37 has it). GPUs: NVIDIA RTX PRO 2000
Blackwell laptop (driver 580.178.04) and Intel Arrow Lake integrated graphics (Mesa 25.2.8), both
through Vulkan. Details and timings: `docs/research/gpu-compute.md`.

| Case | GPU | Correlation matrices (`p_corr`, `amount_corr`, `other_ceps`), max abs difference | `alpha`, `beta` | Other parameters | Repeat |
|---|---|---:|---|---|---|
| Greimpersdorf, 38 units, full fit | NVIDIA | 1.6e-6 | 8.2e-5, 1.0e-4 | identical | bit-identical |
| Greimpersdorf, 38 units, full fit | Intel | 8.7e-7 | 4.0e-6, 2.5e-5 | identical | bit-identical |
| Country, every 4th unit (304), full fit | NVIDIA | 9.8e-7 | 1.3e-5, 0 | identical | (not repeated) |
| Country, every 2nd unit (608), statistics only | NVIDIA | 1.1e-6 | not fitted | identical | bit-identical |
| Country, every 2nd unit (608), statistics only | Intel | 1.1e-6 | not fitted | identical | bit-identical |

For scale, a different calibration seed (1 against 2, CPU, Greimpersdorf) moves `alpha` by up to
0.074 and `beta` by up to 0.95. Proposed tolerance for `weather fit --gpu`: 1e-5 on the correlation
matrices, 1e-3 on `alpha`, `beta` and `amount_coupling`, every other parameter identical; met in
all cases above.
