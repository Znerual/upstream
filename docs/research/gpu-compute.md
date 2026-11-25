# GPU computing for the weather-generator fit

The GPU compute core of the game (land phase, glaciers, hourly step, preview ensembles) followed on 2026-11-25:
`docs/modules/gpu.md`.

Research note and prototype record, 2026-11-24 (branch `research/gpu-weather-fit`). Question from
the user: can the weather-generator fit (`sim/upstream-sim/src/weather/fit.rs`) run on the GPU,
how, how much faster, and what else in the pipeline would benefit.

User decisions taken during the work (2026-11-24): use `wgpu` (WGSL on Vulkan, Metal, DX12) as the
main route, because it also runs on players' machines with AMD, Intel and NVIDIA graphics; no f64
in shaders; deterministic results; a CPU fallback; no CUDA toolkit installed by the agent. Then:
implement it as a workspace crate `sim/upstream-gpu` behind an interface whose CPU reference sits
in `upstream-sim`.

## Result after the wiring (country network, 2026-11-24)

After the parallel CPU fit was merged (factor built once, batched generation, parallel clipping; 474 s for
the 1,216-unit country on 10 threads), the GPU stages were wired into it (`weather fit --gpu`). On the
country network the GPU cut the pair stages from 122 s to 26 s, but the whole fit took 576 s against 474 s
for the CPU run right after it: the Jacobi clipping runs alongside the pair stages and ends later, and the
calibration probes follow; the totals differ by machine load. Parameters were within the tolerance
(correlations 1.2e-6, `alpha` and `beta` 3e-8, everything else identical). Validation entry
`docs/validation/2026-11-24-16-country-weather-fit-with-gpu-nvidia-against-the-parallel-cpu.md`. The
sections below are the investigation before the merge, against the serial fit.

## Answers in short

1. **Which parts can run on the GPU.** The per-pair statistics map well onto GPU work: dry-day
   co-occurrence counts (bit-packed `popcount`, exact), the masked moments of the wet-amount scores
   and the residual cross products of the five other variables (all three are `X^T X` products),
   and the tetrachoric root finding of the 740,000 unit pairs (one thread per pair). They are now
   implemented in `sim/upstream-gpu`. **But they are not what makes the country fit slow.** For
   1,216 units they take about 12 minutes on one CPU thread; the whole fit takes about 5 to 6 hours,
   and more than 80 % of that is the calibration of the slow components and of the amount coupling:
   16 generator constructions, each with 12 dense Cholesky factorisations of the 6,080 x 6,080
   residual correlation (about 37 s each), and 1,380 simulated years with a 6,080-dimensional
   triangular matrix-vector product per day (about 5.5 s per year). The second-largest item is the
   cyclic Jacobi eigen-decomposition in `clip_to_correlation` (94 s per 1,216 x 1,216 matrix,
   24 calls, about 38 minutes). The per-unit harmonic regressions are cheap (seconds).
2. **How.** `wgpu` 30 with WGSL compute shaders: MIT OR Apache-2.0, no toolkit, only the graphics
   driver; runs on Vulkan (NVIDIA, AMD, Intel on Linux and Windows), Metal and DX12. f32 kernels with
   compensated sums reproduce the CPU f64 correlations to about 1e-6, deterministic run to run.
   `cubecl` and `cudarc` are permissively licensed too but either add a large pre-release
   dependency or need the CUDA toolkit (NVRTC) and run on NVIDIA only; `rust-gpu` needs a pinned
   nightly compiler. Details below.
3. **Measured.** For the country network (1,216 units, January window of 2,535 days) the four pair
   stages take 60 s on one CPU thread, about 9 to 12 s with rayon on 8 threads, 1.4 s on the NVIDIA
   laptop GPU and about 5 s on the Intel integrated GPU, all including transfer. Fitted parameters
   with the GPU stages differ from the CPU fit by at most 2e-6 in the correlation matrices and by up
   to 1e-4 in the slow amplitudes `alpha` and `beta` (they are found by simulation and amplify the
   difference), on both GPUs; runs are bit-identical to each other.
4. **Recommendation.** For the fit as it is, the GPU pair stages save about 11 of roughly 300
   minutes; rayon on 8 threads saves about 10 of them at no extra code. The large savings are
   CPU-side and keep results bit-identical: compute the Cholesky factors that do not depend on the
   calibrated quantities once instead of 16 times (about -110 minutes), generate the probe years with
   the innovations of many days as one blocked matrix product (the random draws do not depend on
   the state), and replace the cyclic Jacobi sweep by a tridiagonal eigensolver (the parallel-fit
   branch already does the first two and parallelises the clipping). Keep the wgpu crate
   for what is already there and for batched work that tolerates f32 (ensembles of generator runs,
   batched calibration runs); see the last section.

