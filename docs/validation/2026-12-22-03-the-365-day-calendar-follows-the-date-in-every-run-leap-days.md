# 2026-12-22: The 365-day calendar follows the date in every run (leap days)

Problem: `Basin::step` advances its own clock over 365 days. Runs with glaciers or dated water bodies set the clock from the
date every day; all other runs did not, so rule curves, land cover, erosivity and the hourly rain cascade moved one day
ahead of the date with every leap year (15 days between 1961 and 2020). The water-body driver also used the plain day of the
year, which is one day off from 1 March to 30 December of a leap year.

Change: every dated run of `upstream-cli` and the game sets the clock from the date (`glacier_cmd::set_date`,
`landscape::calendar_day`); 29 February repeats the day of 28 February. Season forecasts and ensembles keep their own
365-day clock. They start from the model's day and last less than a year, so they are off by one day at most.

Runs: `upstream-cli basin` with the stored parameters of each catchment and `--calibrate 0`, base `3f69514` against the fix.
Parameters were **not** recalibrated. KGE, before / after:

| Catchment | Calibration | Validation | Calibration, July-September | Validation, July-September |
|---|---|---|---|---|
| bregenzerach-au | 0.903 / 0.903 | 0.884 / 0.884 | 0.840 / 0.840 | 0.874 / 0.874 |
| goellersbach-obermallebarn | -3.715 / -3.798 | -2.582 / -2.704 | -6.287 / -6.439 | -3.205 / -3.410 |
| grosse-rodl-rottenegg | 0.796 / 0.796 | 0.558 / 0.564 | 0.720 / 0.720 | 0.276 / 0.292 |
| gurk-gnesau | 0.860 / 0.860 | 0.827 / 0.826 | 0.824 / 0.823 | 0.732 / 0.722 |
| kainach-voitsberg | 0.687 / 0.684 | 0.670 / 0.675 | 0.605 / 0.596 | 0.641 / 0.632 |
| kamp-zwettl | 0.775 / 0.775 | 0.797 / 0.796 | 0.493 / 0.491 | 0.777 / 0.776 |
| lafnitz-rohrbach | 0.735 / 0.734 | 0.572 / 0.568 | 0.646 / 0.645 | 0.540 / 0.528 |
| liesing-kammern | 0.841 / 0.841 | 0.662 / 0.661 | 0.769 / 0.769 | 0.723 / 0.720 |
| traun-steeg | 0.913 / 0.913 | 0.888 / 0.888 | 0.859 / 0.859 | 0.909 / 0.909 |
| ybbs-greimpersdorf | 0.844 / 0.844 | 0.854 / 0.854 | 0.836 / 0.836 | 0.765 / 0.765 |
| ybbs-opponitz | 0.814 / 0.814 | 0.857 / 0.857 | 0.779 / 0.779 | 0.814 / 0.814 |

- Outside Goellersbach the change is at most 0.006 over the whole year and 0.016 in summer, in both directions.
- Goellersbach loses up to 0.12 (summer 0.21), but the model already fails there. The cause was not examined; the hourly
  cascade draws by season, so a shifted day also changes its random hours.
- Not remeasured: the country runs (they already followed the date). Not rebuilt: exported packages. Values stored in packages
  without glaciers, such as the flood statistics, still come from the old clock.
