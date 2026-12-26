//! Snow, heat and cold on the lines, and the winter service that clears the snow.
//!
//! Lying snow closes no line: ploughs and points heating keep it open, slower and with less capacity ([`SnowDay`]). For main roads and railways the values
//! are those of whole days in records of traffic ([`DayClass`]); on other roads, which no record covers, the line is slower while it
//! snows and until the next round of the winter service after it, and the snow that falls between two rounds decides how the road
//! looks. Where a day brings more than the winter service can clear, stuck lorries and fallen trees may close the line for hours
//! (`ClosureState::add`). Closures for avalanche danger are another matter (`Cause::AvalancheDanger`).
//!
//! Heat and cold slow the railway only ([`Lines::temperature`]).
//!
//! The weather is that of the units, at the height of the line: the unit mean temperature moved by the lapse rate.

use serde::{Deserialize, Serialize};

use super::Transport;
use super::closures::{Cause, Exposure, Restriction};
use super::graph::{Graph, Mode};
use super::rules::{DayClass, TransportRules, WinterRules};

/// What the snow of a day does to a line.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SnowDay {
    pub day: i32,
    pub link: u16,
    /// Hours until the line is clear again.
    pub hours: f64,
    /// Shares of the usual speed over the whole line and of the capacity at its worst place.
    pub speed: f64,
    pub capacity: f64,
    /// Mean number of short closures by this snow: km in the open with more than the winter service can clear, times the rate for a km.
    pub stuck: f64,
}

#[derive(Clone, Copy, Debug)]
struct Part {
    link: u16,
    unit: usize,
    km: f64,
    /// Share of the length of the line.
    share: f64,
    elevation_m: Option<f64>,
    class: Class,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Class {
    Rail,
    MainRoad,
    OtherRoad,
}

impl Part {
    /// Temperature of the air at the height of the line.
    fn air(&self, air_c: &[f64], elevation_m: &[f64], r: &WinterRules) -> f64 {
        let unit = elevation_m[self.unit];
        let above = unit - self.elevation_m.unwrap_or(unit);
        air_c[self.unit] + above / 1000.0 * r.lapse_c_km.value
    }
}

/// The lines of a country in the open and their winter service.
#[derive(Clone, Debug)]
pub struct Lines {
    /// By link.
    parts: Vec<Part>,
    rules: WinterRules,
}

impl WinterRules {
    /// Shares of speed and capacity with `cm` of snow in a day on a road without a record.
    fn road(&self, cm: f64) -> (f64, f64) {
        let rate = cm / self.fall_hours.value;
        let class = self.rate_cm_h.value.partition_point(|x| *x < rate);
        let (speed, capacity) = (
            self.road_speed.value[class],
            self.road_capacity.value[class],
        );
        if rate * self.round() > self.cover_cm.value {
            let c = &self.covered.value;
            (speed.min(c[0]), capacity.min(c[1]))
        } else {
            (speed, capacity)
        }
    }

    /// Hours between two rounds of the winter service.
    fn round(&self) -> f64 {
        self.cycle_hours.value / self.service.value
    }
}

impl Lines {
    pub fn new(t: &Transport) -> Self {
        Self::of(&t.graph, &t.exposure, &t.rules)
    }

    pub fn of(graph: &Graph, exposure: &Exposure, rules: &TransportRules) -> Self {
        let parts = exposure
            .in_the_open(rules.closures.least_open_km.value)
            .filter(|p| graph.links[p.0].mode != Mode::Water)
            .map(|(link, unit, km, elevation_m)| {
                let l = &graph.links[link];
                Part {
                    link: link as u16,
                    unit: unit as usize,
                    km,
                    share: (km / l.km).min(1.0),
                    elevation_m,
                    class: match l.mode {
                        Mode::Rail => Class::Rail,
                        _ if l.protection_years < rules.protection.main_years.value => {
                            Class::OtherRoad
                        }
                        _ => Class::MainRoad,
                    },
                }
            })
            .collect();
        Self {
            parts,
            rules: rules.winter.clone(),
        }
    }

