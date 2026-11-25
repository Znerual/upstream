# 2026-11-25: River ice and Alpine hazard triggers on the calibrated country set

Roadmap item 22 (low priority) on branch `sim/hazards`; model in `docs/modules/hazards.md`.

### Setup

The country package of the calibrated 1,216 units with the quality chain (daily water temperature of every reach), the
sediment layer (reach gradients) and the field model (`data/export/austria-full`), played passively 1950-2020 (test
`real_country_hazard_hindcast`, ignored). The Danube reaches are the 33 units of the player with a mean flow above
1000 m3/s; the reach with the largest flow (unit 436) logs its days for the sweep of the freeze-up rule.

Records used (search summaries and the BMLUK chronicle, read 2026-11-25): the Danube froze about ten times between 1951
and 2016 (AWI press release, 21 May 2018); 1963 is the classic ice winter of the 20th century after 1929; in 1985 the
Vienna icebreaker last broke ice up to 60 cm (ORF); in February 2012 heavy drift and pack ice of 5 to 15 cm closed the
Austrian Danube between the Bavarian border and Ottensheim (BMLUK, Chronik besonderer Ereignisse); in January 2017
navigation on the Danube stopped for ice (wetter.at, ORF: first icebreaker use since 2012).

### River ice: the one parameter on the frequency

Winters with an ice cover on the probe reach 1951-2016 for the freezing degree days of the air needed for freeze-up
(`freeze_fdd`):

| freeze_fdd (degree C days) | frozen winters 1951-2016 | winters |
|---|---|---|
| 0 | 58 | nearly every winter |
| 50 | 24 | |
| 75 | 16 | |
| **100** | **11** | 1954, 1956, 1963, 1964, 1966, 1982, 1985, 1987, 1997, 2006, 2012 |
| 150 | 3 | 1954, 1956, 1963 |

100 degree days give the recorded frequency (about ten). With it, the named ice winters: 1963 (63 days on the Danube
reaches and the thickest ice, 34 cm; 1964 had the most days, 69), 1985 (50 days, 18 cm), 2012 (20 days, 13 cm) are frozen; 2017 is not (the model's
water stays above freezing; drift ice that stopped navigation is not a cover). Mild winters stay open: 1975, 1990, 2007,
2014, 2016, 2020 without a Danube cover. Smaller rivers freeze far more often (in 1963 about 600 units carried ice at some
time).

### Jams and the mass movements

- **Ice-jam triggers** on reaches above 50 m3/s: most in 1956 (68), 1985 (67), 1963 (64), then 1987 (24), 1964 (18); none in the mild winters.
- **Debris-flow triggers** (days of 50 mm rain on torrents): about 80 to 110 a year in the wettest years, the most in
  1985, 1966, 2009, 2002, 1981, 2012 (the summer floods of 2002 and the debris flows of 2012 in Styria are among them; the
  August 2005 floods are not in the top ten).
- **Avalanche triggers** (three days of 50 mm snowfall above 1200 m): most in 2019, 1979, 1962, 1975, 1992 and 1999 (the
  avalanche winters of January 2019 and February 1999, Galtuer, are among the first six; 1951 and 1954 are not: the forcing
  before 1961 is the reanalysis, whose snowfall is weaker).
- **Damage** drawn over the 71 years: 309 hits on the supply works (34 ice jams, 144 debris flows, 131 avalanches),
  219 million EUR of repairs, about 3 million EUR a year.

### Reading

The degree-day ice model with one parameter set on the frequency of frozen Danube winters reproduces the named ice
winters 1963, 1985 and 2012 and the open mild winters; 2017 is missed. The mass-movement triggers pick out several known
hazard years but are daily proxies of hourly processes; their hit chances are estimates.

### Open points

Hourly rainfall for the torrents; the Austrian hazard zone plans; a frazil and anchor-ice risk for intakes; the snow
cover of the high units instead of their mean elevation.
