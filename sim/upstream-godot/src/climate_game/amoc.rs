//! Collapse of the Atlantic overturning circulation (AMOC) in the game: the lever of the sandbox, its
//! course over the years and the change it makes to the weather (`upstream_sim::amoc`, equations and
//! sources there; `docs/modules/climate-game.md`, section 3).
//!
//! The collapse acts beside the warming, on the same days and at the same places: the record days of a
//! coming season, the generated days after the record, and the weather of the previews. Without a
//! collapse nothing here changes a bit. Campaigns and scenarios never set one.

use std::path::Path;

use upstream_sim::amoc::{AmocPattern, AmocRules, Collapse};
use upstream_sim::climate_delta::UnitPerturbation;
use upstream_sim::weather::calendar::civil_from_days;

use super::ClimateGame;
use crate::{
    calendar::Date,
    package::{Package, VARIABLES},
};

/// Rules of every region and the pattern of this one.
pub const RULES_FILE: &str = "amoc.toml";
pub const PATTERN_FILE: &str = "amoc_pattern.csv";

/// The four seasons with their calendar months.
const SEASONS: [(&str, [u8; 3]); 4] = [
    ("winter", [12, 1, 2]),
    ("spring", [3, 4, 5]),
    ("summer", [6, 7, 8]),
    ("autumn", [9, 10, 11]),
];

/// Rules and regional pattern of the collapse.
#[derive(Clone, Debug)]
pub struct AmocModel {
    pub rules: AmocRules,
    pub pattern: AmocPattern,
}

impl AmocModel {
    pub fn parse(rules: &str, pattern: &str) -> Result<Self, String> {
        Ok(Self {
            rules: AmocRules::parse(rules)?,
            pattern: AmocPattern::parse(pattern)?,
        })
    }

    /// The tables of `region`; `Ok(None)` for a region without a pattern (the lever is not offered).
    pub fn load(regions_dir: &Path, region: &str) -> Result<Option<Self>, String> {
        let rules = regions_dir.join("common").join(RULES_FILE);
        let pattern = regions_dir.join(region).join(PATTERN_FILE);
        if !rules.exists() || !pattern.exists() {
            return Ok(None);
        }
        let read = |p: &Path| {
            std::fs::read_to_string(p).map_err(|e| format!("cannot read {}: {e}", p.display()))
        };
        Self::parse(&read(&rules)?, &read(&pattern)?).map(Some)
    }

    /// Changes one day (`units x 6` values) of calendar `month` by the loss `extra`.
    pub fn perturb_day(
        &self,
        values: &mut [f32],
        month: u8,
        extra: f64,
        units: &[UnitPerturbation],
    ) {
        self.pattern.perturb_day(values, month, extra, |u| {
            units.get(u).or(units.last()).and_then(|p| p.undercatch)
        });
    }

    /// Changes consecutive days from epoch day `first_day` on.
    pub fn perturb_days(
        &self,
        values: &mut [f32],
        first_day: i64,
        extra: f64,
        units: &[UnitPerturbation],
        per_day: usize,
    ) {
        if extra == 0.0 {
            return;
        }
        for (d, day) in values.chunks_mut(per_day).enumerate() {
            let (_, month, _) = civil_from_days(first_day + d as i64);
            self.perturb_day(day, month as u8, extra, units);
        }
    }
}

/// The collapse of a game, kept in the save.
#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct AmocState {
    /// The collapse chosen, if any.
    pub(super) collapse: Option<Collapse>,
    /// Loss already in the record days of the package: first index, end index, share.
    pub(super) applied: Vec<(usize, usize, f64)>,
    /// Messages told so far: 1 the decline has begun, 2 half of it has passed, 3 it is over.
    told: u8,
}

/// The circulation in a game year, for the windows and the debrief.
#[derive(Clone, Debug, PartialEq)]
pub struct AmocStatus {
    pub collapse: Collapse,
    pub end_year: i32,
    /// Share of the circulation lost in the year and what is left, Sv.
    pub lost: f64,
    pub left_sv: f64,
    pub present_sv: f64,
    /// Share of the loss that the warming patterns contain already.
    pub contained: f64,
    /// Change by the collapse beyond the warming patterns: season, K, share of the precipitation.
    pub seasons: Vec<(&'static str, f64, f64)>,
}

impl ClimateGame {
    /// Gives the game the tables of the collapse (none: the lever does nothing).
    pub fn set_amoc_model(&mut self, model: Option<AmocModel>) {
        self.amoc_model = model;
    }

    pub fn amoc_model(&self) -> Option<&AmocModel> {
        self.amoc_model.as_ref()
    }

    /// Sandbox lever: the collapse from the season of `coming_year` on, or none. Once the decline has
    /// begun it goes on: a change is then ignored. An onset in the past is moved to
    /// `coming_year`, so the circulation never jumps. Returns the collapse in force.
    pub fn set_collapse(&mut self, wanted: Option<Collapse>, coming_year: i32) -> Option<Collapse> {
        let model = self.amoc_model.as_ref()?;
        let begun = self
            .amoc
            .collapse
            .is_some_and(|c| self.amoc.told > 0 || c.onset_year < coming_year);
        let next = wanted.map(|c| {
            let c = model.rules.clamp(c);
            Collapse {
                onset_year: c.onset_year.max(coming_year),
                ..c
            }
        });
        if !begun && next != self.amoc.collapse {
            self.amoc.collapse = next;
            self.history_cache.borrow_mut().take();
        }
        self.amoc.collapse
    }

