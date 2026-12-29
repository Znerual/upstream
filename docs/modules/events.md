# Historic world events and the newspaper

Code: `sim/upstream-game/src/world_events.rs` (events, firing, effects), `sim/upstream-godot/src/actions/news.rs`
(season windows, front pages) and `news_api.rs` (GDScript API), `frontend/scripts/news.gd` (newspaper),
`frontend/shaders/newsprint.gdshader` (picture print). Data: `regions/common/world_events.toml` (events of global
reach) and `regions/<region>/world_events.toml` (events of one country and its neighbourhood); both optional.
Pictures: `frontend/assets/news/` (`credits.cfg`, `CREDITS.md`).
The simulated news of a campaign (`news.md`, off by default) print on the same front pages.

## Design

The campaign starts in 1950 and follows the observed weather. Historic events of the same years come as the front
page of a fictional newspaper, The Upstream Chronicle, after the season in which they happened. They act on the
game, modestly, where history supports it: mostly on research (the space race, satellite launches, data-exchange
programmes, free satellite data), and on budget, output, approval, the political cost of laws, diplomacy and
disease imports. No event changes the climate: the observed weather and emissions of the record already contain
signals such as the 1992 Pinatubo cooling or the 2020 emission dip, and adding them would count them twice.

Economic shocks and the GDP series: a region with a historic real GDP series (`regions/<region>/gdp.csv`,
`docs/modules/society.md`) already has the oil crises, the 2008 crisis, COVID-19, the opening of the East and EU
accession in its output. While the series observes the year the `output` and `potential` effects do nothing
(`world_events::output_loss`, `fire`) and the newspaper effect box says "Economic output: already in the
historic record"; every other effect of the event still acts. Without a series the effects cut output as the
table below says.

Rules for the tables:

- Every event has a date, the newspaper texts (`headline`, `deck`, `story`), a short `label`, its effects, a
  `reason` (why the effect and its size), a `source` and a `status` (`verified`: the date and the fact were found
  in the named source; `derived`: from a secondary summary or partly recalled; `estimated`: recalled).
- Effect sizes are game values, but for the running cost of the price shocks (last section); the bounds of `WorldEvents::validate` keep them modest: approval shifts at most 8
  target points, output 0.9 to 1.03, potential output 0.97 to 1.03, running cost 0.8 to 1.3, reputation 10 points,
  relations 25 points, law capital 0.6 to 1.3, research factors 0.5 to 1.3, cholera imports 0.5 to 4, durations at
  most 15 years.
- No invented future: an event dated after the table's `known_until` (2025-12-31) is rejected unless it is marked
  `scheduled` (a fact fixed before that date). The tables hold none, so after 2025 no event happens.
- Code stays region-independent: the country table names its own neighbours, groups and laws; the code only
  reads ids.

## Firing and durations

The adapter (`Campaign::advance`) takes the calendar window of the simulated season (`season_window`, for example
1 September to 30 November for autumn) and passes the ids of the events dated inside it in
`Decisions::world_events`; `resolve_turn` fires them (`world_events::fire`): it records them with the season index,
applies the one-off effects (potential output, reputation, relations) and reports `Event::WorldEvent`. The events
then act while they are active:

