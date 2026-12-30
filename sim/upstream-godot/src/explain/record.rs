//! What a season leaves behind for the explanations: the water ledger of every unit
//! ([`upstream_sim::water_balance`]), the highest flow of every reach with the rain and the melt
//! that fed it, and who took how much water from where (from the daily allocations, which are not
//! kept).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use upstream_sim::{
    basin::{Basin, BasinDay},
    water_balance::{UnitLedger, UnitStores, UnitWater},
    water_use::{
        Sector,
        allocate::{Allocation, ReturnKind, ShortageReason, SourceKind},
    },
};

use crate::{calendar::Season, water::sector_name};

/// Days up to and including the peak whose rain and melt count as its cause: the time the water of
/// a catchment of the game's size needs to reach its outlet, with a day to spare.
pub const PEAK_DAYS: usize = 3;

/// The highest daily outflow of a reach in the season.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Peak {
    /// Day of the season, from 0.
    pub day: usize,
    pub m3s: f64,
    /// Rain and melt (snow and ice) in the catchment above over [`PEAK_DAYS`] days, m3.
    pub rain_m3: f64,
    pub melt_m3: f64,
}

/// Ledger and peaks of a season while the game plays it.
#[derive(Clone, Debug, Default)]
pub struct SeasonRecord {
    pub ledger: UnitLedger,
    pub peaks: Vec<Peak>,
    /// Rain and melt above every reach, m3, one entry per day.
    daily: Vec<Vec<[f32; 2]>>,
}

impl SeasonRecord {
    pub fn open(basin: &Basin) -> Self {
        Self {
            ledger: UnitLedger::open(basin),
            peaks: vec![Peak::default(); basin.columns.len()],
            daily: Vec::new(),
        }
    }

    pub fn add_day(&mut self, basin: &Basin, day: &BasinDay) {
        let index = self.daily.len();
        self.ledger.add_day(&day.units);
        for (p, q) in self.peaks.iter_mut().zip(&day.outflow) {
            if *q > p.m3s {
                (p.day, p.m3s) = (index, *q);
            }
        }
        let mut above: Vec<[f64; 2]> = day
            .units
            .iter()
            .map(|u: &UnitWater| [u.rain, u.snow_melt + u.ice_melt])
            .collect();
        for &u in basin.river.order() {
            if let Some(d) = basin.river.reaches[u].downstream {
                let [rain, melt] = above[u];
                above[d][0] += rain;
                above[d][1] += melt;
            }
        }
        self.daily
            .push(above.iter().map(|a| a.map(|x| x as f32)).collect());
    }

    /// Books what the record added between the two states of the stores.
    pub fn book_added(&mut self, before: &[UnitStores], after: &[UnitStores]) {
        for (u, (a, b)) in before.iter().zip(after).enumerate() {
            self.ledger.add_water(u, b.total() - a.total());
        }
    }

    /// Books water that was not used after all (`crate::game::UnusedWater`): `river_m3` is what the
    /// outflow of every unit gains.
    pub fn book_unused(&mut self, w: &crate::game::UnusedWater, river_m3: &[f64]) {
        for (u, f) in self.ledger.flows.iter_mut().enumerate() {
            f.from_river -= w.from_river[u];
            f.from_springs -= w.from_springs[u];
            f.from_wells -= w.from_wells[u];
            f.returned -= w.returned_river[u] + w.returned_ground[u];
            f.returned_ground -= w.returned_ground[u];
            f.outflow += river_m3[u];
            self.ledger.change[u].groundwater += w.from_wells[u] - w.returned_ground[u];
        }
    }

    pub fn finish(&mut self, basin: &Basin) {
        self.ledger.finish(basin);
        for (u, p) in self.peaks.iter_mut().enumerate() {
            let first = (p.day + 1).saturating_sub(PEAK_DAYS);
            for day in self.daily.iter().take(p.day + 1).skip(first) {
                p.rain_m3 += f64::from(day[u][0]);
                p.melt_m3 += f64::from(day[u][1]);
            }
        }
        self.daily = Vec::new();
    }
}

/// Kind of a place water is taken from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum PlaceKind {
    River,
    Wells,
    Spring,
    Reservoir,
    /// Water from outside the simulated rivers (desalination, reuse, supply from abroad).
    Outside,
}

/// A source: its kind and its unit.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Place {
    pub kind: PlaceKind,
    pub unit: usize,
}

impl Place {
    fn of(kind: SourceKind) -> Self {
        let (kind, unit) = match kind {
            SourceKind::River { reach } => (PlaceKind::River, reach),
            SourceKind::Aquifer { cell } => (PlaceKind::Wells, cell),
            SourceKind::Spring(u) => (PlaceKind::Spring, u),
            SourceKind::Reservoir(u) => (PlaceKind::Reservoir, u),
            SourceKind::Transfer(u) | SourceKind::Desalination(u) | SourceKind::Reuse(u) => {
                (PlaceKind::Outside, u)
            }
        };
        Self { kind, unit }
    }

