# 2026-12-17: Glacier balance by elevation: snow melt at high elevation and factors from several observations

Question: the glaciers keep several times as much ice in 2100 as Hartl et al. (2025), all of it above 3,000 m. Is the balance of the
high ice right today, and if not, which process is wrong?

**Plan, written before the first run of a candidate.**

- *Diagnosis (no parameter changed):* balance per elevation band of the WGMS (`mass_balance_band`) against the model, annual for all
  glaciers with a series, winter and summer apart where both are measured. This look used every glacier, also the held-out ones, so
  the choice of the candidates is not blind to them; the choice of values is.
- *Decide:* the winter and summer balances per band of the Hintereisferner, Vernagtferner and Goldbergkees (the Stubacher Sonnblickkees has no
  winter balance), the annual balances of these four calibration glaciers (score J as before), and for the factor per
  glacier the outlines of 1998 and 2006 and the geodetic balances from 2000 to 2014.
- *Held out:* the band balances and annual balances of all other glaciers, the inventories of 2015 and later, the geodetic balance of 2015
  to 2019. Hartl et al. (2025) is compared at the end and decides nothing.
- *Candidates:* (1) melt of the snow on the glacier: a melt threshold of its own instead of that of the forested land column,
  with or without the variation of the temperature within the day; (2) the precipitation factor of each glacier
  from several observations with a prior instead of one outline; (3) accumulation by relative elevation, only if the
  winter balances ask for it.
- *Rule:* a change is adopted when it improves the deciding data and does not make the held-out data worse.

Error model of candidate 2, fixed before its first run: outline area 5 % of the surveyed area plus one cell (0.04 km2); geodetic balance
2000 to 2014 (the three five-year periods of Hugonnet et al.) with its published uncertainty and 200 mm w.e. per year for the model, added in
quadrature; prior of the logarithm of the factor with a standard deviation of 0.18, the scatter between glaciers of the measured winter
snow over the gridded winter precipitation, around the median of the fits without a prior.
