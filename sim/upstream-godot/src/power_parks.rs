//! Wind and solar parks the player builds: the kinds, the rules of their size
//! (`regions/common/power_parks.toml`) and the expected generation of a site. The parks run in the hourly
//! electricity balance (`power.rs`, `docs/modules/hydropower.md`), so they exist only when a
//! region enables it.

use upstream_sim::power::UnitWeather;
use upstream_sim::waterbodies::Defaults;
use upstream_sim::weather::calendar::days_from_civil;

use crate::package::{Package, VARIABLES};

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum ParkKind {
    Wind,
    Solar,
}

impl ParkKind {
    /// Id of the project and of the build tool.
    pub fn id(self) -> &'static str {
        match self {
            Self::Wind => "wind_park",
            Self::Solar => "solar_park",
        }
    }

    pub fn parse(id: &str) -> Option<Self> {
        [Self::Wind, Self::Solar].into_iter().find(|k| k.id() == id)
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Wind => "Wind park",
            Self::Solar => "Solar park",
        }
    }
}

/// Size of the parks of one kind.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ParkLimits {
    /// Capacity per area of a park, MW/km2, and the share of the open land it may take.
    pub density_mw_km2: f64,
    pub area_share: f64,
    /// Smallest and largest order, MW.
    pub min_mw: f64,
    pub max_mw: f64,
    /// Greatest mean elevation of the unit, m.
    pub max_elevation_m: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ParkRules {
    pub wind: ParkLimits,
    pub solar: ParkLimits,
    /// Years at the end of the wind record behind the expected generation.
    pub yield_years: usize,
}

impl ParkRules {
    pub fn parse(text: &str) -> Result<Self, String> {
        let table = Defaults::from_layers(&[text])?;
        let get = |key: String| {
            let v = table.number(&format!("{key}.value"))?;
            if v.is_finite() && v > 0.0 {
                Ok(v)
            } else {
                Err(format!("power_parks.toml: {key} must be positive"))
            }
        };
        let limits = |s: &str| -> Result<ParkLimits, String> {
            Ok(ParkLimits {
                density_mw_km2: get(format!("{s}.density_mw_km2"))?,
                area_share: get(format!("{s}.area_share"))?,
                min_mw: get(format!("{s}.min_mw"))?,
                max_mw: get(format!("{s}.max_mw"))?,
                max_elevation_m: get(format!("{s}.max_elevation_m"))?,
            })
        };
        Ok(Self {
            wind: limits("wind")?,
            solar: limits("solar")?,
            yield_years: get("yield.years".into())? as usize,
        })
    }

    pub fn of(&self, kind: ParkKind) -> &ParkLimits {
        match kind {
            ParkKind::Wind => &self.wind,
            ParkKind::Solar => &self.solar,
        }
    }
}

/// A working or ordered park of the player.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Park {
    pub unit: usize,
    pub kind: ParkKind,
    /// MW that run (after the condition of the plant).
    pub mw: f64,
}

/// Weather of `unit` on the package day `d`.
pub(crate) fn unit_weather(package: &Package, d: usize, unit: usize) -> UnitWeather {
    let at = (d * package.units() + unit) * VARIABLES;
    let v = &package.forcing[at..at + VARIABLES];
    UnitWeather {
        wind_2m_ms: f64::from(v[5]),
        radiation_mj: f64::from(v[4]),
        t_mean_c: 0.5 * (f64::from(v[1]) + f64::from(v[2])),
    }
}

/// Days since 1970-01-01.
pub(crate) fn day_number(d: crate::calendar::Date) -> i64 {
    days_from_civil(i64::from(d.year), i64::from(d.month), i64::from(d.day))
}

#[cfg(test)]
mod tests {
    use super::*;

    const RULES: &str = include_str!("../../../regions/common/power_parks.toml");

    #[test]
    fn the_shipped_rules_are_complete() {
        let r = ParkRules::parse(RULES).unwrap();
        assert_eq!(r.of(ParkKind::Wind).density_mw_km2, 5.0);
        assert_eq!(r.of(ParkKind::Solar).density_mw_km2, 170.0);
        assert!(ParkRules::parse(&RULES.replace("value = 5.0", "value = -5.0")).is_err());
        assert!(ParkRules::parse("").is_err());
    }

    #[test]
    fn kinds_go_by_their_project() {
        for k in [ParkKind::Wind, ParkKind::Solar] {
            assert_eq!(ParkKind::parse(k.id()), Some(k));
        }
        assert_eq!(ParkKind::parse("hydropower"), None);
    }
}