    /// Whether the decline has begun, so that the lever is fixed.
    pub fn collapse_begun(&self) -> bool {
        self.amoc.told > 0
    }

    /// Share of the circulation lost in game year `year`.
    fn amoc_lost(&self, year: i32) -> f64 {
        match (&self.amoc_model, self.amoc.collapse) {
            (Some(m), Some(c)) => m.rules.lost(c, year),
            _ => 0.0,
        }
    }

    /// Loss that a day of game year `year` with the warming `dt_k` gets beside its warming.
    pub(super) fn amoc_extra(&self, year: i32, dt_k: f64) -> f64 {
        self.amoc_model
            .as_ref()
            .map_or(0.0, |m| m.rules.extra(self.amoc_lost(year), dt_k))
    }

    /// Loss already in the stored weather of day `index`.
    pub(super) fn amoc_in(&self, index: usize) -> f64 {
        self.amoc
            .applied
            .iter()
            .find(|(a, b, _)| (*a..*b).contains(&index))
            .map_or(0.0, |(_, _, x)| *x)
    }

    /// Changes the record days of the coming season (package days `from` to the day before
    /// `end_exclusive`) by the collapse, after their extra warming
    /// ([`ClimateGame::warm_record_days`]); generated days get it in [`ClimateGame::extend`].
    pub fn weaken_record_days(&mut self, package: &mut Package, from: usize, end_exclusive: Date) {
        let Some(first) = package.dates.get(from).copied() else {
            return;
        };
        let extra = self.amoc_extra(first.season_year(), self.warming_offset_k);
        if extra == 0.0 || self.lent_years.is_some() {
            return;
        }
        let end = end_exclusive.min(self.record_end.next_day());
        let days = package.dates[from..].iter().take_while(|d| **d < end);
        let to = from + days.count();
        if to > from {
            self.weaken(package, from, to, extra);
            self.amoc.applied.push((from, to, extra));
            self.history_cache.borrow_mut().take();
        }
    }

    /// Puts the collapse back into the record days of a package read from its files.
    pub(super) fn restore_amoc(&self, package: &mut Package) {
        for &(from, to, extra) in &self.amoc.applied {
            self.weaken(package, from, to, extra);
        }
    }

    /// Changes the stored weather of the days `from..to` by the loss `extra`.
    pub(super) fn weaken(&self, package: &mut Package, from: usize, to: usize, extra: f64) {
        let Some(model) = self.amoc_model.as_ref().filter(|_| extra != 0.0) else {
            return;
        };
        let per_day = package.units() * VARIABLES;
        for d in from..to {
            let month = package.dates[d].month as u8;
            let day = &mut package.forcing[d * per_day..(d + 1) * per_day];
            model.perturb_day(day, month, extra, &self.perturbation);
        }
    }

    /// The circulation in `year` with the warming of its weather; `None` without a collapse.
    pub fn amoc_status(&self, year: i32) -> Option<AmocStatus> {
        let (model, collapse) = (self.amoc_model.as_ref()?, self.amoc.collapse?);
        let lost = self.amoc_lost(year);
        let reference = year <= self.record_end.year;
        let dt = self.warming_offset_k
            + if reference {
                0.0
            } else {
                let known = year.min(self.last_year().unwrap_or(year));
                self.warming_of_generated(known).unwrap_or(0.0)
            };
        let extra = self.amoc_extra(year, dt);
        let present = model.rules.present_sv.value;
        Some(AmocStatus {
            collapse,
            end_year: model.rules.end_year(collapse),
            lost,
            left_sv: present * (1.0 - lost),
            present_sv: present,
            contained: lost - extra,
            seasons: SEASONS
                .iter()
                .map(|(name, months)| {
                    let (t, p) = model.pattern.season(months, extra);
                    (*name, t, p)
                })
                .collect(),
        })
    }

    /// What the player hears after a season of `year`: once when the decline begins, once when half of
    /// it has passed, once when it is over.
    pub fn amoc_message(&mut self, year: i32) -> Option<String> {
        let s = self.amoc_status(year)?;
        let half = s.collapse.onset_year + (s.end_year - s.collapse.onset_year) / 2;
        let stage = if year >= s.end_year {
            3
        } else if year >= half {
            2
        } else {
            u8::from(year >= s.collapse.onset_year)
        };
        if stage <= self.amoc.told {
            return None;
        }
        self.amoc.told = stage;
        let season = |k: usize| s.seasons[k];
        let effect = format!(
            "At home winters are {:.1} °C and summers {:.1} °C colder than without it, and summer rain is {} by {:.0} %",
            -season(0).1,
            -season(2).1,
            if season(2).2 < 0.0 { "lower" } else { "higher" },
            100.0 * season(2).2.abs()
        );
        Some(match stage {
            1 => format!(
                "The Atlantic overturning circulation, which carries heat to Europe, has begun to collapse. Over the next {} years it loses {:.0} % of its strength. Europe will get colder and drier than the warming alone would make it.",
                s.end_year - s.collapse.onset_year,
                100.0 * s.collapse.strength
            ),
            2 => format!(
                "The Atlantic circulation has lost {:.0} % of its strength. {effect}.",
                100.0 * s.lost
            ),
            _ => format!(
                "The Atlantic circulation has settled in its weak state, {:.0} % below its former strength. {effect}.",
                100.0 * s.lost
            ),
        })
    }
}
