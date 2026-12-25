//! Snow on the lines and the winter service that clears it.
//!
//! Lying snow closes no line: ploughs and points heating keep it open, slower and with less capacity while it snows and until the next round
//! of the winter service after it ([`SnowDay`]). The snow that falls between two rounds decides how the road looks. Where a day brings more than the winter
//! service can clear, stuck lorries and fallen trees may close the line for hours (`ClosureState::add`). Closures for avalanche
//! danger are another matter (`Cause::AvalancheDanger`).
//!
//! The snowfall is that of the units, at the height of the line: the unit mean temperature moved by the lapse rate.

use serde::{Deserialize, Serialize};

use super::Transport;
use super::closures::Exposure;
use super::graph::{Graph, Mode};
use super::rules::{TransportRules, WinterRules};

/// What the snow of a day does to a line.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct SnowDay {
    pub day: i32,
    pub link: u16,
    /// Hours until the line is clear again.
    pub hours: f64,
    /// Shares of the usual speed over the whole line and of the capacity at its worst place.
    pub speed: f64,
    pub capacity: f64,
    /// Km in the open with more snow than the winter service can clear.
    pub deep_km: f64,
}

#[derive(Clone, Copy, Debug)]
struct Part {
    link: u16,
    unit: usize,
    km: f64,
    /// Share of the length of the line.
    share: f64,
    elevation_m: Option<f64>,
    rail: bool,
    /// Hours between two rounds of the winter service.
    cycle: f64,
    /// Snow between two rounds from which the road is covered, cm.
    cover_cm: f64,
}

/// The lines of a country in the open and their winter service.
#[derive(Clone, Debug)]
pub struct Lines {
    /// By link.
    parts: Vec<Part>,
    rules: WinterRules,
}

impl WinterRules {
    /// Shares of speed and capacity with `cm` of snow in a day on a road whose round takes `cycle` hours.
    fn road(&self, cm: f64, cycle: f64, cover_cm: f64) -> (f64, f64) {
        let rate = cm / self.fall_hours.value;
        let class = self.rate_cm_h.value.partition_point(|x| *x < rate);
        let (speed, capacity) = (
            self.road_speed.value[class],
            self.road_capacity.value[class],
        );
        if rate * cycle > cover_cm {
            let c = &self.covered.value;
            (speed.min(c[0]), capacity.min(c[1]))
        } else {
            (speed, capacity)
        }
    }

    fn rail(&self, cm: f64) -> (f64, f64) {
        let class = self.rail_cm_day.value.partition_point(|x| *x <= cm);
        match class.checked_sub(1) {
            Some(i) => (self.rail_speed.value[i], self.rail_capacity.value[i]),
            None => (1.0, 1.0),
        }
    }
}

impl Lines {
    pub fn new(t: &Transport) -> Self {
        Self::of(&t.graph, &t.exposure, &t.rules)
    }

    pub fn of(graph: &Graph, exposure: &Exposure, rules: &TransportRules) -> Self {
        let w = &rules.winter;
        let parts = exposure
            .in_the_open(rules.closures.least_open_km.value)
            .filter(|p| graph.links[p.0].mode != Mode::Water)
            .map(|(link, unit, km, elevation_m)| {
                let l = &graph.links[link];
                let class = usize::from(l.protection_years < rules.protection.main_years.value);
                Part {
                    link: link as u16,
                    unit: unit as usize,
                    km,
                    share: (km / l.km).min(1.0),
                    elevation_m,
                    rail: l.mode == Mode::Rail,
                    cycle: w.cycle_hours.value[class] / w.service.value,
                    cover_cm: w.cover_cm.value[class],
                }
            })
            .collect();
        Self {
            parts,
            rules: w.clone(),
        }
    }

