# Resume: game/irrigation-supply-4 (fourth round of the irrigation)
Evidence note 674fbacc (docs/research/irrigation-record.md, sections 13 to 15), choices on offline runs 1751ed19 (15.1), small supplies in two forms (15.2), criteria in section 16. All repairs are in; main 4aa0f96c is merged.
Running on 2026-12-29 (scratch data/logs/irrigation4, not tracked): time.log (play time side by side, then one campaign on austria-5km), refs5.sh (tests, packages, references into refs5, scenarios into scen5).
A first set of references (refs, scen) had the reference script build 1,000 useless wells for house wells that ran dry; since the commit "shortages of house wells count apart" it does not.
Machine: at most 2 processes, 3 threads and 6 GB each, load below 24; VK_LOADER_DRIVERS_DISABLE='*nvidia*' for runs, tests, gate.
Next: section 16 (criterion 23, 42, effects), validation entry (next free number after 2026-12-28-17), modes.md, steps for main, gate.
