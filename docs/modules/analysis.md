# Find regions and first goals

The player sees the state of the country at a glance, searches for regions with a problem by measures and limits of
their own, and needs no click on every region. A short list of first goals leads from the guided tour into the game.

| Path | Content |
|---|---|
| `sim/upstream-godot/src/analysis_api.rs` | GDScript face on `UpstreamActions`: `region_measures`, `region_values` |
| `frontend/scripts/analysis.gd` | Tab Find regions of the left dock, the search, the note on the map, the state of a region in the inspector |
| `frontend/scripts/goals.gd` | First goals, a card below the left dock |
| `frontend/shaders/terrain_view.gdshader` | `find_units`, `has_find`: colour, fading and hatching of the search |
| `frontend/scripts/analysis_checks.gd` | Check in the real game (step `analysis` of `frontend/check.sh`) |

## 1. Measures

`region_measures()` lists the measures with name, unit, explanation, scale (`low`, `high`, `log`), the first limit
(`start`) and the side that is bad (`low_is_bad`). A measure nobody can read yet has the missing research or station in
`needs`; it stays in the menu, greyed, with that text.

| Group | Measures |
|---|---|
| Water supply | water delivered, missing water, people with untreated tap water, people on their own wells, water demand, people |
| Rivers | flow against the mean, water taken from the river, river health, nitrate, faecal bacteria, mud, water temperature |
| Soil and groundwater | soil moisture, depth of the groundwater |
| Floods and hazards | people in the flood zone without levees, damage by avalanches and debris |
| What could be improved | floodplain to win back, river to restore |

`region_values(id)` gives one value per unit with its kind: 0 does not apply, 1 not known, 2 estimated, 3 measured,
4 model, 5 own books or map data. The values come from the same functions as the map views, so the search shows nothing
that the fog of knowledge hides.

## 2. The search

- **State of the country.** Without a search the tab lists ready searches (`READY`) with the number of regions each
  finds now. "?" stands for what nobody measures yet.
- **Conditions.** Each measure has a limit (slider, with the distribution of all regions above it) and a side, "below"
  or "at least". Several measures combine with all or any.
- **Severity.** A match lies between 0.1 (at the limit) and 1 (at the end of the scale), in logarithms where the scale
  is one. With "all" a region gets the mean of its severities, with "any" the largest.
- **Not known.** A region counts as not known when a missing value decides: with "all" if no known measure fails, with
  "any" if no known measure matches. These regions are hatched and counted apart.
- **Foreign regions** never match and are not counted: the player does not govern them.
- **List.** The worst region first (at equal severity the first measure decides) or the one with most people. A click
  selects the region and the map flies there (`main.gd fly_to`); a drag, the wheel or a key takes over.
- **What helps** under the list opens the fitting tool at the region selected in the list, or the window.
- **After a season** the search runs again and names the change against the season before.
- **Own searches** are kept with "Keep" in `user://settings.cfg` (section `searches`), for all campaigns. The search in
  use is saved with the campaign.
- **Names.** The field at the top finds towns; a number finds the unit.

The inspector ends with "State of this region": the measures of the ready searches and of the search in use, in the
caution colour beyond their limit.

`UPSTREAM_FIND=thirst` or `UPSTREAM_FIND=delivered:80,people:20000` starts a search in a screenshot run,
`UPSTREAM_FIND_PICK=1` flies to its first region.

## 3. First goals

Nine goals (`GOALS`) for about the first ten seasons: find the region that needs you most, bring it water, treat tap
water, research, a station, a law, flood protection, 95 % delivered, approval of 50. Each has a button "Show me" that
opens the place where it is done; for wells, a plant and levees it also runs the fitting search and goes to its first
region. A goal is met by what the player does, in any order. A goal whose tool the map does not offer is left out.

The card appears after the tour or the introduction. Its cross closes it; Menu, First goals brings it back. Progress is
saved with the campaign. `UPSTREAM_GOALS=1` shows it in automated runs.

## 4. Limits

- The flow, nitrate, bacteria, mud and water temperature need stations or models; at the start these measures are locked.
- The limits of the ready searches are game design, not legal limits, except where the explanation of the measure says so.
- A town list of a region that has no town shows the nearest town ("near Wildon"); the tooltip has the unit.