    /// The lines that a day slows down; precipitation and air temperature by unit, height of the units, and the temperature below which
    /// it snows.
    pub fn day(
        &self,
        day: i32,
        precip_mm: &[f64],
        air_c: &[f64],
        elevation_m: &[f64],
        snow_below_c: f64,
    ) -> Vec<SnowDay> {
        let r = &self.rules;
        let mut out = Vec::new();
        for parts in self.parts.chunk_by(|a, b| a.link == b.link) {
            let mut x = SnowDay {
                day,
                link: parts[0].link,
                hours: 0.0,
                speed: 1.0,
                capacity: 1.0,
                deep_km: 0.0,
            };
            let mut delay = 0.0;
            for p in parts {
                let above = elevation_m[p.unit] - p.elevation_m.unwrap_or(elevation_m[p.unit]);
                let cm = precip_mm[p.unit] * r.cm_per_mm.value;
                if cm < r.least_cm.value
                    || air_c[p.unit] + above / 1000.0 * r.lapse_c_km.value >= snow_below_c
                {
                    continue;
                }
                let (speed, capacity) = if p.rail {
                    r.rail(cm)
                } else {
                    r.road(cm, p.cycle, p.cover_cm)
                };
                delay += p.share * (1.0 / speed - 1.0);
                x.capacity = x.capacity.min(capacity);
                x.hours = r.fall_hours.value + p.cycle;
                if cm >= r.deep_cm.value[usize::from(p.rail)] {
                    x.deep_km += p.km;
                }
            }
            x.speed = 1.0 / (1.0 + delay);
            if x.speed < 1.0 || x.capacity < 1.0 || x.deep_km > 0.0 {
                out.push(x);
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::super::graph::tests::square;
    use super::super::rules;
    use super::*;

    const UNITS: &str = "link,unit,km,open_km,wet10,wet20,wet50,wet100,wet200,wet500,elevation_m\n\
        road:N0-N1,0,5,5,0,0,0,0,0,0,500\n\
        road:N0-N1,1,5,5,0,0,0,0,0,0,500\n\
        road:N1-N3,0,10,10,0,0,0,0,0,0,1000\n\
        rail:N0-N1,0,5,5,0,0,0,0,0,0,1000\n";

    fn lines(service: f64) -> (Lines, Graph) {
        let mut r = rules::parse(rules::tests::TEXT).unwrap();
        r.winter.service.value = service;
        let mut g = square(0.0, 1);
        let other = g.link("road:N1-N3").unwrap();
        g.links[other].protection_years = 30.0;
        let x = Exposure::parse(&g, UNITS, &r).unwrap();
        (Lines::of(&g, &x, &r), g)
    }

    #[test]
    fn snow_slows_a_line_by_its_depth_its_height_and_its_winter_service() {
        let (l, g) = lines(1.0);
        let at = |l: &Lines, mm: f64, air: f64| {
            let mut out = l.day(3, &[mm, 0.0], &[air, air], &[1000.0, 1000.0], 0.0);
            out.sort_by_key(|x| x.link);
            out
        };
        let of = |v: &[SnowDay], id: &str| {
            let k = g.link(id).unwrap();
            v.iter().find(|x| usize::from(x.link) == k).copied()
        };
        let (main, other, rail) = ("road:N0-N1", "road:N1-N3", "rail:N0-N1");
        assert!(at(&l, 0.5, -10.0).is_empty() && at(&l, 20.0, 5.0).is_empty());
        // Just below the limit at 1,000 m it rains at 500 m.
        let v = at(&l, 8.0, -1.0);
        assert!(of(&v, main).is_none() && of(&v, rail).unwrap().speed > 0.95);
        let slow = of(&v, other).unwrap();
        // 8 cm in 12 hours: more than 1 cm in a round of 5 hours covers the state road.
        assert!((slow.speed - 0.65).abs() < 1e-12 && slow.hours == 17.0);
        // Half of the main road has snow; the round of 3 hours keeps it in the class of the snowfall.
        let v = at(&l, 8.0, -9.0);
        let x = of(&v, main).unwrap();
        assert!((1.0 / x.speed - 1.0 - 0.5 * (1.0 / 0.906 - 1.0)).abs() < 1e-12);
        assert!((x.hours, x.deep_km) == (15.0, 0.0));
        // More snow is never faster, and the deep snow is measured.
        let v2 = at(&l, 30.0, -9.0);
        assert!(of(&v2, main).unwrap().speed < x.speed && of(&v2, main).unwrap().deep_km == 5.0);
        // The railway counts as blocked only by more snow than the road.
        let y = of(&v2, rail).unwrap();
        assert!(y.speed < 1.0 && y.deep_km == 5.0);
        assert!(of(&at(&l, 25.0, -9.0), rail).unwrap().deep_km == 0.0);
        assert!(of(&at(&l, 25.0, -9.0), main).unwrap().deep_km == 5.0);
        // Five rounds in the time of one keep the state road free of a cover.
        let (better, _) = lines(5.0);
        let y = of(&at(&better, 8.0, -9.0), other).unwrap();
        assert!(y.speed > slow.speed && y.hours < slow.hours);
    }
}
