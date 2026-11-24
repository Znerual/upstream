# 2026-11-24: parallel calibration: profile, parallel DDS, sequential against parallel (Ybbs at Opponitz, Kamp at Zwettl, north-east zone)

User request of 2026-11-24: make calibration use the CPU cores. Branch `sim/parallel-calibration`; method and use in
`docs/modules/calibration.md`. Machine: 16 cores, 62 GB, shared with other agents (load average 23 to 41 during the
runs), so all wall times carry a noise of perhaps 20 %; at most 8 threads of the measurements ran at a time.

### Profile

Where a model run spends its time (release build, timers around the phases of `Basin::step_weather`, removed again):
the land columns 23 to 47 %, the aquifer solve 24 to 43 %, the routing 7 to 8 %, in Opponitz the one natural lake
34 %; in the Bavarian zone half of each run is the spin-up. The objective, building the model and the input I/O take
under 1 %. Table per catchment in the module doc. Parallel units within a run would gain at most 1.25 to 1.7 times
with 8 threads (the land share by Amdahl, before the cost of a barrier every simulated day); parallel candidates and
parallel seeds were implemented instead. The lake bisection now stops when its bracket no longer changes (same storage
to the last bit; about 9 % of an Opponitz run).

### Bit-identity of the sequential path

Without `--threads` and `--batch` the commands give the parameters of before: a 200-run Opponitz calibration
(parameters and simulated series byte-identical with the binary of main, also with `--threads 4 --batch 1`) and a
24-run calibration of the north-east zone (`params.txt` and `gauges.csv` byte-identical). The sequential Opponitz
seed 2 below reproduces the objective of the donor calibration of 2026-11-24 (0.8925).

### Sequential against parallel DDS, catchments

Layered soil, `kge-logkge-mam7`, 3000 runs per seed, 1963-1992 / 1993-2023, inputs as `build_region.py --steps
calibrate --set soil_layers=true`; runs in `data/processed/<catchment>/pcal/<run>-s<seed>/`. Batch 1 is sequential
DDS; batch 3 ran through the driver (`--seeds 1,2,3 --threads 6 --batch 3`), batch 4 and 8 on 2 threads (the search
does not depend on the thread count).

Ybbs at Opponitz, three seeds per configuration (calibration objective; KGE; validation NSE(log); wall time of the run
with its threads, machine loaded):

| Configuration | Objective s1 / s2 / s3 (mean) | Cal. KGE mean | Val. KGE s1 / s2 / s3 (mean) | Val. NSE(log) mean | Wall time per seed |
|---|---|---|---|---|---|
| sequential (batch 1) | 0.8851 / 0.8925 / 0.8847 (0.8874) | 0.818 | 0.817 / 0.770 / 0.826 (0.804) | 0.586 | 441-507 s, 1 thread |
| batch 3 (driver) | 0.8957 / 0.8873 / 0.8858 (0.8896) | 0.816 | 0.848 / 0.820 / 0.855 (0.841) | 0.692 | 241-264 s, 2 threads |
| batch 8 | 0.8840 / 0.8842 / 0.8859 (0.8847) | 0.809 | 0.830 / 0.827 / 0.857 (0.838) | 0.681 | 225-278 s, 2 threads |

Kamp at Zwettl, nine seeds for batch 1, 3 and 8 (the first three looked like a loss for batch 8, so six more were run),
three for batch 4. "Kept" is the mean over the seed groups 1-3, 4-6 and 7-9 of the best objective of the group, which
is what the three-seed rule keeps:

| Configuration | Seeds | Objective mean (sd) | Range | Kept | Cal. KGE mean | Val. KGE mean (range) | Val. NSE(log) mean |
|---|---|---|---|---|---|---|---|
| sequential (batch 1) | 9 | 0.8727 (0.0066) | 0.8616-0.8829 | 0.8769 | 0.804 | 0.794 (0.648-0.859) | 0.669 |
| batch 3 | 9 | 0.8717 (0.0049) | 0.8649-0.8795 | 0.8734 | 0.801 | 0.791 (0.648-0.852) | 0.676 |
| batch 4 | 3 | 0.8763 (0.0066) | 0.8710-0.8837 | 0.8837 | 0.803 | 0.745 (0.698-0.788) | 0.690 |
| batch 8 | 9 | 0.8721 (0.0106) | 0.8501-0.8866 | 0.8821 | 0.800 | 0.789 (0.717-0.850) | 0.691 |

Findings:

1. **The batch does not change the quality at equal budget.** Over nine Kamp seeds the mean objective of batch 3 and
   batch 8 lies within 0.001 of sequential DDS, and the validation KGE within 0.005; the seed-to-seed range (0.021 in
   the objective, 0.21 in validation KGE) is twenty times larger. At Opponitz the three-seed means differ by 0.003 in
   either direction. The first three Kamp seeds alone suggested a loss of 0.004 for batch 8; the six further seeds
   removed it, so three seeds cannot resolve differences of this size.
2. **Batch 8 spreads more.** The standard deviation of the Kamp objective is 0.011 against 0.007 (one seed ended at
   0.850, below every sequential seed); the best of three seeds was as good as sequentially. The test functions of the
   module doc show the same: batches up to 8 within the seed noise, batch 16 clearly worse.
