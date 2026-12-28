//! Limits on irrigation by the level of the groundwater, as a water authority imposes them.
//!
//! Every unit has two levels: a *limit* level (the lower end of the natural range) and a higher *warning* level.
//! The restrictive phase begins when the head falls below the limit and ends when it rises above the middle between
//! limit and warning. Until the end of the first calendar year of a phase the crops listed in the region table may not
//! be irrigated, from the next year on no crop; methods that save water (drip lines) stay exempt.

use toml::Value;

/// Limit and warning level of a unit, m above sea level.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Levels {
    pub limit_m: f64,
    pub warning_m: f64,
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
}

impl LevelRule {
    pub fn new(levels: Vec<Option<Levels>>, authority: Vec<bool>, from_year: i32) -> Self {
        assert_eq!(levels.len(), authority.len());
        Self {
            since: vec![None; levels.len()],
            kept: vec![0.0; levels.len()],
            levels,
            authority,
            from_year,
        }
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
            if h < l.limit_m {
                since.get_or_insert(year);
            } else if h > 0.5 * (l.limit_m + l.warning_m) {
                *since = None;
            }
        }
    }

    /// Whether unit `u` is in the restrictive phase.
    pub fn restricted(&self, u: usize) -> bool {
        self.since.get(u).is_some_and(Option::is_some)
    }

    /// Share of the fields of `standing` in unit `u` that may not be irrigated in `year`.
    pub fn barred_share(&self, u: usize, standing: Standing, year: i32) -> f64 {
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
