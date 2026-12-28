//! Limits on irrigation by the level of the groundwater, as a water authority imposes them.
//!
//! Every unit has two levels: a *limit* level (the lower end of the natural range) and a higher *warning* level.
//! The restrictive phase begins when the head falls below the limit and ends when it rises above the middle between
//! limit and warning. Until the end of the first calendar year of a phase the crops listed in the region table may not
//! be irrigated, from the next year on no crop; methods that save water (drip lines) stay exempt.
//!
//! An authority may divide its land into sub-regions with levels of their own ([`Zone`]). The parts of a unit that lie
//! in different sub-regions then open and close one by one, all on the one head of the unit.

use toml::Value;

/// Limit and warning level of a unit, m above sea level.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Levels {
    pub limit_m: f64,
    pub warning_m: f64,
}

/// Part of a unit with levels of its own.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Zone {
    /// Name of the sub-region; empty for the land of the unit outside all sub-regions.
    pub name: String,
    pub unit: usize,
    /// Share of the irrigated land of the unit, 0 to 1.
    pub share: f64,
    pub levels: Levels,
    /// Calendar year in which the running restrictive phase began.
    pub since: Option<i32>,
}

/// `[restriction]` of the region table.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct RestrictionTable {
    /// First year of the authority's rule in the units marked `level_rule`.
    pub from_year: i32,
    /// Crops that lose their water in the first calendar year of a phase.
    pub first_year_crops: Vec<String>,
    /// Irrigation methods that are never restricted.
    pub exempt_methods: Vec<String>,
}

impl RestrictionTable {
    pub fn parse(region: &Value) -> Result<Option<Self>, String> {
        let Some(t) = region.get("restriction") else {
            return Ok(None);
        };
        let names = |key: &str| -> Result<Vec<String>, String> {
            t.get(key)
                .and_then(Value::as_array)
                .ok_or(format!("restriction: missing list {key}"))?
                .iter()
                .map(|v| Ok(v.as_str().ok_or(format!("restriction: {key}"))?.to_string()))
                .collect()
        };
        Ok(Some(Self {
            from_year: t
                .get("from_year")
                .and_then(Value::as_integer)
                .ok_or("restriction: missing from_year")? as i32,
            first_year_crops: names("first_year_crops")?,
            exempt_methods: names("exempt_methods")?,
        }))
    }
}

/// What a field group loses in a restrictive phase.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Standing {
    #[default]
    Exempt,
    /// Loses its water from the second calendar year on.
    Later,
    /// Loses its water at once.
    First,
}

/// Phase of every unit.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct LevelRule {
    levels: Vec<Option<Levels>>,
    /// Units where the authority of the region applies the rule on its own.
    authority: Vec<bool>,
    from_year: i32,
    /// Calendar year in which the running restrictive phase began.
    since: Vec<Option<i32>>,
    /// Share of the farms of every unit that keep the rule, 0 to 1 (0 = no rule in the unit).
    kept: Vec<f64>,
    /// Units divided into sub-regions: their parts, which replace the level of the unit. Empty in a save
    /// from before there were any; such a game keeps the one level.
    #[serde(default)]
    zones: Vec<Zone>,
    /// Closed share of the land of every unit by its zones: for the crops of the first year, and for all others.
    #[serde(default)]
    closed: Vec<Option<[f64; 2]>>,
}

/// Starts or ends a restrictive phase at head `h`.
fn follow(since: &mut Option<i32>, l: &Levels, h: f64, year: i32) {
    if h < l.limit_m {
        since.get_or_insert(year);
    } else if h > 0.5 * (l.limit_m + l.warning_m) {
        *since = None;
    }
}

impl LevelRule {
    pub fn new(levels: Vec<Option<Levels>>, authority: Vec<bool>, from_year: i32) -> Self {
        assert_eq!(levels.len(), authority.len());
        Self {
            zones: Vec::new(),
            closed: Vec::new(),
            since: vec![None; levels.len()],
            kept: vec![0.0; levels.len()],
            levels,
            authority,
            from_year,
        }
    }

    /// The rule with the units of `zones` divided into sub-regions.
    pub fn with_zones(mut self, zones: Vec<Zone>) -> Self {
        self.closed = vec![
            None;
            if zones.is_empty() {
                0
            } else {
                self.levels.len()
            }
        ];
        for z in &zones {
            self.closed[z.unit] = Some([0.0; 2]);
        }
        self.zones = zones;
        self
    }

    /// Takes the heads of the day; `law(u)` = share of the farms of unit `u` that keep the rule under
    /// the law of the country (0 = no such law). The authority's own rule counts for all farms.
    pub fn update(&mut self, head_m: &[f64], year: i32, law: impl Fn(usize) -> f64) {
        for (u, since) in self.since.iter_mut().enumerate() {
            let own = self.authority[u] && year >= self.from_year;
            self.kept[u] = if own { 1.0 } else { law(u).clamp(0.0, 1.0) };
            let applies = self.kept[u] > 0.0;
            let (Some(l), true, Some(&h)) = (self.levels[u], applies, head_m.get(u)) else {
                *since = None;
                continue;
            };
            follow(since, &l, h, year);
        }
        for c in self.closed.iter_mut().flatten() {
            *c = [0.0; 2];
        }
        for z in &mut self.zones {
            match head_m.get(z.unit) {
                Some(&h) if self.kept[z.unit] > 0.0 => follow(&mut z.since, &z.levels, h, year),
                _ => z.since = None,
            }
            if let (Some(start), Some(c)) = (z.since, self.closed[z.unit].as_mut()) {
                c[0] += z.share;
                c[1] += if year > start { z.share } else { 0.0 };
            }
        }
    }

