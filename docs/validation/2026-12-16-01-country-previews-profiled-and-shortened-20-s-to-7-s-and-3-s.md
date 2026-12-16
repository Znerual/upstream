# 2026-12-16: Country previews profiled and shortened: 20 s to 7 s and 3 s, seasons on the CPU everywhere, one flood record

Branch `sim/country-gpu` (from main `9cd3b3a`). A preview of the country package (1,216 units, 24 members, two ensembles
of four seasons) took 13 to 14 s on either path by the last entry, and the GPU was no faster than the CPU.

**Profile first** (sampling profiler and timers, not committed). The suspected cause, the CPU water system with its daily
waits for the GPU, was one part of four:

| Part of the first preview of a game year, GPU path, about 18 s | Time |
|---|---:|
| Forming 74 years of warmed weather on one thread (24 members read at most 96 of their about 300 seasons), copied for every preview (0.8 GB) | 4 s |
| The ensemble without the action, the same for every action of a season | 6.4 to 7.9 s |
| The ensemble with the action: CPU part of the days | 4.7 to 6 s |
| The same: waiting for blocks on the GPU | 1.2 to 1.6 s |

**Changes**: weather formed when a member reads it; the reference ensemble kept under the hash of the basin, the weather and
the configuration; blocks of 31 days computed on the GPU while the members run the CPU part of the block before; one queue for
both ensembles on the CPU path; totals instead of the record of every claim in the allocation of a member; 18 instead of 55 weir
evaluations per lake and day; the natural reference of the ecology on a thread of its own; weather after the record
generated on all threads. The seasons, the spin-up and the flood record run on the CPU on every machine.

**Timings** (`season_bench`, old and new binary in turn, three rounds of one first and two later previews after four
seasons; 6 performance cores of an Intel Core Ultra 7 265H, NVIDIA RTX PRO 2000 laptop GPU; load 8 to 18 from other work):

| Package | Path | First preview, before | now | Later preview, before | now | Peak memory, before | now |
|---|---|---:|---:|---:|---:|---:|---:|
| Country | CPU | 20.1 to 23.6 s | 9.2 to 11.3 s | 13.9 to 19.9 s | 4.6 to 7.3 s | 3.3 GB | 2.2 GB |
| Country | GPU | 14.7 to 17.0 s | 7.2 to 10.1 s | 10.3 to 13.4 s | 2.9 to 5.0 s | 4.9 to 5.0 GB | 3.0 to 3.2 GB |
| Greimpersdorf | CPU | 0.65 to 0.76 s | 0.31 to 0.44 s | 0.53 to 0.60 s | 0.14 to 0.22 s | 101 MB | 62 MB |
| Greimpersdorf | GPU (178, now 200 members) | 1.8 to 3.2 s | 1.1 to 1.6 s | 2.0 to 3.0 s | 0.5 to 0.8 s | 650 MB | 500 MB |
| Opponitz | CPU | 0.41 to 0.46 s | 0.26 to 0.27 s | | | 66 MB | 42 MB |
| Opponitz | GPU (200 members) | 1.4 to 2.4 s | 0.9 to 1.2 s | | | 500 MB | 360 MB |

A country season took 0.94 to 1.13 s on the CPU path and 1.06 to 1.56 s on the GPU path; now 0.69 to 1.12 s whatever the
path (the second thread needs a free core). Ybbs seasons: 0.02 to 0.03 s as before on the CPU path, 0.04 to 0.13 s before on
the GPU path.

After 297 seasons (spring 2024, weather from the generator) a first preview of the country took 20.8 s on the CPU path and the
later ones 16.3 to 16.8 s; now 11.9 s and 4.9 to 5.4 s, on the GPU path 10.1 s and 4.0 s. The mean of the 297 seasons went
from 1.30 to 0.92 s. Generating the 16 preview years takes 2.9 s on six cores, because the sums of the
low-rank residual field advance eight vectors at a time (one core, 8 years: 7.9 to 4.0 s, same bits).

**Choice of the path**: one benchmark of the preview itself at the end of the load (country 5 to 7 s once, before 12 s or
more). Estimated against measured, first preview of the country, three runs: GPU 9.4, 6.7, 6.9 s against 9.4, 7.2, 7.2 s;
CPU 19.2, 15.1, 15.6 s against 15.2, 15.0, 13.7 s. `auto` takes the GPU on all three packages.

**Equality.** CPU path against `9cd3b3a`: all 297 seasons from 1950 to 2024 of the country (the last one on generated weather) and the previews
after 4 and after 297 seasons have the same hash.
The previews with 24 members have the same bits on the CPU path on all three packages. `save_check compare`: identical
on both paths for Opponitz (300 + 20 seasons), Greimpersdorf (40 + 12) and the country (8 + 4), and the state after the last
season has the same hash with and without the GPU. GPU against CPU (`sim/upstream-gpu/tests/land.rs`): within the
tolerances as before.

Correction, later on 2026-12-16: these hashes cover the outflow of the game's basin, not the natural reference of the ecology. Its
calendar ran a second day ahead after every 29 February, so its flow and the flow indices differed slightly from `9cd3b3a`
from 1952 on. Found by the comparison with main after the merge of the campaign modes and fixed (next entry).

**Flood record.** The GPU path had a record of its own (about 2.5 minutes at the first start of the country). The two records
of the country agree within 1e-7 for the median of 89,984 annual maxima; 9 differ by more than 0.1 %, from three storms. The
fitted flood of 2, 10 and 100 years differs by at most 1.4, 1.5 and 1.5 % (unit 614, 41 km2) and by more than 0.1 % in 7 units; on
both Ybbs packages the maxima agree within 1.3e-6. One record, the shipped one, serves both paths.

**Found on the way.**
- With the hours drawn on the GPU, single storms take another branch of the cascade in f32: over 70 years of Greimpersdorf one
  day of one unit differs by 4.2e-2 of the unit's peak, over 10 years of the country by 1.2e-2 (with the hours from the
  CPU 7.8e-7). The same on `9cd3b3a`; the bound of 5e-5 per day in `docs/modules/gpu.md` holds for the land phase, not for
  such storms. It concerns single members of a preview.
- The natural reference of the ecology runs one calendar day ahead of the game's basin (`Game::step_day`). Not changed.
- A test caught a mistake of the first version of the overlapped blocks: the glaciers' ice came back after the season's values
  were read. Blocks now end with a season and write the ice back before its last day is handed out.