    /// Whether the water comes out of a store or river of the modelled units.
    pub fn inside(&self) -> bool {
        self.kind != PlaceKind::Outside
    }
}

/// Why a claim went short, without the numbers of a day.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Why {
    /// The law caps the claim at its permit.
    Permit,
    NoSupply,
    /// The source has no water above its reserve.
    Dry,
    /// The law keeps the rest of the water in the river.
    MinimumFlow,
    /// The intake or the wells cannot lift more.
    Intake,
    /// Other claims of the same rank, or of a higher rank, took the water.
    Shared,
    Outranked,
    Pipe,
    Treatment,
    /// No electricity in the state.
    Power,
    /// House wells and springs of hamlets give too little; the works of the town do not serve them.
    OwnSupply,
}

/// `own`: the sources of the small supplies.
fn cause_of(r: &ShortageReason, kinds: &[SourceKind], own: &[usize]) -> (Why, Option<Place>) {
    if let ShortageReason::SourceDry { source } | ShortageReason::SourceShared { source } = r
        && own.contains(source)
    {
        return (Why::OwnSupply, None);
    }
    let at = |s: &usize| kinds.get(*s).map(|k| Place::of(*k));
    match r {
        ShortageReason::PermitCap { .. } => (Why::Permit, None),
        ShortageReason::NoSupply => (Why::NoSupply, None),
        ShortageReason::SourceDry { source } => (Why::Dry, at(source)),
        ShortageReason::EnvironmentalFlow { source } => (Why::MinimumFlow, at(source)),
        ShortageReason::SourceCapacity { source } => (Why::Intake, at(source)),
        ShortageReason::SourceShared { source } => (Why::Shared, at(source)),
        ShortageReason::OutrankedAtSource { source } => (Why::Outranked, at(source)),
        ShortageReason::LinkCapacity { source } => (Why::Pipe, at(source)),
        ShortageReason::TreatmentCapacity => (Why::Treatment, None),
        ShortageReason::PowerOutage => (Why::Power, None),
    }
}

/// Supply of one sector of one unit over the season.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Claim {
    /// Unit of the users.
    pub unit: usize,
    pub sector: Sector,
    pub requested_m3: f64,
    pub delivered_m3: f64,
    /// The missing water by cause, largest first, m3. A day's shortage is shared evenly among the
    /// causes the allocation names for it (as in [`crate::water::SupplyReport`]).
    pub reasons: Vec<(Why, Option<Place>, f64)>,
}

impl Claim {
    pub fn short_m3(&self) -> f64 {
        (self.requested_m3 - self.delivered_m3).max(0.0)
    }
}

/// Water taken at `from` for the users of `unit`, m3 (as allocated).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Draw {
    pub from: Place,
    pub unit: usize,
    pub sector: Sector,
    pub m3: f64,
}

/// Water use of a season: claims with their shortages (the last season only) and draws.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct UseRecord {
    pub claims: Vec<Claim>,
    pub draws: Vec<Draw>,
    /// Water the users of every unit used up (evaporated, in products) and water lost on the way to
    /// them that reached no river and no groundwater, m3.
    pub used_up_m3: Vec<f64>,
    pub lost_m3: Vec<f64>,
}

/// Place, unit and sector of a draw.
type DrawKey = (Place, usize, usize);

/// Sums of the draws of a season. A claim mostly draws on the same sources in the same order as the day
/// before, so the place of the sum is remembered by the position of the draw in the allocation.
#[derive(Default)]
struct DrawSums {
    place: BTreeMap<DrawKey, usize>,
    sums: Vec<(DrawKey, f64)>,
    /// Place of the last sum by claim and number of the draw within it (the first [`Self::KEPT`]).
    last: Vec<[usize; Self::KEPT]>,
}

impl DrawSums {
    const KEPT: usize = 4;

    fn add(&mut self, (claim, draw): (usize, usize), key: DrawKey, m3: f64) {
        if self.last.len() <= claim {
            self.last.resize(claim + 1, [usize::MAX; Self::KEPT]);
        }
        let last = self.last[claim].get_mut(draw);
        if let Some(at) = last.as_deref()
            && let Some((k, sum)) = self.sums.get_mut(*at)
            && *k == key
        {
            *sum += m3;
            return;
        }
        let at = *self.place.entry(key).or_insert_with(|| {
            self.sums.push((key, 0.0));
            self.sums.len() - 1
        });
        self.sums[at].1 += m3;
        if let Some(l) = last {
            *l = at;
        }
    }

    /// The sums in the order of their keys.
    fn sorted(self) -> impl Iterator<Item = (DrawKey, f64)> {
        let sums = self.sums;
        (self.place.into_values()).map(move |at| sums[at])
    }
}

