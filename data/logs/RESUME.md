# Resume: game/irrigation-supply-4 (fourth round of the irrigation)
Finished on 2026-12-30. Sections 13 to 16 of docs/research/irrigation-record.md, validation entry 2026-12-30-01 (with the steps for
main after the merge). Main 47cbbf87 is merged; gate merge --changed-results at 2b9e3011 exit 0 (data/logs/irrigation4/gate.log).
Open for the owner: merge into main; use of the Seewinkel limit levels (record, section 17).
Scratch: data/logs/irrigation4 (not tracked).

---

# game/class-c-2 (worktree upstream-sediment), 2026-12-30 16:00

Note: main tracks this file, so the merge of main replaced the local note of this round; its content is summed up here.
Tasks 1 to 3 built, campaigns r-base, r-new, s-new, six-low, -middle, -high complete (data/logs/class-c-2), the four validation
entries filled (now 2026-12-29-06, -07, -08, -09). Main b49680f8 merged; the mark `hot_day_demand` removed (main replaced the
rule by a tested law). Demand tables re-exported (three exit 0). Next: `scripts/gate.sh merge --changed-results`
(VK_LOADER_DRIVERS_DISABLE='*nvidia*', nice 10), remove data/logs/class-c-2/base, final report.
Slips to report: one request to the catalogue API of British Columbia before its robots.txt was read; one request to
api.db.nomics.world, which refuses robots, answer not used; one `pkill -0 x` (signal 0, stops nothing).
