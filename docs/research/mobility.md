# Passenger travel, public transport, condition of the lines: data, design, prototype

Phase 0 of the passenger model (owner request of 2026-12-25). It is a study with a Python prototype in the working copy
(`data/logs/mobility/`, not versioned). Nothing in the game uses it yet.

## 1. Protocol of the prototype

Written and committed before the first comparison of the model with a record. Changes after it are listed in section 7 with their reason.

**Model.** Trips of a mean day between the 2,114 municipalities (districts in Vienna), five purposes: work, business, education, private
(shopping, errands, bringing), leisure (with visits). Production: national trips per person and purpose of "Österreich unterwegs" 2013/14
(work by the employed at the residence, business by workplaces, the others by people). Destinations: work and business by workplaces, education and the
others by people plus twice the workplaces. Work is held to the workplaces at both ends. Deterrence `C^-a exp(-b C)` on the generalised
minutes of the best modes (logsum). Modes: walking, cycling, car, public transport (the better of local transport and railway, with access).
Car times: GIP main roads. Railway times: ÖBB GeoNetz 2024 with a speed class per line and waiting from the train counts of Eurostat. Money at the
time values of RVS 02.01.22 (2021): business 38, commuting 14, other 10 EUR per hour.

**Fixed before (estimates, not fitted):** 0.035 per minute as weight of the generalised time in the choice of mode; car 0.11 EUR/km fuel per
vehicle; public transport 0.09 EUR/km; walking 4.5 km/h and cycling 14 km/h.

**Fitted, on Austria as a whole and the city classes only:**

| Parameter | Record |
|---|---|
| `a`, `b` by purpose | trip lengths by purpose, eight classes, Austria |
| constant by purpose of walking, cycling, public transport | trips by mode and purpose, Austria |
| weight of the density of the place (parking, service of public transport) | public transport and car share of Vienna and of the other large cities |

**Held out, reported whatever they are:**

1. Kilometres per person and modal split of the eight states without Vienna; kilometres by mode nationally (the fit uses shares of trips and lengths
   by purpose, not lengths by mode).
2. Commuters between the states and between the municipalities (Statistik Austria 2024).
3. Light vehicles per day at the ASFINAG stations 2024, without any factor. The count has vans and foreign cars, the model has none, so
   a ratio below 1 is expected; stations within 20 km of the border are listed apart.
4. Railway: passengers of the country and kilometres (Eurostat), railway kilometres by state (ÖBB 2025), persons in public transport over the city
   limit of Vienna by corridor (Kordonerhebung 2022).
5. **Natural experiment:** new line Vienna to St. Pölten of December 2012. Record: persons in public transport over the city limit in the corridor St. Pölten,
   2008 to 2010 against 2014, with the corridors Klosterneuburg, Stockerau and Mistelbach as control.
6. Elasticities of the model (fuel price, fare, travel time, frequency) against the literature.

**Success** (stated before): states within 20 % in car kilometres and within 5 points in the share of public transport; correlation of the logarithms
of the commuter flows between states above 0.9; median ratio of the counts away from the border 0.7 to 1.0 and half of the stations within 30 %
of the median; new line: the right sign and between half and twice the measured change less the control.

**Heat and cold.** Triggers from the daily extremes of the game weather in the units along each line. Shapes from abroad, not fitted: odds of a broken rail
+13 % per K colder daily minimum, odds of a buckle +38 % per K warmer daily maximum (Czech Republic 2002 to 2022). One level each is fitted to the
Austrian count of the years 2016 to 2019 (ERA safety indicators); the years 2020 to 2023 are held out. Before 2016 the Austrian count of buckles is four times higher,
probably another definition, so it is not used. Then 2041 to 2060 and 2081 to 2100 with the monthly patterns of the
package and SSP2-4.5.

### Protocol of the delay record (owner request: snow is cleared, a line runs slower or is obstructed for a short time)

Written before the first look at delays together with weather. Records: Swiss actual data (every train and stop, 2018 to 2026), daily weather of
MeteoSwiss; German arrivals 2024 to 2026 (community archive of the DB interface) with weather of the DWD.

- **Unit:** a day and a section between two stops. Measures: delay at arrival, share of trains 3 and 5 minutes late (Swiss and Austrian definitions), running time on the
  section against the plan, cancelled share, hours in which trains were planned and none ran.
- **Obstruction:** at least three hours in a row with planned trains and none running, or a whole day with 90 % of the trains cancelled.
- **Weather:** nearest station within 25 km and 400 m of height: new snow (rise of snow depth), snow depth, daily extremes of temperature, gusts, precipitation.
- **Method:** each section against its own mean in the same month of the same year and kind of day (working day, Saturday, Sunday), so that lines, growth and timetables drop out. Effects by class of weather; uncertainty by
  resampling whole weeks. Duration by days 0 to 5 after the event.
- **Split:** Swiss days of 2018 to 2021 fit the effect by class, 2022 to 2026 test them. Germany is a second test: nothing is fitted there.
- **Classes:** new snow of a day 0, 1 to 5, 5 to 15, 15 to 30, 30 to 50, over 50 cm; daily minimum below -5, -10, -15 °C; daily maximum over 28, 30, 32, 34 °C; gusts over 75, 90, 110 km/h;
  rain over 30, 50, 80 mm a day. Lines are split at 700 m of height.
- **Success:** the effect of a class in the test years within the 90 % interval of the fit or within a factor of 1.5.

### Protocol of the Finnish record (added 2026-12-25, before its first look together with weather)

Found when searching again for road speeds: Fintraffic publishes every vehicle at its road stations with speed and class, and every train with planned and actual times,
freight trains and causes included (CC BY 4.0). Weather: daily stations of the Finnish Meteorological Institute (CC BY 4.0).

- **Road:** five stations on main roads in the south, the middle and the north, December to February 2019/20 to 2024/25. Measures by day: mean speed of cars and of lorries against the station's own mean in the same month and hour; lowest hour of the day;
  vehicles against the usual number for the kind of day. A **blocked hour** has under 10 % of the vehicles usual for the hour, where at least 30 are usual.
- **Railway:** all legs between two timetable points, same months; by day, cell of 1.5 degrees and kind of train (freight, long distance, local): actual over planned running time with stops, cancelled trains, delay at the end.
  The share of speed is planned over actual time, against the mean of the same cell and month.
- **Classes:** new snow (rise of the depth) 1 to 5, 5 to 15, over 15 cm; minimum of -10 to -15, -15 to -20, -20 to -25, below -25 °C.
- **Split:** winters 2019/20 to 2021/22 fit, 2022/23 to 2024/25 test. Uncertainty by resampling weeks. **Success** as for Switzerland.
