# Resume: game/irrigation-supply-4 (fourth round of the irrigation)
Evidence note 674fbacc (docs/research/irrigation-record.md, sections 13 to 15), choices on offline runs 1751ed19 (15.1), small supplies in two forms (15.2), criteria in section 16. All repairs are in; main 4aa0f96c is merged.
Stopped on 2026-12-29 at 09:41 for a shutdown of the machine. Scratch: data/logs/irrigation4 (not tracked).
Done: criteria (m2), old saves of rounds 2 and 3 load (r3/resume*.log), references of main (main-refs), a first set of the branch (refs, scen: passive runs hold, scripted runs do not, see below), package austria-5km (largest memory of export_well_limits 5.79 million kB, rss.log),
one campaign on austria-5km to 2100, passive, seed 1 (run5km, run5km.log; not evaluated yet).
Not done, a slip in the scripts: the time log was edited while it was written, so pairs 2 to 6 of the play time are lost and refs5.sh waited for ever. Tests, packages, references and scenarios after the last code change have NOT run.
Why the references must be played again: the script built about 1,000 useless wells for house wells that ran dry; since the commit "shortages of house wells count apart" it looks at the works alone. The new test for it in water.rs has never run.
Continued on 2026-12-30:
- Step 1 done: t2.sh ends with exit 0 (41 tests, test2.log), the new test of water.rs among them.
- Step 2 running: `setsid nohup bash data/logs/irrigation4/refs5.sh </dev/null >/dev/null 2>&1 &` (packages, references into refs5, scenarios into scen5). Restart after a reboot with the same line; runs already played come from the campaign store. The packages (pack4.sh) are built again by it.
- bin/modes_run replaced by the build of the final sources (the old one was of 06:02 on 2026-12-29, before 71fb5b9a; time.log pair 1 is discarded).
Next, in this order (VK_LOADER_DRIVERS_DISABLE='*nvidia*'; at most 2 processes, 3 threads and 6 GB each; load below 24):
1. bash data/logs/irrigation4/t2.sh; test2.log must end with exit 0 (remove the wait for time.log: it is not in the file).
2. bash data/logs/irrigation4/refs5.sh: packages (pack4.sh, log pack5.log), references into refs5, scenarios into scen5 (log *.log, last line exit 0); about 4 hours.
3. Play time: the loop of data/logs/irrigation4/time.sh without its last line (the campaign on 5 km is done); criterion 23. Never edit its log while it runs.
4. gdp.py main-refs refs5; section 16: criteria 23 and 42 (@23@, @23p@, @42@, @42p@), effects, play on the 5 km map against refs/austria-2100-passive-1.
5. Validation entry (pipeline/validation_index.py --new; next free number after 2026-12-28-17), docs/modules/modes.md (references, scenarios), steps for main, merge main, scripts/check_pipeline.sh, scripts/gate.sh merge --changed-results.
Open (VK_LOADER_DRIVERS_DISABLE='*nvidia*'; at most 2 processes, 3 threads and 6 GB each; load below 24):
3. Play time: the loop of data/logs/irrigation4/time.sh without its last line (the campaign on 5 km is done, run5km); criterion 23. Never edit its log while it runs.
4. gdp.py main-refs refs5; section 16: criteria 23 and 42 (@23@, @23p@, @42@, @42p@), effects, play on the 5 km map against refs/austria-2100-passive-1.
5. Validation entry (pipeline/validation_index.py --new; next free number after 2026-12-28-17), docs/modules/modes.md (references, scenarios), steps for main, merge main, scripts/check_pipeline.sh, scripts/gate.sh merge --changed-results.
Coordinator, 2026-12-30: main moved to cdb239d1 (faster hydrology, results byte-identical; documents). The merge changes water.rs: after merging, before the gate, re-export the demand tables from the repository root, checking each exit code: `cargo run --release -p upstream-godot --bin export_demand -- --catchment data/processed/<c> --water-use regions/austria/water_use.toml --units <n> --out data/export/<c>` for austria 50, ybbs-opponitz 200, ybbs-greimpersdorf 200.
Checkpoint 2026-12-30 13:16:31 before a reboot: refs5.sh running, packages done (pack5.log, all exit 0), references 18 of 18 played (refs5.log), scenarios not started unless scen5.log exists.
Restart exactly, from the worktree root (finished runs come from the campaign store, packages are rebuilt first):
    cd /home/ruzickal/Code/Privat/upstream-tests && setsid nohup bash data/logs/irrigation4/refs5.sh </dev/null >/dev/null 2>&1 &
Done when refs5.log and scen5.log each end with "exit 0". Then steps 3 to 5 above (merge of main cdb239d1 with the demand re-export). All source is committed.
Restarted refs5.sh 2026-12-30 13:24:34 (process group 34233) by the replacing agent; waiting for scen5.log.
