# River ice, ice jams and Alpine mass movements (roadmap item 22, low priority)

Code: `sim/upstream-sim/src/hazards.rs` (the ice model and the triggers), `sim/upstream-godot/src/game.rs`
(`attach_hazards`, stepped every day with the forcing, the water temperature of the quality chain and the discharge;
the season report carries the triggers and the ice of every unit), `sim/upstream-godot/src/actions/hazards.rs` (damage
drawn per trigger, protection works, the siting warning, the record), `hazard_api.rs` (`UpstreamActions.hazard_status`),
`frontend/scripts/actions.gd` (build tool Protection). Data: `regions/common/hazards.toml`, project `hazard_protection`
in `regions/common/projects.toml`. Validation: `docs/validation/` (river ice and hazard triggers).

## 1. River ice

A degree-day model per reach:

- **Freeze-up**: the water (quality chain; without it the seven-day mean air temperature floored at 0) stays at or below
  0.2 degrees C for three days and the air gives `freeze_fdd` freezing degree days meanwhile (a river carries drift ice
  before it freezes over). The one parameter is set on the frequency of frozen Danube winters (validation).
- **Growth** by Stefan's law `h = alpha sqrt(S)` with the freezing degree days `S` since freeze-up; `alpha` 1.5 cm per
  sqrt(degree C day), an average river with snow (US Army Corps of Engineers EM 1110-2-1612, recollected range 0.4 to
  0.5 in per sqrt(degree F day)).
- **Break-up**: melt 0.5 cm per thawing degree day; a cover of at least 15 cm that sees the discharge rise to 1.5 times its
  freeze-up value during a thaw breaks up dynamically: an **ice jam** (after the break-up criteria of Beltaos 2008), on
  reaches with a mean flow of at least 50 m3/s (the larger rivers with intakes). Otherwise the ice melts in place.

## 2. Debris flows and avalanches

Simple daily triggers (daily data cannot resolve the hourly intensity-duration thresholds of torrents):

- **Debris flow**: at least 50 mm of rain in a day from May to October on a unit whose reach gradient (sediment layer) is
  at least 8 %.
- **Avalanche**: at least 50 mm of snowfall (water equivalent, about 50 cm of new snow) in three days on a unit of at
  least 1200 m mean elevation; one avalanche cycle per snowfall.

## 3. In the game

- A trigger on a unit of the player with public supply works (connected people) damages them with a drawn chance (ice
  jam 10 %, debris flow 5 %, avalanche 0.5 %; estimates): the repair (1.5, 0.8 and 0.4 million EUR) goes to the budget
  (line `hazard_repair`), the player's projects of the unit lose 0.3 of their condition, and the season report says so.
- **Protection works** (build tool Protection, project `hazard_protection`, 4 million EUR, eight seasons): check dams,
  retention basins and snow bridges cut the chance of damage by debris flows and avalanches by 80 % (estimate).
- **Siting**: every build quote on a unit with triggers in the seasons played names their rate per decade.
- The draws use the campaign seed and do not move the society's random sequence.

## 4. Tests

`hazards.rs`: Stefan growth, a jam on a rising thaw, melt in place without one, warm water never freezes; debris flows
need the season and the torrent, avalanches the elevation and the three-day snowfall. `actions/hazards.rs`: the table
loads, the draw is uniform. Real-package test (ignored): `real_country_hazard_hindcast`.

## 5. Open points

Low priority by design (`docs/design.md` item 22). No supply interruption during a repair, no frazil or anchor ice at
intakes, no hazard zone plans (the Austrian torrent and avalanche hazard zones are not open data for the whole country),
no river-ice view; the avalanche trigger uses the unit's mean elevation.
