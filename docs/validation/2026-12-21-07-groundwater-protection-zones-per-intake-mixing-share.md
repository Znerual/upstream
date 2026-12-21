# 2026-12-21: Groundwater protection zones: per-intake mixing share

Question: entry 2026-12-20-02 found the groundwater protection zones a negative result of the lumped model: the law
cuts the nitrogen surplus of the unit's farmland by `1 - cut z`, and the unit's single mixed groundwater box lowers the
tap nitrate by the same 1 to 2 % although a real well field draws mainly from its own zone. The open point was a
per-intake mixing share in the supply chain, so that the law acts on the water that the intake draws.

## Change

The unit's aquifer cell and karst store stay one mixed box: the cell concentration, the river drainage and the other
users see the average cut `1 - cut z`, where `z` is the share of the unit in the recharge area of its public intakes
and `cut = protection_level * protection_cut` (0.4 at full strictness). The unit's groundwater source in the
drinking-water chain (`QualityLayer::intake_nitrate_factor`) now carries the zone's concentration relative to the
mixed cell, `(1 - cut) / (1 - cut z)`: the law cuts the surplus of the protected share `z` by `cut`, so the zone's
leaching falls by `1 - cut` while the unit average falls by `1 - cut z`. At `z` small the intake factor is up to
`1 - cut` (a 40 % cut at full strictness); at `z = 1` it is 1 (the whole unit is protected and the mixed cell already
has the full cut). The factor is applied to the unit's aquifer and spring sources; the source serves all its users,
since the model has one source per unit and no separate well-field box. No law: the factor is 1 and the campaign is
bit-identical to main (`without_a_zoning_law_the_seasons_are_unchanged`).

Code: `sim/upstream-godot/src/actions/zoning.rs` (`protection_intake_multipliers`),
`sim/upstream-godot/src/actions.rs` (`prepare`), `sim/upstream-godot/src/supply_quality.rs`
(`set_protection_intakes`, `before_day`), `sim/upstream-sim/src/basin.rs` (`QualityLayer::intake_nitrate_factor`,
applied to the spring and aquifer sources). Tests: `zoning_tests::protection_zones_cut_the_leaching_over_the_intakes`
now also asserts the intake factor `(1 - cut) / (1 - cut z)`.

## Scripted check

`zoning_run PACKAGE groundwater_protection 1 1990 2060 1` (strict zones from 1990, in force 1993), Austria package.
Free and law columns of the same run:

| Austria | 2000 | 2030 | 2060 |
|---|---|---|---|
| nitrogen leaching, t N a year (without, with) | 139,337, 138,361 (-0.7 %) | 101,113, 100,393 (-0.7 %) | 95,991, 95,277 (-0.7 %) |
| nitrate at the taps, mg/L (without, with) | 31.31, 29.54 (-5.7 %) | 27.55, 25.95 (-5.8 %) | 25.92, 24.40 (-5.9 %) |

The leaching cut is unchanged (same mechanism and multiplier); the tap nitrate now falls by 5.7 to 5.9 % instead of
the 0.8 % of the lumped model of entry 2026-12-20-02 (same run, free against law). The flood and building columns of
the law run equal the free run in every year. Units abroad and units without public intakes keep factor 1.

Ybbs at Greimpersdorf, same run (free, law):

| Ybbs at Greimpersdorf | 1999 | 2029 | 2060 |
|---|---|---|---|
| nitrogen leaching, t N a year (without, with) | 1,161, 1,144 (-1.5 %) | 823, 812 (-1.4 %) | 897, 885 (-1.4 %) |
| nitrate at the taps, mg/L (without, with) | 17.67, 13.53 (-23.4 %) | 18.36, 13.92 (-24.2 %) | 17.25, 12.98 (-24.8 %) |

The Ybbs catchment has a much larger protected share of the public intakes than the country mean: the tap nitrate
falls by about a quarter instead of the 1.5 % of the lumped model (entry 2026-12-20-02). The Lower Saxony
cooperation model lowered the shallow groundwater nitrate by about 18 %; the Ybbs effect is of that order.

## Outcome

The per-intake mixing share closes the open point of the zoning round: the law now acts on the water the public
intake draws (zone concentration) while the mixed cell and the river drainage keep the unit's average cut. Adopted.
The change only acts with the `groundwater_protection` law in force; passive references and scenarios without the law
are unchanged.