    /// The lines that a day slows down; precipitation and air temperature by unit, height of the units, and the temperature below which
    /// it snows.
    pub fn snow(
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
                stuck: 0.0,
            };
            let mut delay = 0.0;
            for p in parts {
                let cm = precip_mm[p.unit] * r.cm_per_mm.value;
                if cm < r.least_cm.value || p.air(air_c, elevation_m, r) >= snow_below_c {
                    continue;
                }
                let classes = match p.class {
                    Class::Rail => &r.rail,
                    Class::MainRoad => &r.main_road,
                    Class::OtherRoad => {
                        let (speed, capacity) = r.road(cm);
                        delay += p.share * (1.0 / speed - 1.0);
                        x.capacity = x.capacity.min(capacity);
                        x.hours = x.hours.max(r.fall_hours.value + r.round());
                        if cm >= r.deep_cm.value {
                            x.stuck += p.km * r.stuck_per_km.value;
                        }
                        continue;
                    }
                };
                let Some(c) = classes.iter().rev().find(|c| cm >= c.from) else {
                    continue;
                };
                // The records hold for the winter service of today: with fewer rounds the snow lies longer.
                delay += p.share * (1.0 / c.speed - 1.0) / r.service.value;
                x.capacity = x.capacity.min(c.capacity);
                x.hours = x.hours.max(c.hours);
                x.stuck += p.km * c.stuck_per_km;
            }
            x.speed = 1.0 / (1.0 + delay);
            if x.speed < 1.0 || x.capacity < 1.0 || x.stuck > 0.0 {
                out.push(x);
            }
        }
        out
    }

    /// The railways that the heat or the cold of a day slows down; air: daily mean of the units.
    pub fn temperature(&self, day: i32, air_c: &[f64], elevation_m: &[f64]) -> Vec<Restriction> {
        let r = &self.rules;
        let mut out = Vec::new();
        for parts in self.parts.chunk_by(|a, b| a.link == b.link) {
            if parts[0].class != Class::Rail {
                continue;
            }
            for (cause, classes) in [(Cause::Heat, &r.heat), (Cause::Cold, &r.cold)] {
                let reached = |air: f64| {
                    let met = |c: &&DayClass| match cause {
                        Cause::Heat => air >= c.from,
                        _ => air <= c.from,
                    };
                    classes.iter().rev().find(met)
                };
                let (mut delay, mut capacity, mut hours) = (0.0, 1.0_f64, 0.0_f64);
                for p in parts {
                    if let Some(c) = reached(p.air(air_c, elevation_m, r)) {
                        delay += p.share * (1.0 / c.speed - 1.0);
                        capacity = capacity.min(c.capacity);
                        hours = hours.max(c.hours);
                    }
                }
                if hours > 0.0 {
                    let from = f64::from(day);
                    out.push(Restriction {
                        link: parts[0].link,
                        cause,
                        from,
                        until: from + hours / 24.0,
                        speed: 1.0 / (1.0 + delay),
                        capacity,
                    });
                }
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

    /// Speed of a line with the speed `s` on 5 of its km.
    fn partly(g: &Graph, id: &str, s: f64) -> f64 {
        1.0 / (1.0 + 5.0 / g.links[g.link(id).unwrap()].km * (1.0 / s - 1.0))
    }

    #[test]
    fn snow_slows_a_line_by_its_depth_its_height_and_its_class() {
        let (l, g) = lines(1.0);
        let at = |l: &Lines, mm: f64, air: f64| {
            l.snow(3, &[mm, 0.0], &[air, air], &[1000.0, 1000.0], 0.0)
        };
        let of = |v: &[SnowDay], id: &str| {
            let k = g.link(id).unwrap();
            v.iter().find(|x| usize::from(x.link) == k).copied()
        };
        let (main, other, rail) = ("road:N0-N1", "road:N1-N3", "rail:N0-N1");
        assert!(at(&l, 0.5, -10.0).is_empty() && at(&l, 20.0, 5.0).is_empty());
        // Just below the limit at 1,000 m it rains at 500 m.
        let v = at(&l, 8.0, -1.0);
        assert!(of(&v, main).is_none());
        let x = of(&v, rail).unwrap();
        assert!(
            (x.speed - partly(&g, rail, 0.98)).abs() < 1e-12 && (x.hours, x.stuck) == (48.0, 0.0)
        );
        let slow = of(&v, other).unwrap();
        // 8 cm in 12 hours: more than 1 cm in a round of 5 hours covers the state road.
        assert!((slow.speed - 0.65).abs() < 1e-12 && slow.hours == 17.0);
        // Half of the main road has snow.
        let v = at(&l, 8.0, -9.0);
        let x = of(&v, main).unwrap();
        assert!((x.speed - partly(&g, main, 0.99)).abs() < 1e-12);
        assert!((x.hours, x.stuck) == (48.0, 0.0));
        // More snow is never faster, and roads and railways have their own chance of a short closure.
        let v2 = at(&l, 31.0, -9.0);
        assert!(of(&v2, main).unwrap().speed < x.speed);
        for (id, km, rate) in [(main, 5.0, 0.003), (other, 10.0, 0.003), (rail, 5.0, 0.007)] {
            assert!(
                (of(&v2, id).unwrap().stuck - km * rate).abs() < 1e-12,
                "{id}"
            );
        }
        assert!((of(&v2, rail).unwrap().speed - partly(&g, rail, 0.89)).abs() < 1e-12);
        assert!((of(&at(&l, 16.0, -9.0), rail).unwrap().stuck - 0.015).abs() < 1e-12);
        assert!(of(&at(&l, 16.0, -9.0), main).unwrap().stuck == 0.0);
        // Five rounds in the time of one keep the state road free of a cover; the main road gains too.
        let (better, _) = lines(5.0);
        let v = at(&better, 8.0, -9.0);
        let y = of(&v, other).unwrap();
        assert!(y.speed > slow.speed && y.hours < slow.hours);
        assert!(of(&v, main).unwrap().speed > x.speed);
    }

    #[test]
    fn heat_and_cold_slow_the_railway_at_the_height_of_the_line() {
        let (l, g) = lines(1.0);
        let rail = g.link("rail:N0-N1").unwrap();
        // The railway lies at 1,000 m in a unit of 2,000 m: 6.5 degrees warmer than the unit.
        let at = |air: f64| l.temperature(4, &[air, air], &[2000.0, 1000.0]);
        assert!(at(17.5).is_empty() && at(-15.0).is_empty() && at(0.0).is_empty());
        for (air, cause, speed, capacity) in [
            (17.7, Cause::Heat, 0.98, 0.99),
            (19.7, Cause::Heat, 0.97, 0.98),
            (-15.2, Cause::Cold, 0.99, 0.98),
            (-20.2, Cause::Cold, 0.99, 0.95),
            (-25.2, Cause::Cold, 0.98, 0.92),
        ] {
            let v = at(air);
            assert_eq!(v.len(), 1, "{air}");
            assert_eq!((usize::from(v[0].link), v[0].cause), (rail, cause));
            let want = partly(&g, "rail:N0-N1", speed);
            assert!((v[0].speed - want).abs() < 1e-12 && v[0].capacity == capacity);
            assert_eq!((v[0].from, v[0].until), (4.0, 5.0));
        }
    }
}
