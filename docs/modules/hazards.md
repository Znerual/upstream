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

Daily triggers:

- **Debris flow** (since 2026-12-18): rain over one, two or three days whose mean intensity `I` (mm/h over `D` = 24, 48
  or 72 hours) reaches `a D^-0.5`, from April to November, on a unit of at least 700 m mean elevation. The threshold `a`
  is 20.7 mm/h for a unit of 107.6 km2 (the mean unit of the 10 km map) and falls with the unit's area as
  `(A / 107.6)^-0.155`, because a larger unit holds more torrents; on the 5 km map (27.4 km2) it is 25.6 mm/h. A day of
  snow does not count. The form follows the rainfall intensity-duration thresholds of the literature (Caine 1980;
  Guzzetti et al. 2008, Landslides 5, 3-17, global `I = 2.20 D^-0.44`), on daily sums.

  Fit (validation entry "Debris flows: multi-day rain threshold fitted to the torrent event cadastre"): the dated debris
  flows of the BFW/WLV event cadastre of torrents and avalanches (INSPIRE GeoPackage `WLV_Ereignisse_INSPIRE_GPKG`,
  read on 2026-12-18; used for the fit and the check only, nothing of it is distributed). 2,034 debris flows of
  1961-2023 have a real date (not 1 January), on 888 days. A trigger on day t counts for an event on t or t+1. The
  exponent was chosen by the events caught in 1961-1992 among 0.3 to 0.7; `a` so that the 10 km map triggers as often
  as debris flows are recorded on its units (1,039 unit days in 1961-1992); the area exponent from the same count on the
  5 km map. 1993-2023 was held out.

  | Rule (10 km map) | Triggers per year 1961-1992 / 1993-2023 | Events caught 1961-1992 / 1993-2023 | Correlation of the yearly counts 1961-1992 / 1993-2023 |
  |---|---|---|---|
  | 50 mm a day, May-October, reach gradient at least 8 % (until 2026-12-18) | about 43 | 0 of 856 / - | - |
  | 1 to 3 days, `a D^-0.5` with the area of each unit, 700 m (adopted) | 29.6 / 38.3 | 3.8 % / 4.4 % | 0.56 / 0.34 |
  | One day of 86 mm, 700 m | - / - | - / 3.6 % | - / 0.38 |
  | Hourly windows of the cascade, 1 to 72 h, `b` 0.8 | - / - | - / 2.6 % | - / 0.34 |

  The old filter kept 1.6 % of the units with recorded debris flows: the reach gradient of a 10 km unit is that of its
  main river, not of its torrents; the units with events have a median mean elevation of 1,560 m, and 96 % of the events
  lie on units of at least 700 m. The hit rate stays low because a 10 km unit holds many torrents and the cadastre
  records only damaging events: the trigger gives the right number of events, the right season, region and years
  (yearly counts correlate at 0.34 to 0.56), not the single torrent. Hourly windows of the cascade (1 to 12 hours)
  caught fewer events than the daily sums: the cascade draws the hours at random for the day's total, so the short
  windows add noise, not information. On the 5 km map the adopted rule triggers 33 times a year in 1961-1992 and 52
  times in 1993-2023 and catches 1.8 % and 2.8 % of the events (yearly counts: r 0.61 and 0.40). The triggers per year
  are those of the rain of the observed record; the climate of the campaign changes them.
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
need the season and the elevation, three days of steady rain trigger where none of them alone would, and a smaller unit
needs more rain; avalanches need the elevation and the three-day snowfall. `actions/hazards.rs`: the table
loads, the draw is uniform. Real-package test (ignored): `real_country_hazard_hindcast`.

## 5. Open points

Low priority by design (`docs/design.md` item 22). No supply interruption during a repair, no frazil or anchor ice at
intakes, no hazard zone plans (now published by the control service, `docs/research/avalanche.md` section 4; not used yet),
no river-ice view; the avalanche trigger uses the unit's mean elevation. In Austria, November to April, a law of the snow model replaces it
(switch `damage` in `regions/austria/avalanche.toml`, on since 2026-12-28; `docs/modules/avalanche.md`, section 5): previews, the other months and
packages without the tables of the model keep the trigger of this module.