| Effect (`kind`) | Acts on | When |
|---|---|---|
| `approval` (group or all, points, seasons) | target approval, a shock labelled with the event in the "why" decomposition | turn |
| `output` (factor, seasons) | target output gap (`economy::step_economy`); output recovers by the gap smoothing afterwards | turn |
| `potential` (factor) | potential output, once | firing |
| `running_cost` (factor, seasons) | running cost of the network and project operation (`economy::close_budget`) | turn |
| `reputation`, `relation` (points) | reputation, relations with the listed neighbours (all when empty), once | firing |
| `law_capital` (policies, factor, seasons) | political capital to enact the listed laws (`policy::enact_capital_cost`) | plan |
| `research_cost`, `research_time` (nodes, factor, seasons) | cost and research time (rounded, at least one season) of the listed knowledge nodes | plan |
| `research_open` (node) | the node can be researched only after its event (the tree's `earliest_year` stays the lower bound) | from firing |
| `cholera_imports` (factor, seasons) | expected imported cholera cases (`epidemic::expected_imports`) | turn |

"Turn" effects with `seasons = n` act in the season of the news and the `n - 1` following ones (`turn_active`);
"plan" effects act on the decisions of the `n` planning rounds after the news (`plan_active`), since the player
reads the news after the season; `seasons = 0` means lasting. Events dated before the first season of a campaign
(a package that starts later than 1950) count as past: only their lasting research and law effects apply, they
make no front page. A test checks that every `research_open` event falls in the `earliest_year` of its node and
that every node named by an effect exists in `regions/common/knowledge_tree.toml`.

## Closed transport links

A season of the simulated years whose closed links cost the economy enough gives a story of weight 2 (`actions/transport_news.rs`). Lines that are only slow do not count, neither in the cost nor in the number, and the story says so. A line that snow blocked for some hours is not told and not in the number; the cost of the waiting is in the sum. The least cost is a share of the output of the country in the season (`LEAST_SHARE`): EUR 5 M in 2028, 9.6 M in 2100 with the growth of a campaign without decisions. The story names the costliest line, cause and length of its closure, the number of closed lines, and the cost of all of them. It needs the transport links of the economic model (`economy.md`, section 5d), not the simulated news.

A line that stays closed into the next season comes back:

- "still closed", when its new season costs at least twice what was told and the line does not open in it;
- "open again", in the season in which it opens, with the cost of all closed lines over the seasons since the first story. The model knows no cost of a single line in the economy, so the story does not claim one.

In campaigns from 1950 to 2100 without decisions, Austria, 73 simulated years, seeds 1, 2 and 3 give 15, 13 and 10 stories on a closed line (2.1, 1.8 and 1.4 in ten years) and 5, 8 and 6 on an open one, on 19, 20 and 15 front pages. "Still closed" did not occur: the longest closures of the rules last 110 days, so nearly all end in their second season.

These counts are from before snow only slowed the lines (`docs/research/transport.md`, section 20). With seed 1 the seasons over the limit went from 17 to 14 since; the stories have not been counted again.

The link "Show on the map" leads to the line in the layer "Transport" (`views.md`) as long as the season is the last one played.

The page keeps the id of a story only. The id of a closure holds its figures (`closure:<cause>:<first day>:<days>:<closed links>:<cost>:<link>`, with `closure-on:` and `closure-end:` for a line that comes back), so a save has no new field, and an older build leaves the story out. When the package changes and has no such link any more, the story is missing on its page.

## Travel of persons

Both only with the coupling `passengers` (`actions/travel_news.rs`); nothing reads them back.

- **Season report:** one line when closed, slow and broken lines cost the travellers at least 3 million hours in a season, with the main cause and the line with the largest loss. In a campaign from 2023 with seed 1 this happens in 3 of 60 seasons (winters 2024, 2033 and 2037); a usual winter costs 1 to 3 million hours.
- **Newspaper:** a story of weight 2 when a line of `transport/passengers/openings.csv` opens (id `opening:<work>`). Lines of one work share the story. It gives length and time, and no number of passengers. Works of the player have none yet.

## Newspaper

After a season with news a folded paper lies at the lower left of the map (hidden while a build tool is open); a click opens the front page, the cross
puts it away (the News button of the top bar opens the latest front page again). A front page has the
masthead, the edition number and the season, the lead story (the event with the highest `weight`, then the
earliest) with headline, deck, picture, caption, credit line, dateline and text, the box "What it means for your
term" with the effects of the lead story in words (`world_events::effect_lines`), and in the side column the other
stories of the season with their own effect boxes, or the earlier front pages. Older, Newer and Archive browse all
front pages of the campaign. Nothing blocks the season loop. Automated runs show the paper only on request:
`UPSTREAM_NEWS=paper`, `1` (latest front page), `archive`, or `UPSTREAM_NEWS_PAGE=N` (0 oldest, -1 latest).

Pictures: `frontend/assets/news/<event id>.jpg` when `credits.cfg` has a section with that id; 30 of the 41
events have one. All come from Wikimedia Commons under public domain (17), CC0 (2), CC BY (2) or CC BY-SA (9),
scaled to at most 640 x 480 px (1.5 MB in all); `credits.cfg` records title, author, licence, licence URL, source
URL, the attribution shown under the picture and a caption, `CREDITS.md` the same as a table. The shader
`newsprint.gdshader` prints them as a 45-degree halftone on paper without changing the files. The smoke test
(`frontend/scripts/news_checks.gd`) checks the first front pages, that every picture has all credit fields, an
allowed licence, an event of that id and the size limit, and that the fonts load. Fonts: Old Standard TT and
UnifrakturMaguntia, SIL Open Font License (`frontend/assets/fonts/`, with the licence texts).

## Events

| Date | Event | Table | Effects in the game | Picture |
|---|---|---|---|---|
| 1950-03-23 | WMO founded (`wmo_founded`) | common | research cost -15 % (lasting): `nmhs` | none |
| 1950-06-25 | Korean boom (`korean_war_boom`) | common | running cost +1.3 % (6 seasons); approval Industry and energy producers +3 (6 seasons) | Public domain |
| 1955-05-15 | State Treaty (`state_treaty`) | austria | approval all groups +4 (4 seasons); reputation +5 | Public domain |
| 1957-07-01 | Geophysical Year (`igy`) | common | research cost -15 % (6 seasons): `weather_stations`, `radiosonde`, `evaporation_pans`, `groundwater_wells` | none |
| 1957-10-04 | Space race (`sputnik`) | common | research time -20 % (lasting): `surface_water_mapping`, `satellite_precipitation`, `soil_moisture_satellite`, `grace`, `swot`; research cost -10 % (lasting): `surface_water_mapping`, `satellite_precipitation`, `soil_moisture_satellite`, `grace`, `swot` | Public domain |
| 1960-04-01 | Weather satellite (`tiros1`) | common | research cost -10 % (lasting): `wmo_exchange`, `nwp_ensemble` | Public domain |
| 1962-09-27 | Silent Spring (`silent_spring`) | common | approval Environmental groups +4 (2 years) | Public domain |
| 1963-04-27 | World Weather Watch (`world_weather_watch`) | common | opens `wmo_exchange`; research cost -20 % (lasting): `wmo_exchange` | none |
| 1965-01-01 | Hydrological Decade (`hydrological_decade`) | common | research cost -20 % (10 years): `stream_gauges`, `rating_curves`, `groundwater_wells`, `evaporation_pans`, `hydrological_model`, `isotopes` | Public domain |
| 1970-04-22 | Earth Day (`earth_day`) | common | approval Environmental groups +5 (2 years); political capital of Environmental flow -15 % (2 years) | Public domain |
| 1972-07-23 | Landsat (`landsat1`) | common | opens `surface_water_mapping` | Public domain |
| 1973-08-29 | Cholera in Naples (`naples_cholera`) | austria | cholera imports x3 (2 seasons) | none |
| 1973-10-17 | Oil crisis (`oil_crisis_1973`) | common | running cost +1 % (2 years); output -2 % (6 seasons) | Public domain |
| 1977-03-14 | UN Water Conference (`un_water_conference`) | common | research cost -10 % (lasting): `water_quality_lab`, `health_surveillance` | none |
| 1978-11-05 | Zwentendorf (`zwentendorf`) | austria | approval Environmental groups +5 (2 years); approval Water utilities -3 (4 seasons) | CC BY-SA 4.0 |
| 1979-01-16 | Second oil crisis (`oil_crisis_1979`) | common | running cost +0.6 % (3 years); output -1 % (6 seasons) | Public domain |
| 1979-02-12 | Climate conference (`climate_conference_1979`) | common | research cost -10 % (lasting): `climate_downscaling`, `ghg_scenarios` | none |
| 1979-08-01 | Medium-range forecasts (`ecmwf_forecast`) | common | opens `nwp_ensemble` | none |
| 1984-12-19 | Hainburg (`hainburg`) | austria | approval Environmental groups +6 (3 years); approval Water utilities -3 (4 seasons); political capital of Environmental flow -15 % (5 years) | CC BY-SA 4.0 |
| 1986-04-26 | Chernobyl (`chernobyl`) | common | approval Farmers -5 (4 seasons); approval Environmental groups +4 (2 years); research cost -15 % (lasting): `water_quality_lab` | CC BY-SA 2.0 |
| 1989-06-27 | Iron Curtain opens (`iron_curtain`) | austria | potential output +1 % (lasting); relations Czechia, Slovakia, Hungary, Slovenia +10 | CC BY-SA 3.0 |
| 1989-11-09 | Berlin Wall (`berlin_wall`) | common | none (news only) | Public domain |
| 1990-08-30 | IPCC report (`ipcc_far`) | common | opens `ghg_scenarios`; research cost -10 % (lasting): `ghg_scenarios` | none |
| 1992-06-03 | Earth Summit (`rio_summit`) | common | reputation +3; approval Environmental groups +3 (4 seasons) | none |
| 1993-04-30 | World Wide Web (`world_wide_web`) | common | research cost -10 % (lasting): `wmo_exchange`, `data_treaty`, `satellite_precipitation`, `flood_forecasting`, `drought_warning` | CC BY-SA 3.0 |
| 1994-06-29 | Danube Convention (`danube_convention`) | austria | relations all neighbours +5; research cost -10 % (lasting): `water_quality_lab` | CC BY-SA 4.0 |
| 1995-01-01 | EU accession (`eu_accession`) | austria | potential output +1 % (lasting); approval Farmers -5 (2 years); approval Industry and energy producers +3 (2 years) | Public domain |
| 1997-11-27 | TRMM (`trmm`) | common | opens `satellite_precipitation` | Public domain |
| 2000-12-22 | Water Framework Directive (`wfd`) | austria | political capital of Environmental flow, Fertiliser limit -20 % (lasting); research cost -10 % (lasting): `water_quality_lab`, `groundwater_wells`; approval Environmental groups +2 (4 seasons) | CC BY-SA 4.0 |
| 2002-01-01 | Euro (`euro_cash`) | austria | approval all groups -2 (4 seasons) | none |
| 2002-03-17 | GRACE (`grace`) | common | opens `grace` | Public domain |
| 2002-08-08 | Flood of 2002 (`flood_2002`) | austria | research cost -20 % (lasting): `flood_forecasting`, `hydrological_model` | CC BY-SA 3.0 |
| 2008-09-15 | Financial crisis (`financial_crisis`) | common | output -4 % (6 seasons); approval Industry and energy producers -3 (4 seasons) | CC BY 2.0 |
| 2009-11-02 | SMOS (`smos`) | common | opens `soil_moisture_satellite` | CC BY 2.0 |
| 2010-07-28 | Right to water (`right_to_water`) | common | approval Households and cities +2 (4 seasons); reputation +2 | CC0 |
| 2014-04-03 | Copernicus (`copernicus`) | common | research cost -20 % (lasting): `surface_water_mapping`, `swot` | CC BY-SA 2.0 FR |
| 2015-12-12 | Paris Agreement (`paris_agreement`) | common | reputation +3; approval Environmental groups +3 (2 years); political capital of Energy and transport transition -15 % (2 years) | Public domain |
| 2020-03-11 | COVID-19 (`covid`) | common | output -6 % (3 seasons); research cost -20 % (lasting): `health_surveillance` | Public domain |
| 2022-02-24 | Energy crisis (`energy_crisis_2022`) | common | running cost +1.6 % (2 years); output -1 % (4 seasons) | CC0 |
| 2022-12-16 | SWOT (`swot`) | common | opens `swot` | Public domain |
| 2023-11-14 | AI weather (`ai_weather`) | common | opens `ai_weather` | none |

## Reasons and sources

- **1950-03-23 WMO founded** (`wmo_founded`, verified). Common standards and technical help lower the cost of building a national hydromet service; the 15 % is a game value. Source: WMO Convention in force 23 March 1950: https://en.wikipedia.org/wiki/World_Meteorological_Organization
- **1950-06-25 Korean boom** (`korean_war_boom`, derived). The Korean War boom raised commodity prices sharply in 1950 and 1951 and lifted European exports. Running cost +1.3 % until the end of 1951: wholesale prices in Austria rose by 5.1 % more than the cost of living (WIFO), and materials are a quarter of the running cost of a water supplier. Industry approval +3 is a game value. Source: Start of the war 25 June 1950: https://en.wikipedia.org/wiki/Korean_War ; the commodity price boom of 1950 and 1951 is recalled, not checked
- **1955-05-15 State Treaty** (`state_treaty`, verified). The end of the occupation lifted the national mood and Austria's standing; all groups +4 for 4 seasons, reputation +5. Source: Austrian State Treaty signed 15 May 1955 in the Belvedere, Vienna: https://en.wikipedia.org/wiki/Austrian_State_Treaty ; https://www.oesterreich.gv.at (Staatsvertrag 1955)
- **1957-07-01 Geophysical Year** (`igy`, verified). The IGY paid for and coordinated stations and upper-air soundings; observing instruments cost 15 % less while it lasts (6 seasons, July 1957 to December 1958). Source: IGY 1 July 1957 to 31 December 1958, 67 countries: https://en.wikipedia.org/wiki/International_Geophysical_Year
- **1957-10-04 Space race** (`sputnik`, verified). The space race that followed Sputnik (NASA 1958, weather and Earth observation satellites in the 1960s) sped up satellite technology; satellite research nodes take 20 % less time and cost 10 % less, lasting. Source: Launch 4 October 1957, 58 cm, period about 96 min: https://nssdc.gsfc.nasa.gov/nmc/spacecraft/display.action?id=1957-001B ; https://en.wikipedia.org/wiki/Sputnik_1
- **1960-04-01 Weather satellite** (`tiros1`, verified). Satellite cloud images improved analyses and forecasts and later fed numerical models; WMO data exchange and numerical prediction cost 10 % less, lasting. Source: TIROS-1 launched 1 April 1960: https://science.nasa.gov/mission/tiros/ ; https://en.wikipedia.org/wiki/TIROS-1
- **1962-09-27 Silent Spring** (`silent_spring`, verified). Silent Spring is widely credited with starting the modern environmental movement; environmentalists +4 approval for 2 years. Source: Published 27 September 1962 by Houghton Mifflin: https://en.wikipedia.org/wiki/Silent_Spring
- **1963-04-27 World Weather Watch** (`world_weather_watch`, derived). World Weather Watch (approved by the Fourth WMO Congress, April 1963) created the global exchange the node stands for; the node opens with it and costs 20 % less. Source: World Weather Watch established 1963: https://en.wikipedia.org/wiki/World_Weather_Watch ; the day is the close of the Fourth Congress (1 to 27 April 1963, recalled)
- **1965-01-01 Hydrological Decade** (`hydrological_decade`, verified). The IHD (1965 to 1974) funded networks, training and representative basins; hydrometric research costs 20 % less for its ten years (40 seasons). Source: International Hydrological Decade 1965 to 1974: https://en.unesco.org/themes/water-security/hydrology/about-us ; https://en.wikipedia.org/wiki/International_Hydrological_Programme
- **1970-04-22 Earth Day** (`earth_day`, verified). 1970 marks the political breakthrough of environmental protection; environmentalists +5 approval for 2 years and environmental-flow laws need 15 % less political capital for 2 years. Source: Earth Day 22 April 1970, 20 million participants: https://en.wikipedia.org/wiki/Earth_Day ; European Conservation Year 1970 of the Council of Europe (recalled, no page checked)
- **1972-07-23 Landsat** (`landsat1`, verified). Landsat 1 is the start of satellite surface-water mapping; the node opens with it. Source: Launched 23 July 1972, 18-day repeat: https://landsat.gsfc.nasa.gov/satellites/landsat-1/ ; https://en.wikipedia.org/wiki/Landsat_1
- **1973-08-29 Cholera in Naples** (`naples_cholera`, derived). The 1973 Naples outbreak (El Tor cholera of the seventh pandemic) raised the risk of imported cases for a neighbour of Italy; imports x3 for 2 seasons. Source: 1973 cholera epidemic in Naples (El Tor, mussels): Maurizio et al. 2025, Open Medicine 20, 20241029, doi 10.1515/med-2024-1029 (abstract read); the day is approximate (first cases late August 1973, recalled)
- **1973-10-17 Oil crisis** (`oil_crisis_1973`, verified). The 1973 oil shock quadrupled the oil price (about 3 to 12 USD per barrel) and ended the post-war boom. Running cost +1 % for 2 years: wholesale prices in Austria rose by up to 5.1 % more than consumer prices (WIFO, World Bank), and materials are a quarter of the running cost of a water supplier. Output -2 % for 6 seasons is a game value. Source: Embargo from 17 October 1973, price about fourfold by 1974: https://en.wikipedia.org/wiki/1973_oil_crisis ; https://history.state.gov/milestones/1969-1976/oil-embargo
- **1977-03-14 UN Water Conference** (`un_water_conference`, verified). The Mar del Plata Action Plan led to the International Drinking Water Supply and Sanitation Decade (1981 to 1990) and to water-quality monitoring programmes; quality laboratories and health surveillance cost 10 % less, lasting. Source: UN Water Conference, Mar del Plata, from 14 March 1977, first action plan on the right to drinking water: https://en.wikipedia.org/wiki/United_Nations_Water_Conference ; International Drinking Water Supply and Sanitation Decade 1981 to 1990 (recalled)
- **1978-11-05 Zwentendorf** (`zwentendorf`, verified). The referendum made the anti-nuclear movement a political force and turned energy policy to hydropower; environmentalists +5 for 2 years, utilities -3 for 4 seasons. Source: Referendum 5 November 1978, 50.47 % no: https://en.wikipedia.org/wiki/1978_Austrian_nuclear_power_referendum ; Zwentendorf: https://en.wikipedia.org/wiki/Zwentendorf_Nuclear_Power_Plant
- **1979-01-16 Second oil crisis** (`oil_crisis_1979`, verified). The 1979 oil crisis roughly doubled the oil price. Running cost +0.6 % for 3 years: wholesale prices in Austria rose by up to 4.1 % more than consumer prices (WIFO, World Bank), and materials are a quarter of the running cost of a water supplier. Output -1 % for 6 seasons is a game value. Source: Shah left Iran 16 January 1979; price roughly doubled 1979 to 1980: https://en.wikipedia.org/wiki/1979_oil_crisis
- **1979-02-12 Climate conference** (`climate_conference_1979`, verified). The conference launched the World Climate Programme, the root of later climate assessments; climate research nodes cost 10 % less, lasting. Source: First World Climate Conference, Geneva, 12 to 23 February 1979: https://en.wikipedia.org/wiki/World_Climate_Conference
- **1979-08-01 Medium-range forecasts** (`ecmwf_forecast`, verified). The first operational medium-range forecasts of ECMWF open the numerical prediction node. Source: First operational medium-range forecast 1 August 1979: https://www.ecmwf.int/en/about/who-we-are/history ; https://en.wikipedia.org/wiki/European_Centre_for_Medium-Range_Weather_Forecasts
- **1984-12-19 Hainburg** (`hainburg`, verified). The Hainburg occupation stopped the dam (Christmas truce of 21 December 1984), led to the Donau-Auen National Park (1996) and made river ecology a political issue; environmentalists +6 for 3 years, utilities -3 for 4 seasons, environmental-flow laws need 15 % less political capital for 5 years. Source: Occupation from 8 December 1984, police operation 19 December, truce 21 December: https://en.wikipedia.org/wiki/Occupation_of_the_Hainburger_Au ; Donau-Auen National Park 1996: https://www.donauauen.at
- **1986-04-26 Chernobyl** (`chernobyl`, verified). Chernobyl fallout hit farming in Central Europe and pushed governments to build radioactivity monitoring of food and water; farmers -5 for 4 seasons, environmentalists +4 for 2 years, quality laboratories cost 15 % less, lasting. Source: Accident 26 April 1986, fallout over Europe: https://www.iaea.org/topics/chornobyl ; https://en.wikipedia.org/wiki/Chernobyl_disaster
- **1989-06-27 Iron Curtain opens** (`iron_curtain`, verified). The opening of the East brought trade and growth to Austria in the 1990s; potential output +1 % (lasting), relations with Czechia, Slovakia, Hungary and Slovenia +10. Source: Mock and Horn cut the fence on 27 June 1989: https://en.wikipedia.org/wiki/Pan-European_Picnic ; https://en.wikipedia.org/wiki/Alois_Mock
- **1989-11-09 Berlin Wall** (`berlin_wall`, verified). No direct effect: the economic and diplomatic effects of the opening of the East are country events (for Austria: iron_curtain in regions/austria/world_events.toml). Source: Opening of the Berlin Wall 9 November 1989: https://en.wikipedia.org/wiki/Fall_of_the_Berlin_Wall
- **1990-08-30 IPCC report** (`ipcc_far`, derived). The first IPCC assessment is the start of the scenario work the node stands for; the node opens with it and costs 10 % less. Source: IPCC First Assessment Report, Sundsvall, August 1990, about 0.3 C per decade: https://www.ipcc.ch/report/climate-change-the-ipcc-1990-and-1992-assessments/ ; https://en.wikipedia.org/wiki/IPCC_First_Assessment_Report ; day of adoption recalled (27 to 30 August 1990)
- **1992-06-03 Earth Summit** (`rio_summit`, verified). Rio set the frame of later climate diplomacy; reputation +3 and environmentalists +3 for 4 seasons. Source: UNCED, Rio de Janeiro, 3 to 14 June 1992: https://www.un.org/en/conferences/environment/rio1992 ; https://en.wikipedia.org/wiki/Earth_Summit
- **1993-04-30 World Wide Web** (`world_wide_web`, verified). Free web software made the exchange of observations and model data over the Internet cheap; data-exchange nodes cost 10 % less, lasting. Source: Web software released into the public domain 30 April 1993: https://en.wikipedia.org/wiki/History_of_the_World_Wide_Web ; https://en.wikipedia.org/wiki/World_Wide_Web
- **1994-06-29 Danube Convention** (`danube_convention`, verified). The convention created the ICPDR and its transnational monitoring network; relations with all neighbours +5, quality laboratories cost 10 % less, lasting. Source: Signed 29 June 1994 in Sofia, in force 1998: https://www.icpdr.org/about-icpdr/danube-river-protection-convention ; https://en.wikipedia.org/wiki/International_Commission_for_the_Protection_of_the_Danube_River
- **1995-01-01 EU accession** (`eu_accession`, verified). Accession widened the market and cut agricultural prices; potential output +1 % (lasting), farmers -5 for 2 years, industry +3 for 2 years. Source: Accession 1 January 1995, referendum 12 June 1994 with 66.6 % yes: https://en.wikipedia.org/wiki/1995_enlargement_of_the_European_Union ; https://en.wikipedia.org/wiki/1994_Austrian_European_Union_membership_referendum
- **1997-11-27 TRMM** (`trmm`, verified). TRMM is the first of the satellite precipitation missions behind the node; the node opens with it. Source: Launched 27 November 1997 (28 November local time): https://gpm.nasa.gov/missions/trmm ; https://en.wikipedia.org/wiki/Tropical_Rainfall_Measuring_Mission
- **2000-12-22 Water Framework Directive** (`wfd`, verified). The directive made monitoring and ecological flows a legal duty; environmental-flow and fertiliser laws need 20 % less political capital (lasting), quality laboratories and monitoring wells cost 10 % less, environmentalists +2 for 4 seasons. Source: Directive 2000/60/EC, published and in force 22 December 2000: https://eur-lex.europa.eu/eli/dir/2000/60/oj ; https://en.wikipedia.org/wiki/Water_Framework_Directive
- **2002-01-01 Euro** (`euro_cash`, derived). Perceived inflation rose well above measured inflation after the changeover ('Teuro'); all groups -2 for 4 seasons. Source: Euro cash 1 January 2002, schilling 1925 to 2002: https://en.wikipedia.org/wiki/Euro_banknotes ; https://en.wikipedia.org/wiki/Austrian_schilling ; perceived inflation: https://en.wikipedia.org/wiki/Teuro
- **2002-03-17 GRACE** (`grace`, verified). GRACE opens the gravimetry node (useful only for large basins, see knowledge_tree.toml). Source: Launched 17 March 2002: https://en.wikipedia.org/wiki/GRACE_and_GRACE-FO
- **2002-08-08 Flood of 2002** (`flood_2002`, verified). After the 2002 floods Europe built EFAS and Austria improved its forecasting; flood forecasting and hydrological models cost 20 % less, lasting. The flood itself is in the observed weather. Source: August 2002 floods, Kamp and Danube: https://en.wikipedia.org/wiki/2002_European_floods ; EFAS developed after the 2002 floods: https://www.efas.eu/en/about-efas
- **2008-09-15 Financial crisis** (`financial_crisis`, verified). The 2008 crisis led to the 2009 recession (Austria: real GDP about -3.8 % in 2009); output -4 % for 6 seasons, industry -3 for 4 seasons. Source: Lehman bankruptcy 15 September 2008: https://en.wikipedia.org/wiki/Bankruptcy_of_Lehman_Brothers ; Austria 2009 real GDP -3.8 %: IMF data table of https://en.wikipedia.org/wiki/Economy_of_Austria (secondary)
- **2009-11-02 SMOS** (`smos`, verified). SMOS is the first soil-moisture satellite of the node; the node opens with it. Source: Launched 2 November 2009: https://en.wikipedia.org/wiki/Soil_Moisture_and_Ocean_Salinity
- **2010-07-28 Right to water** (`right_to_water`, verified). Resolution 64/292 raised the expectations of citizens; households +2 for 4 seasons, reputation +2. Source: UN General Assembly resolution 64/292 of 28 July 2010: https://en.wikipedia.org/wiki/Human_right_to_water_and_sanitation
- **2014-04-03 Copernicus** (`copernicus`, verified). Free and open Landsat (2008) and Copernicus (2013 data policy) data cut the cost of satellite water mapping; surface-water mapping and SWOT-class altimetry cost 20 % less, lasting. Source: Sentinel-1A launched 3 April 2014: https://www.esa.int/Applications/Observing_the_Earth/Copernicus/Sentinel-1 ; free data policy: Commission Delegated Regulation (EU) No 1159/2013 ; Landsat free since 2008: Woodcock et al. 2008, Science 320, 1011, doi 10.1126/science.320.5879.1011a
- **2015-12-12 Paris Agreement** (`paris_agreement`, verified). Paris raised the standing of countries with climate laws; reputation +3, environmentalists +3 for 2 years, the energy-transition law needs 15 % less political capital for 2 years. Source: Adopted 12 December 2015: https://unfccc.int/process-and-meetings/the-paris-agreement ; https://en.wikipedia.org/wiki/Paris_Agreement
- **2020-03-11 COVID-19** (`covid`, derived). The 2020 recession (Austria: real GDP -6.3 %); output -6 % for 3 seasons; the pandemic strengthened health surveillance (cost -20 %, lasting). Source: WHO pandemic declaration 11 March 2020: https://en.wikipedia.org/wiki/COVID-19_pandemic ; Austria 2020 real GDP -6.3 %: IMF data table of https://en.wikipedia.org/wiki/Economy_of_Austria (secondary)
- **2022-02-24 Energy crisis** (`energy_crisis_2022`, derived). The 2022 energy crisis raised gas and power prices several times over. Running cost +1.6 % for 2 years: wholesale prices in Austria rose by up to 11.4 % more than consumer prices (Statistics Austria, World Bank), and materials are a quarter of the running cost of a water supplier; the electricity of the network has its own price. Output -1 % for 4 seasons is a game value. Source: Invasion 24 February 2022 and the energy crisis: https://en.wikipedia.org/wiki/2022_global_energy_crisis
- **2022-12-16 SWOT** (`swot`, verified). SWOT opens the altimetry node. Source: Launched 16 December 2022: https://swot.jpl.nasa.gov/ ; https://cnes.fr/en/projects/swot
- **2023-11-14 AI weather** (`ai_weather`, verified). The GraphCast publication marks AI weather models as usable; the node opens with it. Source: Lam et al. 2023, Science 382, 1416, doi 10.1126/science.adi2336, published 14 November 2023

<!-- 41 events, 30 pictures -->

## Open points

- The status `verified` means the date and fact are given by the named page; the pages were opened for the
  checked numbers (Austrian GDP 2009 and 2020, the Zwentendorf and EU referendum results, the Mock and Horn
  ceremony, the Mar del Plata conference, the Naples paper) and the links were checked for existence, the other
  well-known dates were not read in full.
- Dates marked `derived` rest partly on recall (the day of the World Weather Watch decision, the adoption of the
  first IPCC report, the first cholera cases in Naples) and should be checked against primary sources.
- Effect sizes are game values, but for the running cost of the price shocks (last section); the economic ones are scaled to the order of magnitude of the cited recessions and
  price shocks, not fitted.
- The Austrian table holds Naples 1973 because Italy is a neighbour; a country table for another region would
  choose its own neighbourhood events.
- Events have no regional reach inside the country yet (all effects are national).

## Running cost from recorded prices (2026-12-29)

Until 2026-12-29 the rise of the running cost was a game value (+8, +15, +10 and +20 %). It now follows recorded prices of Austria: materials are 25 % of the running cost of a water supplier (`[water_costs]` of
`economy2.toml`), and an event raises them by what wholesale prices rose more than consumer prices, in the mean of the years that the effect lasts. The general rise of prices is no part, because the game counts in real money.

    factor = 1 + 0.25 * (wholesale index / consumer index - 1)

| Event | Wholesale prices | Consumer prices | Real rise against the year before the event | Factor |
|---|---|---|---|---|
| Korea, 1950 to 1951 | index 551 (1950), 740 (1951), 822 (1952), WIFO, Statistische Übersichten 1953, table 2.2 | cost of living 547.7, 700.1, 819.0, the same, table 2.3 | 5.1 % (1951), 0 (1952) | 1.013 |
| Oil crisis 1973 | +15.1 % (1974), +6.4 % (1975), WIFO-Monatsberichte 3/1976 | +9.5 %, +8.4 % (World Bank, `FP.CPI.TOTL`) | 5.1 %, 3.1 % | 1.010 |
| Oil crisis 1979 | about +4.4 % (1979, from its parts), +8.6 % (1980), +8.1 % (1981), WIFO-Monatsberichte 12/1979 and 3/1982 | +3.7, +6.3, +6.8 % | 0.7, 2.8, 4.1 % | 1.006 |
| Energy crisis 2022 | +20.9 % (2022), -1.7 % (2023), Statistik Austria through the Economic Chamber | +8.5, +7.8 % | 11.4, 1.6 % | 1.016 |

- The electricity of the network has its own price in the game (`energy.rs`), so the old +20 % of 2022 counted a part of it twice. The electricity of single works is in neither figure; that is a gap.
- The values of 1980 and 1981 were read in excerpts of the monthly report, not in the report itself.
- The prices are those of Austria for every region, because the table is common.
- **Still game design:** approval, output, reputation, relations, laws, cost and time of research. They carry the mark "Estimate, fewer than five cases" (`docs/design/feature-classes.md`, section 16).