## 1. Where the fit spends its time

Measured with the unchanged fit on cut-outs of the country forcing and with timings of the dense
kernels (single thread, release build, Intel Core Ultra 7 265H, machine shared with other jobs,
load average about 16 on 16 cores, so absolute times are pessimistic by perhaps 20 to 50 %).

Stage times of the full fit (`calibrate_years` 120) on every fourth unit of the country (304 units):

| stage | 304 units, s | scales with | 1,216 units, estimate |
|---|---:|---|---:|
| trend and seasonal cycle (harmonic regressions per unit) | 1.8 | units | 7 s |
| precipitation tables | 1.2 | units | 5 s |
| precipitation correlation (co-occurrence, tetrachoric, Jacobi clip) | 14.5 | pairs; clip units^3 | 2 min + 19 min clip |
| amount correlation (masked moments, Jacobi clip) | 11.6 | pairs; clip units^3 | 1.6 min + 19 min clip |
| tables of the other variables | 4.5 | units | 18 s |
| factors and residuals (6,080 x 6,080 cross products) | 28.8 | pairs | 8 min |
| slow statistics | 0.2 | units | 1 s |
| calibrating the slow components (7 probes x 120 years) | 477 | units^3 + units^2 | about 2.2 h |
| calibrating the amount coupling (9 probes x 60 years) | 360 | units^3 + units^2 | about 2 h |
| **total** | **900** | | **about 5 h** |

The estimates for 1,216 units come from direct timings at that size:

| kernel at 1,216 units | one call | calls per fit | total |
|---|---:|---:|---:|
| pair statistics of one month (counts, tetrachoric, moments, cross products) | 60 s | 12 | 12 min |
| `clip_to_correlation` (cyclic Jacobi), 1,216 x 1,216 | 94 s | 24 | 38 min |
| Cholesky of the 6,080 x 6,080 innovation matrix | 37 s | 12 per generator x 16 generators | 118 min |
| triangular matrix-vector product, 6,080, per simulated year | 5.5 s | 1,380 years | 127 min |

The fit that ran on the country network in `upstream-domain` reached the amount-coupling stage
after 4.0 hours, in line with this model. The pair statistics are about 4 % of the total.

## 2. Options in Rust