    /// Share of the irrigated land of unit `u` in a restrictive phase, 0 to 1.
    pub fn closed_share(&self, u: usize) -> f64 {
        match self.closed.get(u) {
            Some(Some(c)) => c[0].min(1.0),
            _ => f64::from(u8::from(self.since.get(u).is_some_and(Option::is_some))),
        }
    }

    /// The sub-regions with their state.
    pub fn zones(&self) -> &[Zone] {
        &self.zones
    }

    /// Whether unit `u`, or a part of it, is in the restrictive phase.
    pub fn restricted(&self, u: usize) -> bool {
        self.closed_share(u) > 0.0
    }

    /// Share of the fields of `standing` in unit `u` that may not be irrigated in `year`.
    pub fn barred_share(&self, u: usize, standing: Standing, year: i32) -> f64 {
        if let Some(Some(c)) = self.closed.get(u) {
            let share = match standing {
                Standing::Exempt => 0.0,
                Standing::First => c[0],
                Standing::Later => c[1],
            };
            return share.min(1.0) * self.kept[u];
        }
        let barred = match (self.since.get(u).copied().flatten(), standing) {
            (None, _) | (_, Standing::Exempt) => false,
            (Some(_), Standing::First) => true,
            (Some(start), Standing::Later) => year > start,
        };
        if barred { self.kept[u] } else { 0.0 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two sub-regions of a unit close one after the other; the land outside them keeps its water.
    #[test]
    fn sub_regions_close_their_part_of_a_unit() {
        let l = |limit_m: f64| Levels {
            limit_m,
            warning_m: limit_m + 1.0,
        };
        let zone = |name: &str, share: f64, limit: f64| Zone {
            name: name.into(),
            unit: 0,
            share,
            levels: l(limit),
            since: None,
        };
        let mut r = LevelRule::new(vec![Some(l(100.0)); 2], vec![true, true], 1998)
            .with_zones(vec![zone("a", 0.3, 100.0), zone("b", 0.2, 99.0)]);
        r.update(&[99.5, 99.5], 2022, |_| 0.0);
        assert_eq!([r.closed_share(0), r.closed_share(1)], [0.3, 1.0]);
        assert_eq!(r.barred_share(0, Standing::First, 2022), 0.3);
        assert_eq!(r.barred_share(0, Standing::Later, 2022), 0.0);
        r.update(&[98.9, 101.0], 2023, |_| 0.0);
        assert_eq!([r.closed_share(0), r.closed_share(1)], [0.5, 0.0]);
        assert_eq!(r.barred_share(0, Standing::Later, 2023), 0.3);
        assert_eq!(r.barred_share(0, Standing::Exempt, 2023), 0.0);
        // "b" opens above 99.5, "a" only above 100.5.
        r.update(&[100.0, 101.0], 2023, |_| 0.0);
        assert!(r.restricted(0) && r.closed_share(0) == 0.3);
        r.update(&[100.6, 101.0], 2023, |_| 0.0);
        assert!(!r.restricted(0));
    }

    #[test]
    fn a_phase_begins_at_the_limit_and_ends_above_the_middle() {
        let l = Some(Levels {
            limit_m: 100.0,
            warning_m: 101.0,
        });
        let mut r = LevelRule::new(vec![l, l, None], vec![true, false, true], 1998);
        let no_law = |_: usize| 0.0;
        r.update(&[99.0; 3], 1997, no_law);
        assert!(!r.restricted(0), "the rule is not in force yet");
        r.update(&[99.9; 3], 2022, no_law);
        assert_eq!(
            [r.restricted(0), r.restricted(1), r.restricted(2)],
            [true, false, false]
        );
        assert_eq!(r.barred_share(0, Standing::First, 2022), 1.0);
        assert_eq!(r.barred_share(0, Standing::Later, 2022), 0.0);
        assert_eq!(r.barred_share(0, Standing::Exempt, 2023), 0.0);
        // Above the limit, below the middle: the phase goes on, and the second year bars the rest.
        r.update(&[100.4; 3], 2023, no_law);
        assert_eq!(r.barred_share(0, Standing::Later, 2023), 1.0);
        r.update(&[100.6; 3], 2023, no_law);
        assert!(!r.restricted(0));
        // A law of the country reaches the units without a rule of their own.
        r.update(&[99.0; 3], 2023, |_| 0.7);
        assert!(r.restricted(1) && !r.restricted(2));
        assert_eq!(r.barred_share(1, Standing::First, 2023), 0.7);
    }
}
