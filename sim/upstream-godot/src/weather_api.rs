//! GDScript interface of the weather on the map (`weather_map.rs`, `docs/modules/weather-map.md`):
//! a further `#[godot_api]` block of `UpstreamSim` for the season playback of
//! `frontend/scripts/weather.gd`.

use godot::prelude::*;

use crate::{
    UpstreamSim,
    weather_map::{self, Event, Raster},
};

/// Longest side of the weather raster, blocks (about 160 x 106 on the country map).
const MAX_SIDE: usize = 160;
/// Most events the playback marks in a season (the largest).
const MAX_EVENTS: usize = 8;

impl UpstreamSim {
    /// Raster of the display grid of the loaded package.
    fn weather_raster(&self) -> Option<Raster> {
        let game = self.game.as_ref()?;
        let grid = self.views.as_ref()?.grid();
        Some(Raster::new(
            grid.width,
            grid.height,
            &grid.unit,
            game.package().units(),
            MAX_SIDE,
        ))
    }

    /// Flash floods and hazards of the last season in the player's units, largest first.
    fn weather_events(&self) -> Vec<Event> {
        let Some(game) = self.game.as_ref() else {
            return Vec::new();
        };
        let w = &game.weather;
        let own = |u: usize| {
            game.package()
                .owners
                .as_ref()
                .is_none_or(|o| o.neighbour.get(u).is_none_or(Option::is_none))
        };
        let day_of = |date| w.dates.iter().position(|d| *d == date);
        let mut flash = Vec::new();
        let r = &game.subdaily;
        for (u, peak) in r.season.iter().enumerate() {
            let Some(p) = peak else { continue };
            if !r.is_flash(u) || !own(u) {
                continue;
            }
            let Some(day) = day_of(p.date) else { continue };
            let hour = p
                .hours_m3s
                .iter()
                .enumerate()
                .max_by(|a, b| a.1.total_cmp(b.1))
                .map(|x| x.0);
            let area = r.upstream_km2.get(u).copied().unwrap_or(1.0).max(1e-6);
            flash.push(Event {
                day,
                hour,
                unit: u,
                kind: "flash_flood".into(),
                magnitude: p.peak_m3s / area,
            });
        }
        flash.sort_by(|a, b| b.magnitude.total_cmp(&a.magnitude));
        let mut hazards: Vec<Event> = self
            .last
            .as_ref()
            .map(|report| {
                report
                    .hazards
                    .iter()
                    .filter(|(_, e)| own(e.unit))
                    .filter_map(|(date, e)| {
                        Some(Event {
                            day: day_of(*date)?,
                            hour: None,
                            unit: e.unit,
                            kind: e.kind.id().into(),
                            magnitude: e.magnitude,
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();
        hazards.sort_by(|a, b| b.magnitude.total_cmp(&a.magnitude));
        // Flash floods first, then the hazards, so a season full of floods keeps its largest.
        flash.into_iter().chain(hazards).take(MAX_EVENTS).collect()
    }
}

#[godot_api(secondary)]
impl UpstreamSim {
    /// The weather of the last season for the playback; empty before the first season.
    ///
    /// - `days`, `dates` (ISO dates), `season`, `year`;
    /// - `width`, `height` (blocks of the raster), `texel_cells` (display cells per block side);
    /// - `fields`: `days x height x width x 4` floats, per block rain (mm a day), snowfall (mm a
    ///   day, with the model's undercatch correction), cloud cover (0 to 1), wind at 2 m (m/s);
    /// - `wind_from` (degrees from north the wind comes from, a display field) and `wind_to`
    ///   (unit vector it blows towards, map x east and z south) per day;
    /// - `drift_cells`: displacement of the fields while two days blend, display cells a day;
    /// - basin means per day: `rain`, `snow` (mm), `cloud`, `wind` (m/s), and `max` (largest unit
    ///   precipitation, mm);
    /// - `events`: flash floods and hazards of the player's units, largest first, each `day`,
    ///   `hour` (-1 unknown), `unit`, `kind` (`flash_flood`, `debris_flow`, `avalanche`, `ice_jam`),
    ///   `magnitude`, `x`, `z` (the unit's centre, display cells);
    /// - `slow_days`: days the playback shows hour by hour.
    #[func]
    fn season_weather(&self) -> VarDictionary {
        let mut d = VarDictionary::new();
        let (Some(game), Some(rt), Some(raster)) = (
            self.game.as_ref(),
            self.views.as_ref(),
            self.weather_raster(),
        ) else {
            return d;
        };
        let w = &game.weather;
        let days = w.days();
        if days == 0 {
            return d;
        }
        let area: Vec<f64> = game.package().reaches.iter().map(|r| r.area_km2).collect();
        let texels = raster.width * raster.height;
        let mut fields = vec![0.0f32; days * texels * 4];
        let mut channel = vec![0.0f32; area.len()];
        for day in 0..days {
            let units = &w.units[day];
            let pick: [fn(&weather_map::UnitDay) -> f32; 4] =
                [|x| x.rain_mm, |x| x.snow_mm, |x| x.cloud, |x| x.wind_ms];
            for (c, get) in pick.iter().enumerate() {
                for (v, x) in channel.iter_mut().zip(units) {
                    *v = get(x);
                }
                let field = raster.field(&channel);
                let out = &mut fields[day * texels * 4..(day + 1) * texels * 4];
                for (t, v) in field.iter().enumerate() {
                    out[t * 4 + c] = *v;
                }
            }
        }
        let basin: Vec<weather_map::BasinWeather> =
            (0..days).map(|day| w.basin_day(day, &area)).collect();
        let series = |f: fn(&weather_map::BasinWeather) -> f64| -> PackedFloat32Array {
            basin.iter().map(|b| f(b) as f32).collect()
        };
        let from = w.wind_from();
        let to: PackedVector2Array = from
            .iter()
            .map(|&f| {
                let v = weather_map::towards(f);
                Vector2::new(v[0] as f32, v[1] as f32)
            })
            .collect();
        let grid = rt.grid();
        let events = self.weather_events();
        let max_mm: Vec<f64> = basin.iter().map(|b| b.max_mm).collect();
        let slow: PackedInt32Array = weather_map::slow_days(&events, &max_mm, &w.settings)
            .into_iter()
            .map(|x| x as i32)
            .collect();
        let mut list = VarArray::new();
        for e in &events {
            let mut x = VarDictionary::new();
            let c = grid.centroid(e.unit);
            x.set("day", e.day as i64);
            x.set("hour", e.hour.map_or(-1, |h| h as i64));
            x.set("unit", e.unit as i64);
            x.set("kind", e.kind.as_str());
            x.set("magnitude", e.magnitude);
            x.set("x", c[0]);
            x.set("z", c[1]);
            list.push(&x.to_variant());
        }
        let cell_km = rt.cell_m() / 1000.0;
        let extent = grid.width.max(grid.height) as f64;
        let drift = (w.settings.drift_km_per_day / cell_km.max(1e-6)).min(0.25 * extent);
        d.set("days", days as i64);
        d.set(
            "dates",
            &w.dates
                .iter()
                .map(|x| GString::from(x.to_string().as_str()))
                .collect::<PackedStringArray>(),
        );
        d.set("season", w.dates[0].season().name());
        d.set("year", i64::from(w.dates[0].season_year()));
        d.set("width", raster.width as i64);
        d.set("height", raster.height as i64);
        d.set("texel_cells", raster.texel_cells as i64);
        d.set("fields", &PackedFloat32Array::from(fields.as_slice()));
        d.set(
            "wind_from",
            &from
                .iter()
                .map(|&x| x as f32)
                .collect::<PackedFloat32Array>(),
        );
        d.set("wind_to", &to);
        d.set("drift_cells", drift);
        d.set("rain", &series(|b| b.rain_mm));
        d.set("snow", &series(|b| b.snow_mm));
        d.set("cloud", &series(|b| b.cloud));
        d.set("wind", &series(|b| b.wind_ms));
        d.set("max", &series(|b| b.max_mm));
        d.set("events", &list);
        d.set("slow_days", &slow);
        d
    }

    /// Rain of every hour of day `day` of the last season on the raster of `season_weather`:
    /// `24 x height x width` floats, mm in the hour (the cascade of the hourly step where a unit
    /// runs it, else the day's rain spread evenly). Empty for a day outside the season.
    #[func]
    fn season_weather_hours(&self, day: i64) -> PackedFloat32Array {
        let (Some(game), Some(raster)) = (self.game.as_ref(), self.weather_raster()) else {
            return PackedFloat32Array::new();
        };
        let w = &game.weather;
        if day < 0 || day as usize >= w.days() {
            return PackedFloat32Array::new();
        }
        let hours = w.hour_rain(day as usize);
        let mut out = Vec::with_capacity(24 * raster.width * raster.height);
        let mut channel = vec![0.0f32; hours.len()];
        for h in 0..24 {
            for (v, x) in channel.iter_mut().zip(&hours) {
                *v = x[h];
            }
            out.extend(raster.field(&channel));
        }
        PackedFloat32Array::from(out.as_slice())
    }
}
