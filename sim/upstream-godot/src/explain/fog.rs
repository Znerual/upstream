//! What the player may know of a number, and from where.
//!
//! The rules are those of the map views (`views.toml`) and of the season report: a station of the
//! quantity in the area measures it, one elsewhere gives an estimate, the operational hydrological
//! model (research) gives an estimate of every term of the water balance, the books of the water
//! administration hold what was asked for, delivered and taken, and everything else is not known.
//! Flows, groundwater levels and snow are the very values of the map views, noise included.

use std::{cell::OnceCell, sync::OnceLock};

use upstream_sim::observe::stations::{Location, Measurand};

use crate::{
    game::Game,
    package::NO_UNIT,
    views::{DisplayGrid, Frame, FrameInput, ViewTable, appearance::Kind, build_frame},
};

/// Research that estimates every term of the water balance.
pub const MODEL_NODE: &str = "hydrological_model";

/// Where a number comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Measured,
    Estimated,
    Model,
    /// Books of the water administration, the treasury or the hospitals.
    Books,
    /// Seen from the ground.
    Seen,
    Unknown,
}

impl Source {
    pub fn known(self) -> bool {
        self != Self::Unknown
    }

    /// Key of its word in the text table.
    pub fn key(self) -> &'static str {
        match self {
            Self::Measured => "source.measured",
            Self::Estimated => "source.estimated",
            Self::Model => "source.model",
            Self::Books => "source.books",
            Self::Seen => "source.seen",
            Self::Unknown => "source.unknown",
        }
    }

    fn of(kind: Kind) -> Self {
        match kind {
            Kind::Measured => Self::Measured,
            Kind::Estimated => Self::Estimated,
            Kind::Model => Self::Model,
            Kind::Visible => Self::Seen,
            _ => Self::Unknown,
        }
    }
}

/// The player's knowledge after the last season.
pub struct Fog<'a> {
    game: &'a Game,
    model: bool,
    rivers: OnceCell<Frame>,
}

impl<'a> Fog<'a> {
    pub fn new(game: &'a Game) -> Self {
        Self {
            game,
            model: game.knowledge.owns(MODEL_NODE),
            rivers: OnceCell::new(),
        }
    }

    /// Whether the player owns the hydrological model.
    pub fn model(&self) -> bool {
        self.model
    }

    /// How the player knows `m` in the units with `inside[unit]`.
    pub fn area(&self, m: Measurand, inside: &[bool]) -> Source {
        let k = &self.game.knowledge;
        let mut elsewhere = false;
        for s in k.network.stations.iter().filter(|s| !s.failed) {
            let Some(t) = k.network.types.types.get(&s.type_id) else {
                continue;
            };
            if !t.channels.iter().any(|c| c.measurand == m) {
                continue;
            }
            match s.location {
                Location::Unit(u) if inside.get(u) == Some(&true) => return Source::Measured,
                Location::Unit(_) => elsewhere = true,
                Location::Basin => return Source::Measured,
            }
        }
        if self.model {
            Source::Model
        } else if elsewhere {
            Source::Estimated
        } else {
            Source::Unknown
        }
    }

    /// How the player knows the parts of the balance that only a model gives (evaporation, soil,
    /// recharge).
    pub fn modelled(&self) -> Source {
        if self.model {
            Source::Model
        } else {
            Source::Unknown
        }
    }

    /// Mean flow of a unit's river in the season as the view "Rivers and flow" shows it, m3/s.
    pub fn flow(&self, unit: usize) -> (Option<f64>, Source) {
        let f = self.rivers.get_or_init(|| self.frame("rivers"));
        let source = Source::of(f.unit_kind[unit]);
        let v = f.unit_value[unit];
        match source {
            Source::Measured | Source::Estimated | Source::Model if v.is_finite() => {
                (Some(v), source)
            }
            _ => (None, Source::Unknown),
        }
    }

    /// The frame of a map view (without its cells).
    fn frame(&self, view: &str) -> Frame {
        static TABLE: OnceLock<ViewTable> = OnceLock::new();
        let table = TABLE.get_or_init(ViewTable::default_table);
        let view = table.view(view).expect("a view of the table");
        let (k, p) = (&self.game.knowledge, self.game.package());
        let units = p.units();
        let area: Vec<f64> = p.reaches.iter().map(|r| r.area_km2).collect();
        let grid = DisplayGrid::new(1, 1, vec![NO_UNIT], vec![0.0], units);
        let status = view.resolve(
            k.owned(),
            &k.station_types_present(),
            &k.tree,
            &k.network.types,
        );
        build_frame(&FrameInput {
            view,
            level: status.level,
            tree: &k.tree,
            owned: k.owned(),
            network: &k.network,
            observation: k.observation.as_ref(),
            truth: self.game.last_truth(),
            geology: None,
            grid: &grid,
            unit_elevation_m: &p.elevation_m,
            unit_area_km2: &area,
            karst_share: &p.karst_share,
            lake_units: &[],
            seed: k.seed,
            season: k.season.saturating_sub(1),
            basin_area_km2: p.area_km2(),
        })
    }
}