| option | licence (source) | toolkit needed | vendors | f64 in kernels | notes |
|---|---|---|---|---|---|
| `wgpu` 30.0.2 + WGSL | MIT OR Apache-2.0 ([crates.io](https://crates.io/crates/wgpu), [repository](https://github.com/gfx-rs/wgpu)) | none; graphics driver (Vulkan loader, Metal, DX12) | NVIDIA, AMD, Intel, Apple | optional `SHADER_F64` feature, not on Metal, slow on consumer GPUs | the same API the game could use; shaders checked by `naga` (same licence) |
| `cubecl` 0.12.0-pre.2 | MIT OR Apache-2.0 ([crates.io](https://crates.io/crates/cubecl), [repository](https://github.com/tracel-ai/cubecl)) | wgpu back end: none; CUDA back end: CUDA toolkit with NVRTC | wgpu: all; CUDA: NVIDIA | per back end | kernels written in Rust with a proc macro; latest line is a pre-release; large dependency (the Burn project's compute layer) |
| `cudarc` 0.19.10 | MIT OR Apache-2.0 ([crates.io](https://crates.io/crates/cudarc), [repository](https://github.com/chelsea0x3b/cudarc)) | driver API needs only `libcuda.so`; compiling kernels at run time needs NVRTC (toolkit); cuBLAS needs the toolkit | NVIDIA only | yes (slow on this GPU class) | kernels in CUDA C or precompiled PTX; best raw performance on NVIDIA; not usable for players |
| `rust-gpu` (`spirv-std`, `spirv-builder` 0.11.0) | MIT OR Apache-2.0 ([crates.io](https://crates.io/crates/spirv-std), [repository](https://github.com/rust-gpu/rust-gpu)) | pinned nightly Rust toolchain to build SPIR-V | via Vulkan/wgpu: all | as SPIR-V allows | kernels in Rust; build complexity is the main cost |

The whole `wgpu` dependency tree (83 crates) is under MIT, Apache-2.0, Zlib or ISC
(`cargo tree -p upstream-gpu --format "{p} {l}"`); nothing GPL. The Vulkan loader and drivers are
system components, not shipped with the game.

**Determinism.** GPU sums are deterministic as long as every output is accumulated by one thread in
a fixed order and no float atomics are used; the kernels here are written that way. Results are
bit-identical run to run on one device and driver. Across vendors they differ in the last bits
(fused multiply-add contraction is the compiler's choice), as the measurements show.

**Precision.** Consumer and laptop GPUs run f64 at 1/32 to 1/64 of the f32 rate, and f64 is not
available everywhere (`SHADER_F64` is absent on Metal and many integrated GPUs), so the kernels use
f32 only:

- cross products: the inputs are rounded to f32 (relative 6e-8), each chunk of 16 products is summed
  in f32 and the chunk sums are added with Kahan compensation; the host reads both the sum and the
  compensation and forms `s - c` in f64. Measured on the country data, the correlation error
  (1.1e-6) is the same with and without Kahan: it is set by rounding the inputs to f32, not by the
  accumulation over 2,535 days. Splitting each input into a high and a low f32 part (three products)
  would push it below 1e-12 if ever needed;
- co-occurrence counts: integers, exact;
- tetrachoric correlation: the same bisection as the CPU, with `exp`, `sin`, `cos` and `asin`
  evaluated by polynomials in the shader, because Vulkan allows the built-ins large errors (for
  `sin` and `cos` an absolute error of 2^-11) and the Intel and NVIDIA results differed by 2e-4 with
  the built-ins. Near |rho| = 1 the joint probability hardly depends on rho and f32 is not enough
  (errors up to 1e-3 above 0.995); those pairs (about 1 % on the country data) are solved again on
  the CPU in f64. Afterwards the largest difference is 8e-7 (NVIDIA) and 1e-6 (Intel). Option
  `tetrachoric_on_gpu = false` runs the whole root finding on the CPU from the GPU's exact counts,
  which reproduces the CPU fit bit for bit.

**Data transfer and memory.** The 753 MB forcing never goes to the GPU: only the per-month window of
the derived arrays does (dry flags as bits, 0.4 MB; amount scores, 12 MB; residuals, 62 MB for
2,535 days x 6,080 series). The largest result is the 6,080 x 6,080 cross-product matrix (296 MB
with the Kahan compensation). Results larger than the device's storage-binding limit are computed
in row bands, so the kernels also run within WebGPU's default limits (128 MB per binding). Peak
GPU memory is under 0.5 GB, far inside 8 GB.

## 3. The implementation

- `upstream_sim::weather::pairs` (from the parallel-fit branch): the pair stages as plain-array
  functions with one row per unit (`pack_flags`, `joint_counts`, `tetrachoric_matrix`,
  `masked_correlation`, `cross_products`; rayon, bit-identical for any thread count), and on top of
  them the trait `PairStatistics` with the same arguments and `CpuPairs`, which calls them.
  `weather::fit::fit_with(data, options, &dyn PairStatistics)` runs the fit with any
  implementation; `fit` is `fit_with(.., &CpuPairs)`.
- `sim/upstream-gpu` (workspace crate; `wgpu`, `pollster`, `bytemuck`): `GpuPairs` implements the
  trait with three WGSL shaders (`shaders/gemm_nt.wgsl`, `joint_counts.wgsl`, `tetrachoric.wgsl`)
  on the same row-per-unit layout (the 64-bit bit sets of `pack_flags` are read as pairs of 32-bit
  words); a stage that fails on the device is recomputed on the CPU with a warning.
  `AdapterChoice` (`auto`, `nvidia`, `amd`, `intel` or an index from `list_adapters`; software
  renderers such as llvmpipe are never chosen automatically). `compare` holds the tolerance of the
  GPU fit and compares parameter sets in memory or as streamed `params.txt` files.
- CLI: `upstream-cli weather fit <forcing> --out DIR --gpu [--gpu-adapter nvidia|intel|amd|INDEX]`
  (also `weather validate`, which now takes `--threads` as well); without a usable adapter it
  prints a warning and runs on the CPU. `fit.json` records the implementation
  (`pair_statistics`). `upstream-cli weather gpus` lists the adapters.
- Tests (`sim/upstream-gpu/tests/kernels.rs`) run every kernel and a whole fit of a synthetic
  24-unit region on each GPU that is present (NVIDIA, AMD, Intel) against the CPU and check the
  tolerance and the determinism; without a GPU they pass without running anything, so
  `cargo test --workspace` stays green on CI.
- Examples: `pair_kernels` times the stages of one month on a forcing package; `compare_params`
  compares two `params.txt` files against the tolerance; `dense_costs` times the dense linear
  algebra; `list_adapters`.

## 4. Measurements

Pair stages of one month window (January, 2,535 days) of the country forcing, 1,216 units. Wall
time including packing, upload, readback and conversion; the GPU device and pipelines are created
once beforehand (NVIDIA 1.2 s, Intel 0.06 s). rayon on 8 threads.

| stage | implementation | wall time s | max difference to CPU f64 |
|---|---|---:|---:|
| dry co-occurrence 1,216 x 1,216 | CPU 1 thread | 0.17 | reference |
| | CPU rayon 8, bit-packed popcount | 0.03 | exact |
| | GPU NVIDIA RTX PRO 2000 (Vulkan) | 0.03 | exact |
| | GPU Intel Graphics, Arrow Lake integrated (Mesa Vulkan) | 0.04 | exact |
| tetrachoric, 738,720 pairs | CPU 1 thread | 10.7 | reference |
| | CPU rayon 8 | 2.5 to 4.5 | 0 (bit-identical) |
| | GPU NVIDIA, f32 + f64 refinement above 0.99 | 0.19 | 7.9e-7 |
| | GPU Intel, f32 + f64 refinement above 0.99 | 0.30 | 9.9e-7 |
| amount moments 1,216 x 1,216 | CPU 1 thread | 7.9 | reference |
| | GPU NVIDIA | 0.23 to 0.26 | 8.3e-7 (correlation) |
| | GPU Intel | 0.72 to 0.78 | 8.3e-7 (correlation) |
| residual cross products 6,080 x 6,080 | CPU 1 thread | 41.1 | reference |
| | CPU rayon 8, reference loop | 7.0 to 8.3 | 0 (bit-identical) |
| | CPU rayon 8, four columns per pass | 4.4 to 6.0 | 0 (bit-identical) |
| | GPU NVIDIA, f32 Kahan | 0.94 to 1.4 | 1.1e-6 (correlation) |
| | GPU NVIDIA, f32 plain | 0.80 to 0.97 | 1.1e-6 (correlation) |
| | GPU Intel, f32 Kahan | 3.8 to 5.1 | 1.1e-6 (correlation) |
| **sum of one month** | CPU 1 thread / rayon 8 / NVIDIA / Intel | **60 / 9 to 12 / 1.4 / 5** | |

Of the 0.94 s of the NVIDIA cross products, about 0.45 s is the dispatch with the copy of the
296 MB result, about 0.1 to 0.2 s reading it back, and the rest packing and mirroring on the host;
the arithmetic (1e11 floating-point operations) is a small part. On the Intel integrated GPU
reading the mapped result is slow (2 to 3 s for 296 MB). All GPU results were bit-identical between
repeated runs.

Whole fit with the GPU pair stages against the unchanged fit (all parameters compared at f64):

| case | GPU | fit time GPU / CPU s | largest difference: correlations (`p_corr`, `amount_corr`, `other_ceps`) | `alpha`, `beta` | other parameters |
|---|---|---:|---:|---:|---|
| Greimpersdorf (38 units) | NVIDIA | 13.3 / 12.1 | 1.6e-6 | 8.2e-5, 1.0e-4 | identical |
| Greimpersdorf (38 units) | Intel | 16.4 / 13.2 | 8.7e-7 | 4.0e-6, 2.5e-5 | identical |
| country cut-out, 304 units (every 4th unit) | NVIDIA | 1,211 / 994 | 9.8e-7 | 1.3e-5, 0 | identical |
| country cut-out, 608 units (every 2nd), statistics only (`calibrate_years` 0) | NVIDIA | 340 / 669 | 1.1e-6 | not fitted | identical |
| country cut-out, 608 units, statistics only | Intel | 404 / 669 | 1.1e-6 | not fitted | identical |

With `tetrachoric_on_gpu = false` the precipitation correlation is bit-identical to the CPU fit.
The slow amplitudes are found by simulating 120 years for each trial value and solving a linear
relation; a change of 1e-6 in the correlations moves them by up to 1e-4. For scale: changing only
the calibration seed (`FitOptions::seed` 1 to 2, CPU) on Greimpersdorf moves `alpha` by up to 0.074
and `beta` by up to 0.95 (one variable's long-component share jumps between its bounds), so the GPU
differences are about three orders of magnitude below the Monte Carlo noise of these two
parameters.
The proposed tolerance for the GPU fit is therefore 1e-5 on correlation matrices and 1e-3 on
`alpha`, `beta` and `amount_coupling`, with every other parameter identical.

Times for the 38-unit and 304-unit fits are dominated by the calibration, which the GPU does not
touch, so they show no speed-up (the 304-unit difference is load on the shared machine). Without
the calibration, at 608 units, the fit halves (669 to 340 s): the stage with the residual cross
products drops from 124 to 8 s, the precipitation-correlation stage from 306 to 147 s and the
amount-correlation stage from 185 to 156 s; what remains of the last two is mostly the 24 Jacobi
clippings (about 300 s in total), which stay on the CPU.

## 5. Recommendation and effort

- **Pair statistics:** done on the GPU (about 1,300 lines: library 670, shaders 410, tests 140, CPU
  reference 260; plus 750 lines of examples). Worth keeping as
  an option (`--gpu`) because it costs little to maintain: three small shaders behind a trait with
  a CPU reference and tests that compare both. But expect only minutes saved on the country fit; a
  rayon version of the CPU loops gives most of the same gain with one implementation.
- **The real bottleneck, on the CPU, bit-identical:** (1) build the Cholesky factors of the
  residual and amount fields once per fit and reuse them across the 16 calibration probes (they do
  not depend on `alpha`, `beta` or the coupling): about -110 minutes, a small change in
  `generator.rs`; (2) generate the probe years with the innovations of a block of days as one
  matrix product (the random draws do not depend on the state, so they can be drawn first in the
  same order): the 6,080 x 6,080 factor is then read once per block instead of once per day, 5 to 10
  times faster per core and parallel across rows; (3) replace the cyclic Jacobi sweep in
  `clip_to_correlation` by Householder tridiagonalisation and implicit QR (Golub and Van Loan,
  sections 8.3 and 8.4), about 20 times fewer operations at 1,216 units. Together with rayon these
  should bring the country fit from about 5 hours to well under 1 hour. The parallel-fit branch
  (`sim/parallel-weather-fit`, not merged when this was written) does (1) and (2) and runs the
  clippings in parallel, all bit-identical to the serial fit; its own pair functions
  (`weather::pairs`, bit sets with popcount, tiled cross products) are the CPU side that the GPU
  kernels here plug into.
- **GPU for the generator** (batched probe simulations in f32 on the innovation products) would be
  the next GPU step if the CPU work is not enough; it changes the simulated probe weather in the
  last bits, so `alpha` and `beta` would differ from the CPU fit within the tolerance above. Effort:
  about 2 to 3 days, plus a second implementation of the innovation step to maintain. A dense
  Cholesky on the GPU in f32 is not advisable: the residual correlation has eigenvalues down to
  1e-4, and f32 factorisation errors would reach 1e-3.
- **Other pipeline work:** ensembles of generator runs (`weather generate --members N`) and batched
  calibration (many parameter sets of the same basin model run in lockstep) are the natural GPU
  candidates, because both are many independent copies of the same arithmetic. The basin model has
  branches and per-unit state machines (snow, glacier, groundwater), so a GPU port is large (weeks)
  and would duplicate the model; the CPU-parallel calibration branch should be measured first.
- **Players:** the GPU code is not needed in the game today. If it ever is (for example a larger
  region's generator built at load time), `wgpu` is the only option of the four that runs on the
  players' machines without a toolkit.

## Installed and how to remove it

Nothing was installed outside the Rust build: no CUDA toolkit (the user decided against it; none is
present under `/usr/local`). The `wgpu` 30 crates and their dependencies are in the cargo registry
(`~/.cargo/registry`, shared with other projects, about 40 MB of sources) and in `target/`;
`cargo clean` removes the build output. The runtime uses the system Vulkan loader and the installed
NVIDIA (580.178.04) and Mesa (25.2.8, `intel_icd.json`) Vulkan drivers.

## Testing on AMD

On the AMD machine (`ruzickal@10.103.251.187`, not used here) with the RADV (Mesa) or AMDVLK Vulkan
driver: check out the branch, then

    cargo run --release -p upstream-gpu --example list_adapters
    cargo test --release -p upstream-gpu
    cargo run --release -p upstream-gpu --example pair_kernels -- <forcing_dir> --adapters amd
    cargo run --release -p upstream-cli -- weather fit <forcing_dir> --out /tmp/cpu
    cargo run --release -p upstream-cli -- weather fit <forcing_dir> --out /tmp/amd --gpu-adapter amd
    cargo run --release -p upstream-gpu --example compare_params -- /tmp/cpu/params.txt /tmp/amd/params.txt

The tests pick the AMD adapter by PCI vendor ID (0x1002) and compare it with the CPU reference.
