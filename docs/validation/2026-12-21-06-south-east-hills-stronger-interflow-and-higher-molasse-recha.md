# 2026-12-21: South-east hills: stronger interflow and higher Molasse recharge

Question: after entry 2026-12-21-05 the arable east and the Molasse hills remain the two error groups. The remaining
process candidates named in entry 2026-12-21-02 were a stronger interflow on sloping land and a higher recharge of the
Molasse hills. Both were tested on the 10 km country package (`river_quality PACKAGE 2013 2015 2019`, means
2015-2019; GZUEV bodies with cover >= 0.25, 38 / 36 bodies in halves 0 / 1). Main (`befd58e`): groundwater 0.49 /
0.50, x2 0.76 / 0.72; rivers 0.34 / 0.29, all 0.32, x2 0.95. Both candidates are negative; main stays unchanged.

| Change | Groundwater half 0 / half 1 (|log|, x2) | Rivers half 0 / half 1 (all |log|, x2) | Verdict |
|---|---|---|---|---|
| Interflow slope ramp 3 to 8 % (was 8 to 30 %) | 0.52 / 0.52, 0.71 / 0.78 | 0.37 / 0.29 (0.33, 0.95) | worse |
| Interflow slope ramp 4 to 8 % | 0.51 / 0.51, 0.76 / 0.78 | 0.36 / 0.28 (0.33, 0.95) | worse |
| Interflow slope ramp 2 to 10 % | 0.52 / 0.51, 0.74 / 0.78 | 0.36 / 0.29 (0.33, 0.95) | worse |
| Interflow slope ramp 0 to 10 % | 0.55 / 0.52, 0.71 / 0.78 | 0.37 / 0.29 (0.34, 0.95) | worse |
| Molasse percolation 1 mm/day added to the class-5 share | 0.51 / 0.51, 0.71 / 0.72 | 0.34 / 0.29 (0.31, 0.95) | worse |
| Molasse percolation 2 mm/day | 0.53 / 0.51, 0.74 / 0.72 | 0.34 / 0.29 (0.32, 0.95) | worse |
| Molasse percolation 4 mm/day | 0.55 / 0.52, 0.76 / 0.72 | 0.34 / 0.29 (0.32, 0.95) | worse |

**Stronger interflow.** The four Molasse hill bodies sit at mean slopes of 6.5 to 9.3 %, just below the current ramp
start of 8 % (unit 1134 Hügelland zwischen Mur und Raab 6.5 %, 921 Raab West 9.3 %, 1133 Weststeirisches Hügelland
8.1 %, 924 Raab Ost 8.2 %), while the arable east is flatter (Parndorfer 0.8 %, Marchfeld 1.9 %, Wulkatal 5.5 %,
Südl. Wiener Becken-Ostrand 4.7 %). Lowering the ramp raises the interflow share of the hills and lowers their nitrate:
with the 3 to 8 % ramp Hügelland zwischen Mur und Raab 2.57 to 1.89, Raab West 3.40 to 2.37, Rheintal 2.61 to 0.97.
But it also lowers many other bodies, and the median simulated/observed ratio falls from 0.95 to 0.80 (all four ramps),
so the overall error rises in both halves; the east is unchanged or slightly lower. Not adopted.

**Higher Molasse recharge.** The class-5 share (Molasse, Neogene) of the 10 km units was added to the package's
percolation table (the existing Quaternary share kept) with 1, 2 and 4 mm/day. The hills barely move (unit 1134 stays
2.57 to 2.55, Raab West 3.40 to 3.23 at 4 mm/day) while the arable east falls (Parndorfer 0.25 to 0.19, Wulkatal
0.21 to 0.17) and the groundwater error rises in both halves; the median ratio rises from 0.95 to 0.94 (1 mm/day) and
0.86 (4 mm/day). More percolation sends more leaching to groundwater and lowers interflow, which offsets the dilution.
Not adopted.

## Outcome

The two remaining process candidates for the Molasse hills do not close the error groups. Stronger interflow helps the
hills but costs the rest of the country; higher recharge does not help. The blocker remains the missing sub-national
mineral fertiliser and farm-level manure transfer data (entry 2026-12-21-05) or spatial redox/chemistry data, not a
slope or recharge parameter. Scripts and outputs: `data/logs/nitrate2/run_variant.sh` (`slope-*`),
`run_perc.sh` (`mol1`, `mol2`, `mol4`), `* -gw.csv`, `*-pairs.csv`.
