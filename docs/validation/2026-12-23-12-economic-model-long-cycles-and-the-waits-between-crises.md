# 2026-12-23: Economic model: long cycles and the waits between crises

Command: `cargo run --release -p upstream-game --example economy2_cycles -- regions/austria regions/common data/processed/austria/economy/inputs PACKAGE`. Data: Maddison Project Database 2023 (CC BY 4.0), GDP per head of Austria, Germany, Italy, Switzerland, France, Great Britain, the Netherlands, Belgium, Denmark, Sweden, Norway, Finland, Spain, the USA, Canada and Australia. The world wars and the recovery after them (1914 to 1921, 1939 to 1951) are left out.

**Question 1: is there a cycle of fixed length?** The share of the variance of growth that a wave explains, against 2,000 simulated panels of autoregressions with the same gaps and with the shocks of the countries drawn together by year. **No**: of 22 comparisons one in the panel has a probability below 5 % (3 to 5 years, 1871 to 1913, 0.034) and one for Austria alone (15 to 20 years, 0.034); after Holm none is significant. Waves of all five bands raise the error of growth forecasts for 1971 to 2019, by 0.01 to 0.44 points. Not adopted.

**Question 2: how long are the waits between crises?** Falls of GDP per head from a peak, Weibull with censoring, interval by drawing countries. Up to 2019 the gain over a constant hazard is not significant (at most 2.1, 3.84 needed). With 2020 to 2022 it is (6.1 for falls of 3 %), because the pandemic ended the waits of all countries in the same year. A constant hazard stays.

**Question 3: is the distance between the peaks wrong?** No: the record of 1995 to 2019 has two distances, mean 5.4 years, and the paths of the model give 4.2, 5.2 and 6.0 years for three definitions of a peak, with the record inside the 90 % range of each.

**Weak point.** The model rarely falls as deep as the panel: 3 % and more once in 142 years, 16 countries once in 30 years (1981 to 2019). It is fitted on Austria, which had one such year outside the pandemic since 1951.

Output:

```
## Power against red noise: mean share of the variance (probability of the null), 2,000 panels
16 countries 1871-2019 without the wars: Kitchin 3-5 0.015 (0.252); Juglar 7-11 0.020 (0.369); Kuznets 15-25 0.021 (0.701); financial 15-20 0.022 (0.513); Kondratiev 40-60 0.028 (0.197)
16 countries 1871-1913: Kitchin 3-5 0.053 (0.034); Juglar 7-11 0.051 (0.055); Kuznets 15-25 0.029 (0.936); financial 15-20 0.025 (0.964)
16 countries 1952-2019: Kitchin 3-5 0.026 (0.164); Juglar 7-11 0.036 (0.766); Kuznets 15-25 0.037 (0.959); financial 15-20 0.038 (0.892)
Austria 1871-2019 without the wars: Kitchin 3-5 0.017 (0.064); Juglar 7-11 0.019 (0.700); Kuznets 15-25 0.050 (0.130); financial 15-20 0.070 (0.034); Kondratiev 40-60 0.028 (0.610)
Austria 1952-2019: Kitchin 3-5 0.022 (0.277); Juglar 7-11 0.033 (0.731); Kuznets 15-25 0.051 (0.671); financial 15-20 0.055 (0.550)
## Forecasts of the mean growth 1971-2019, error of the autoregression and with the best wave of the band
Kitchin 3-5, 1 years: 1.98 and 2.08 points
Kitchin 3-5, 3 years: 1.51 and 1.52 points
Kitchin 3-5, 5 years: 1.27 and 1.28 points
Juglar 7-11, 1 years: 1.98 and 2.15 points
Juglar 7-11, 3 years: 1.51 and 1.68 points
Juglar 7-11, 5 years: 1.27 and 1.36 points
Kuznets 15-25, 1 years: 1.98 and 2.14 points
Kuznets 15-25, 3 years: 1.51 and 1.73 points
Kuznets 15-25, 5 years: 1.27 and 1.50 points
financial 15-20, 1 years: 1.98 and 2.13 points
financial 15-20, 3 years: 1.51 and 1.71 points
financial 15-20, 5 years: 1.27 and 1.48 points
Kondratiev 40-60, 1 years: 1.98 and 2.19 points
Kondratiev 40-60, 3 years: 1.51 and 1.83 points
Kondratiev 40-60, 5 years: 1.27 and 1.71 points
## Waits between crises (falls of GDP per head), years; shape 1: constant hazard
1870-1913, 2 %: 80 crises, one in 8.6 years; 80 waits, shape 1.02 (0.86 to 1.27), scale 7.5, gain over a constant hazard 0.1; constant: mean 8.0
1870-1913, 3 %: 59 crises, one in 11.7 years; 59 waits, shape 0.98 (0.81 to 1.25), scale 10.7, gain over a constant hazard 0.0; constant: mean 11.2
1870-1913, 4 %: 39 crises, one in 17.6 years; 39 waits, shape 0.92 (0.71 to 1.26), scale 15.2, gain over a constant hazard 0.3; constant: mean 15.7
1951-2019, 2 %: 34 crises, one in 32.0 years; 34 waits, shape 1.32 (1.02 to 2.01), scale 25.6, gain over a constant hazard 2.1; constant: mean 27.4
1951-2019, 3 %: 23 crises, one in 47.3 years; 23 waits, shape 1.38 (0.83 to 2.72), scale 24.2, gain over a constant hazard 1.6; constant: mean 28.1
1951-2019, 4 %: 14 crises, one in 77.7 years; 14 waits, shape 1.22 (0.75 to 3.94), scale 37.3, gain over a constant hazard 0.2; constant: mean 44.8
1951-2022, 2 %: 49 crises, one in 23.2 years; 49 waits, shape 1.36 (1.14 to 1.80), scale 17.2, gain over a constant hazard 5.3; constant: mean 16.6
1951-2022, 3 %: 35 crises, one in 32.5 years; 35 waits, shape 1.53 (1.22 to 2.48), scale 16.0, gain over a constant hazard 6.1; constant: mean 16.2
1951-2022, 4 %: 22 crises, one in 51.6 years; 22 waits, shape 1.32 (0.93 to 4.42), scale 23.8, gain over a constant hazard 1.1; constant: mean 26.9
Austria 1951-2022, 1 %: [(2009, 2009), (2020, 2020)]
Austria 1951-2022, 2 %: [(2009, 2009), (2020, 2020)]
Austria 1951-2022, 3 %: [(2009, 2009), (2020, 2020)]
## Distance between the peaks of the gap, years
window of 4 quarters: record 5.4 (2 distances), model 4.2 (2.6 to 8.6), share of the paths at or below the record 0.74
window of 6 quarters: record 5.4 (2 distances), model 5.2 (3.1 to 10.4), share of the paths at or below the record 0.53
window of 8 quarters: record 5.4 (2 distances), model 6.0 (3.5 to 13.8), share of the paths at or below the record 0.37
## Falls of GDP per head in the model by the interval between crises, one in ... years
record 1981-2019, 16 countries, 2 %: 24 crises, one in 25 years
record 1981-2022, 16 countries, 2 %: 39 crises, one in 17 years
record 1981-2019, 16 countries, 3 %: 20 crises, one in 30 years
record 1981-2022, 16 countries, 3 %: 32 crises, one in 20 years
record 1981-2019, 16 countries, 4 %: 13 crises, one in 47 years
record 1981-2022, 16 countries, 4 %: 21 crises, one in 31 years
crisis every 1000000000 years, growth 1.82 %: 2 % one in 248, 3 % one in 808, 4 % one in 3026 years
crisis every 60 years, growth 1.82 %: 2 % one in 119, 3 % one in 360, 4 % one in 1168 years
crisis every 45 years, growth 1.82 %: 2 % one in 102, 3 % one in 316, 4 % one in 959 years
crisis every 32 years, growth 1.82 %: 2 % one in 84, 3 % one in 259, 4 % one in 715 years
crisis every 15 years, growth 1.82 %: 2 % one in 54, 3 % one in 142, 4 % one in 364 years
```