impl UseRecord {
    /// `own`: the sources of the small supplies ([`crate::water::WaterModel::own_sources`]).
    pub fn from_allocations(allocations: &[Allocation], units: usize, own: &[usize]) -> Self {
        /// Asked for and delivered, m3, and the missing water by reason and place.
        type Sums = (f64, f64, BTreeMap<(Why, Option<Place>), f64>);
        // By unit and sector.
        let sectors = Sector::ALL.len();
        let mut claims: Vec<Option<Sums>> = Vec::new();
        let mut draws = DrawSums::default();
        let mut used_up = vec![0.0; units];
        let mut lost = vec![0.0; units];
        for a in allocations {
            for (at, c) in a.claims.iter().enumerate() {
                let s = c.sector as usize;
                let key = c.node * sectors + s;
                if claims.len() <= key {
                    claims.resize_with(key + 1, || None);
                }
                let e = claims[key].get_or_insert_default();
                e.0 += c.requested_m3d;
                e.1 += c.delivered_m3d;
                let part = c.shortage_m3d / c.reasons.len().max(1) as f64;
                for r in c.reasons.iter().filter(|_| c.shortage_m3d > 0.0) {
                    *e.2.entry(cause_of(r, &a.source_kind, own)).or_default() += part;
                }
                let mut withdrawn = 0.0;
                for (n, (source, m3)) in c.withdrawals.iter().enumerate() {
                    withdrawn += m3;
                    if let Some(k) = a.source_kind.get(*source) {
                        draws.add((at, n), (Place::of(*k), c.node, s), *m3);
                    }
                }
                if let (Some(u), Some(l)) = (used_up.get_mut(c.node), lost.get_mut(c.node)) {
                    *u += c.delivered_m3d;
                    *l += withdrawn - c.delivered_m3d;
                }
            }
            for r in &a.return_flows {
                let of = match r.kind {
                    ReturnKind::Leakage | ReturnKind::TreatmentResidual => &mut lost,
                    _ => &mut used_up,
                };
                if let Some(x) = of.get_mut(r.node) {
                    *x -= r.m3d;
                }
            }
        }
        Self {
            claims: claims
                .into_iter()
                .enumerate()
                .filter_map(|(key, sums)| Some((key / sectors, key % sectors, sums?)))
                .map(|(unit, s, (requested_m3, delivered_m3, why))| {
                    let mut reasons: Vec<_> =
                        why.into_iter().map(|((w, p), m3)| (w, p, m3)).collect();
                    reasons.sort_by(|a, b| b.2.total_cmp(&a.2));
                    Claim {
                        unit,
                        sector: Sector::ALL[s],
                        requested_m3,
                        delivered_m3,
                        reasons,
                    }
                })
                .collect(),
            draws: draws
                .sorted()
                .filter(|(_, m3)| *m3 > 0.0)
                .map(|((from, unit, s), m3)| Draw {
                    from,
                    unit,
                    sector: Sector::ALL[s],
                    m3,
                })
                .collect(),
            used_up_m3: used_up.iter().map(|x| x.max(0.0)).collect(),
            lost_m3: lost.iter().map(|x| x.max(0.0)).collect(),
        }
    }

    /// Adds the draws of another season (the claims of a year are not kept).
    pub fn then(&mut self, next: &Self) {
        self.claims.clear();
        let mut sum: BTreeMap<(Place, usize, usize), f64> = BTreeMap::new();
        for d in self.draws.iter().chain(&next.draws) {
            *sum.entry((d.from, d.unit, d.sector as usize)).or_default() += d.m3;
        }
        self.draws = sum
            .into_iter()
            .map(|((from, unit, s), m3)| Draw {
                from,
                unit,
                sector: Sector::ALL[s],
                m3,
            })
            .collect();
        for (a, b) in [
            (&mut self.used_up_m3, &next.used_up_m3),
            (&mut self.lost_m3, &next.lost_m3),
        ] {
            a.resize(b.len().max(a.len()), 0.0);
            for (x, y) in a.iter_mut().zip(b) {
                *x += y;
            }
        }
    }
}

/// Short name of a sector in running text ("households").
pub fn sector_word(sector: Sector) -> String {
    sector_name(sector).to_lowercase()
}

/// Everything the explanations keep of one season.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SeasonWater {
    pub year: i32,
    pub season: Season,
    pub ledger: UnitLedger,
    #[serde(default)]
    pub peaks: Vec<Peak>,
    #[serde(default)]
    pub uses: UseRecord,
}

impl SeasonWater {
    pub fn new(
        (year, season): (i32, Season),
        record: SeasonRecord,
        allocations: &[Allocation],
        own: &[usize],
    ) -> Self {
        let units = record.ledger.units();
        let mut uses = UseRecord::from_allocations(allocations, units, own);
        uses.claims.retain(|c| c.requested_m3 > 0.0);
        Self {
            year,
            season,
            ledger: record.ledger,
            peaks: record.peaks,
            uses,
        }
    }
}