3. **Why the paths stay close.** A candidate draws the same number of random numbers whatever point it perturbs, so a
   batched and a sequential search use the same random stream and differ only around improvements: the Kamp seed 3 of
   batch 3 ends with 19 of 25 values equal to the sequential seed 3 (and the same scores to three decimals).
4. Validation KGE scatters by up to 0.21 between seeds of one configuration, far more than the configurations differ.

### Sequential against parallel DDS, north-east zone

`country calibrate --zone north-east` (141 units, four gauges, 3000 runs, settings of `build_country.py --steps zones`)
on a snapshot of the country inputs of `sim/country-calibration` taken at 17:50 (`data/processed/pcal-country/`; the
unit donors had been rewritten at 17:35 by round 2 of the country calibration, so the objectives differ slightly from
the entry before); runs in `data/processed/pcal-country/runs/north-east/`. Objective = mean over the gauges of
`kge-logkge-mam7`; validation KGE = mean over the four gauges.

| Configuration | Objective s1 / s2 / s3 (mean) | Val. objective (mean) | Val. KGE s1 / s2 / s3 (mean) | Wall time per seed |
|---|---|---|---|---|
| sequential (batch 1) | 0.8126 / 0.7993 / 0.7928 (0.8016) | 0.7471 | 0.723 / 0.732 / 0.661 (0.705) | 2401-2762 s, 1 thread |
| batch 8 | 0.8104 / 0.7932 / 0.8106 (0.8047) | 0.7587 | 0.704 / 0.730 / 0.704 (0.712) | 827-1042 s, 3 threads |

The zone keeps its quality with batch 8 (mean objective 0.003 higher, best seed 0.002 lower); a seed took 0.28 to 0.35 s of
wall time per run on 3 threads against 0.80 to 0.92 s on 1 thread, 2.9 times faster on average.

### Timings

Scaling of one calibration with the thread count at batch 8 (the same search for every thread count; 400 runs for the
catchments, 160 for the north-east and 64 for the Bavarian zone, inputs loaded once per process and included). Load
average of the machine 19 to 23 on 16 cores during the measurement, about 13 cores taken by other agents.

| Calibration | 1 thread | 2 threads | 4 threads | 8 threads | Best speed-up |
|---|---|---|---|---|---|
| Ybbs at Opponitz (23 units), batch 1 / batch 8 | 48.6 / 47.5 s | 29.6 s | 15.6 s | 18.6 s | 3.1 (4 threads) |
| Kamp at Zwettl (27 units) | 35.8 s | 18.9 s | 9.9 s | 11.4 s | 3.6 (4 threads) |
| North-east zone (141 units) | 75 s | 45 s | 21 s | 22 s | 3.6 (4 threads) |
| Bavarian zone (226 units) | 97 s | 50 s | 28 s | 23 s | 4.2 (8 threads) |

Up to 4 threads the gain is close to the thread count (3.1 to 3.6); beyond, the other agents' processes left no free
cores, so 8 threads ran on about 4. The work per run does not grow with the threads (batch 1 and batch 8 on one thread
take the same time), and the coordination is one channel message per model run of 0.1 to 1.5 s, so on free cores the
gain should continue to the batch size; this could not be measured on the shared machine.

Whole calibrations (three seeds, 3000 runs each), as measured above:

| Calibration | Before: three seeds side by side, 1 thread each | Parallel | Threads |
|---|---|---|---|
| Ybbs at Opponitz | 507 s (slowest seed) | 285 s (`--seeds 1,2,3 --threads 6`, batch 3) | 3 / 6 |
| Kamp at Zwettl | 377 s | 228 s (the same) | 3 / 6 |
| North-east zone | 2762 s | about 1000 s per seed on 3 threads; three seeds at once on 9 threads | 3 / 9 |

On the loaded machine the parallel driver halved the wall time of a donor with twice the threads. Profile-based
estimate for a free machine: the Bavarian zone (2.2 to 2.4 h per seed sequentially) takes about 45 to 50 minutes for all
three seeds with `build_country.py --steps zones --zone bavarian-molasse --threads 9` (3 threads and batch 3 per seed).

### Recommendation

- Donors: `build_region.py <catchment> --steps calibrate --variant <v> --seeds 1,2,3 --threads T`; the seeds run at
  once with batch ceil(T / 3). Zones: `build_country.py --steps zones --threads T` (all seeds of all zones at once).
- Up to batch 8 keeps the quality of sequential DDS at the same budget; larger batches were not tested on the model
  and lost on the test functions. Keep the three seeds: batch 8 spreads more between seeds.
- The parameters depend on the seed and the batch, not on the thread count. The driver's default batch follows the
  budget (the threads per run), so pass `--batch` to reproduce a calibration on another machine; the batch is in the
  log line of the objective.
- Without `--threads` everything stays sequential and bit-identical to before.

Open points: parallel units within a run not implemented (estimated at most 1.25 to 1.7 times; worth it only if a single
very large model run must get faster, for example the country spin-up). The speed-up beyond 4 threads is unmeasured on
a free machine. The Bavarian zone calibration was timed (64 runs), not rerun in full. The aquifer solve is now the
largest serial cost of the zones (35 to 43 %) and the spin-up half of a Bavarian run; both are candidates for serial
speed-ups that would not change the search.
