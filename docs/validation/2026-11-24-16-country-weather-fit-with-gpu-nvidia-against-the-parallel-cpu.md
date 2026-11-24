# 2026-11-24: country weather fit with --gpu (NVIDIA) against the parallel CPU fit


Branch `research/gpu-weather-fit` after merging the parallel fit (main 960e3ec). `upstream-cli weather fit
<country forcing, 1,216 units> --threads 10 --gpu --gpu-adapter nvidia` (NVIDIA RTX PRO 2000 Blackwell laptop
GPU, Vulkan, driver 580.178.04) against the same command without `--gpu`, run right after it on the same
machine (load average 6 to 15 on 16 cores in both runs), training 1961-2023. Outputs (summaries only; the
5.6 GB parameter files were deleted after the comparison) in `data/processed/austria-weather-gpu/{full,cpu}/`.

| | CPU, 10 threads | GPU pair stages, 10 threads |
|---|---:|---:|
| fit time (`fit_seconds`) | 474 s | 576 s |
| wall time with reading and writing | 505 s | 606 s |
| peak memory | 9.5 GB | 9.7 GB |
| `params_digest` | 09ddc4ba9c7f5667 (equal to the CPU fit of the parallel-fit branch) | f12bf6ae4eae2fcd |
| precipitation correlation (co-occurrence, tetrachoric) | 14.2 s | 1.9 s |
| amount correlation | 6.8 s | 1.9 s |
| factors and residuals (residual cross products) | 100.8 s | 21.8 s |
| end of the eigenvalue clipping (runs alongside, CPU in both) | 273.5 s | 310.5 s |
| calibration of the slow components and of the coupling | 200 s | 265 s |

The GPU removes about 96 s from the pair stages, but they are no longer on the critical path: the Jacobi
clipping of the 24 unit-by-unit matrices runs alongside them and ends later, and the calibration probes
(CPU in both runs, no pair statistics) follow. The remaining differences of the totals are load on the shared
machine (the calibration, identical code, took 33 % longer in the GPU run).

Parameters, GPU against the CPU `params.txt` of the parallel-fit branch (streamed comparison of the single-
precision text, `cargo run --release -p upstream-gpu --example compare_params`):

| Field | Values | Differ | Max abs difference | Tolerance |
|---|---:|---:|---:|---:|
| `p_corr` | 17,743,872 | 13,584,392 | 7.7e-7 | 1e-5 |
| `other_ceps` | 443,596,800 | 382,241,354 | 1.15e-6 | 1e-5 |
| `amount_corr` | 17,743,872 | 14,681,856 | 6.0e-7 | 1e-5 |
| `alpha` | 6 | 3 | 1e-8 | 1e-3 |
| `beta` | 6 | 1 | 2.8e-8 | 1e-3 |
| every other field (including `amount_coupling` 0.70) | | 0 | 0 | identical |

Within the tolerance of `weather fit --gpu`. The test
`a_fit_with_the_gpu_pair_stages_is_within_the_tolerance_of_the_cpu_fit` (synthetic 24-unit region, every GPU
present) passes on the NVIDIA and the Intel GPU and checks that repeated GPU fits have the same digest.
