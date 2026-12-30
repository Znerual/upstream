//! Allocation of water to demand nodes under a configurable water law.
//!
//! [`allocate`] is a pure, deterministic function of its arguments: no state, no randomness,
//! all iteration in index order. Per day it takes
//! - the supply [`Source`]s with what each can give today (river reach, aquifer cell, spring,
//!   reservoir, transfer pipeline, desalination, reuse),
//! - the demand [`Node`]s, each with its demands by [`Sector`], its supply links in order of
//!   preference, distribution losses and treatment capacity, and
//! - the player's [`Law`]: how claims rank, whether permit quotas bind, and the minimum
//!   environmental flow that must stay in rivers,
//!
//! and returns an [`Allocation`]: withdrawals per source, delivery and shortage per claim with
//! the reasons, and return flows. Water is conserved: the withdrawal of every claim equals
//! consumption plus return flows plus losses, and a source never gives more than its
//! availability minus reserve, nor more than its capacity.
//!
//! Allocation models (the law's `model`):
//! - [`Model::Proportional`]: all claims sharing a scarce source are cut by the same factor
//!   (riparian or administrative sharing).
//! - [`Model::SectorPriority`]: sectors are served in the law's order; a lower sector gets
//!   what the higher ones leave; claims of one sector share pro rata (a drinking-water-first
//!   statute).
//! - [`Model::Seniority`]: claims are served in order of `seniority` (smaller first), claims of
//!   equal seniority pro rata: first in time, first in right of prior appropriation law.
//!
//! Permit quotas (`Law::enforce_permits`) cap every claim at its `permit_m3d` before ranking.
//!
//! Nodes outside the law ([`Node::governed`] false: units abroad in a country model, simulated
//! but not governed by the player) are allocated as with no law in force: their claims are not
//! capped by permits, the environmental flow is not reserved at sources only they draw on, and
//! they share their water pro rata in one group of their own that is filled before the ranked
//! groups of the governed nodes (it shares no source with them; under [`Model::Proportional`]
//! all claims stay one group). Along a river ([`super::river_call`]) the call of the law acts
//! only between governed reaches: a governed senior right downstream does not curtail an
//! ungoverned user upstream, an ungoverned user downstream does not curtail a governed one, and
//! an ungoverned user is limited only by the water at its own reach. Water itself crosses the
//! border: what an upstream user takes is missing downstream.
//! The minimum environmental flow reserves part of river sources; the rule of thumb of
//! Tennant (1976, Fisheries 1(4), 6-10; text of the 1975 Montana report, figs. 4 and 5) is
//! 10 % of the average flow as the minimum instantaneous flow that sustains short-term
//! survival habitat for most aquatic life and 30 % as a base flow that sustains good
//! survival habitat. His table 3 grades the base flow regimens (October-March / April-
//! September): poor or minimum 10 / 10 %, fair 10 / 30 %, good 20 / 40 %, excellent 30 / 50 %,
//! outstanding 40 / 60 %, optimum range 60 to 100 %, so 30 % is "excellent" in the winter
//! half-year and "fair" in the summer half-year; the text calls it good survival habitat.
//!
//! Within a ranking group the water is shared by progressive filling: every unsatisfied claim
//! asks its first source with spare water and capacity; where a constraint (source, pipe,
//! treatment plant) is oversubscribed all claims on it are scaled by the same factor; the
//! rounds repeat on the next source until the claims are satisfied or out of options. Each
//! round exhausts at least one constraint, so the loop ends.
//!
//! Distribution losses (non-revenue water) apply to publicly supplied claims: to deliver a
//! volume at the tap the system must withdraw volume / ((1 - treatment loss) * (1 - network
//! loss)); the network loss is leakage (physical losses; apparent losses such as metering
//! errors do not remove water). Treatment capacity limits the water entering the plant.
//! Typical values of non-revenue water are in docs/research/quality.md (not yet checked against
//! a primary source); the loss fraction is an input.

use super::river_call::{CallState, RiverGraph};

/// Water use sector. The order of the variants is the default priority order.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize,
)]
pub enum Sector {
    Household,
    Livestock,
    Industry,
    Energy,
    Agriculture,
}

impl Sector {
    /// All sectors in default priority order.
    pub const ALL: [Sector; 5] = [
        Sector::Household,
        Sector::Livestock,
        Sector::Industry,
        Sector::Energy,
        Sector::Agriculture,
    ];
}

/// Where a source takes its water from. The index identifies the object in the module that
/// owns it (river reach, aquifer cell) or an object of the game (the other kinds).
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum SourceKind {
    /// Abstraction from river reach `reach` (index into `river::RiverNetwork`).
    River {
        reach: usize,
    },
    /// Well field in aquifer cell `cell` (index into `groundwater::Aquifer`).
    Aquifer {
        cell: usize,
    },
    Spring(usize),
    Reservoir(usize),
    /// Pipeline carrying water from another unit; its availability is what the exporting side
    /// can spare (set by the caller, for example from a first allocation pass).
    Transfer(usize),
    Desalination(usize),
    Reuse(usize),
}

/// A supply source and what it can give today.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Source {
    pub kind: SourceKind,
    /// Water physically present for withdrawal today, m3/day (river: flow arriving plus
    /// storage that may be drawn; aquifer: what the wells can lift; reservoir: releasable
    /// storage per day).
    pub available_m3d: f64,
    /// Infrastructure limit (intake, pumps, pipe, plant), m3/day.
    pub capacity_m3d: f64,
    /// Water that must stay in place for other reasons (dead storage, downstream users),
    /// m3/day. The environmental flow of the law is added for river sources.
    pub reserved_m3d: f64,
    /// Mean annual flow, m3/day; used by [`EnvFlow::FractionOfMean`] for river sources.
    pub mean_flow_m3d: f64,
}

/// Minimum environmental flow rule of the law, applied to river sources.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum EnvFlow {
    /// No protection.
    Off,
    /// A fixed flow that must stay in every river, m3/day.
    Fixed(f64),
    /// A fraction (0 to 1) of the mean annual flow of each river source (Tennant 1976).
    FractionOfMean(f64),
}

/// Allocation model, see the module documentation.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Model {
    Proportional,
    /// Sectors in decreasing priority; sectors not listed come last in default order.
    SectorPriority(Vec<Sector>),
    Seniority,
}

/// Water law configured by the player.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Law {
    pub model: Model,
    /// Cap each claim at its permit (a claim without permit is uncapped).
    pub enforce_permits: bool,
    pub env_flow: EnvFlow,
}

/// A demand of one sector at a node.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct NodeDemand {
    pub sector: Sector,
    /// Water to deliver at the point of use, m3/day (output of [`super::demand`]).
    pub demand_m3d: f64,
    /// Consumed share of the delivery, dimensionless in [0, 1].
    pub consumptive_fraction: f64,
    /// Supplied through the public network (treatment and distribution losses apply).
    pub public: bool,
    /// Permit volume, m3/day, binding when `Law::enforce_permits`.
    pub permit_m3d: Option<f64>,
    /// Seniority rank of the water right; smaller is older and served first.
    pub seniority: u32,
}

/// A supply connection from a node to a source.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Link {
    /// Index into the `sources` slice.
    pub source: usize,
    /// Capacity of the connection (pump, pipe), m3/day, shared by the node's claims.
    pub max_m3d: f64,
}

/// Bit of the households that are not on the public supply in [`Node::link_sectors`].
pub const OWN_SUPPLY: u8 = 1 << 5;

/// A demand node (a unit catchment, a city, an irrigation district).
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Node {
    pub demands: Vec<NodeDemand>,
    /// Supply links in order of preference (cheapest first).
    pub links: Vec<Link>,
    /// Sectors that may use each link, as bits `1 << Sector as u8`; a link without an entry is open to
    /// every sector (the wells of the farms serve the fields only, the town's wells never do). Households with
    /// a supply of their own have the bit [`OWN_SUPPLY`] instead of that of their sector.
    #[serde(default)]
    pub link_sectors: Vec<u8>,
    /// Drinking-water treatment capacity (plant inflow), m3/day; applies to public claims.
    pub treatment_capacity_m3d: f64,
    /// Share of the plant inflow lost as residuals (backwash), dimensionless.
    pub treatment_loss_fraction: f64,
    /// Physical distribution loss as share of the water entering the network (the physical
    /// part of non-revenue water), dimensionless in [0, 1).
    pub network_loss_fraction: f64,
    /// River reach receiving wastewater, cooling discharge and drainage.
    pub return_reach: Option<usize>,
    /// Aquifer cell receiving percolation and network leakage.
    pub return_cell: Option<usize>,
    /// Share of agricultural and livestock return flow that percolates to the aquifer, the
    /// rest drains to the river; dimensionless.
    pub agri_aquifer_share: f64,
    /// Share of network leakage that reaches the aquifer (the rest evaporates or is lost
    /// otherwise), dimensionless.
    pub leak_aquifer_share: f64,
    /// Whether the law applies to the node (true by default). False for a node the player
    /// does not govern (a unit abroad): see the module documentation.
    pub governed: bool,
}

impl Node {
    /// A node without losses, limits or return targets; set the fields you need.
    pub fn new(demands: Vec<NodeDemand>, links: Vec<Link>) -> Self {
        Self {
            demands,
            links,
            link_sectors: Vec::new(),
            treatment_capacity_m3d: f64::INFINITY,
            treatment_loss_fraction: 0.0,
            network_loss_fraction: 0.0,
            return_reach: None,
            return_cell: None,
            agri_aquifer_share: 0.0,
            leak_aquifer_share: 0.0,
            governed: true,
        }
    }

    /// Whether the claims of `sector`, on the public supply or not, may draw through link `link`
    /// ([`Node::link_sectors`]).
    pub fn may_use(&self, link: usize, sector: Sector, public: bool) -> bool {
        let bit = if sector == Sector::Household && !public {
            OWN_SUPPLY
        } else {
            1 << sector as u8
        };
        self.link_sectors.get(link).is_none_or(|s| s & bit != 0)
    }
}

/// Per source: whether the law applies to it, that is whether a governed node draws on it (a
/// source without any link counts as governed).
pub(crate) fn governed_sources(n_sources: usize, nodes: &[Node]) -> Vec<bool> {
    let mut linked = vec![false; n_sources];
    let mut governed = vec![false; n_sources];
    for n in nodes {
        for l in &n.links {
            if l.source < n_sources {
                linked[l.source] = true;
                governed[l.source] |= n.governed;
            }
        }
    }
    linked
        .iter()
        .zip(&governed)
        .map(|(&l, &g)| !l || g)
        .collect()
}

/// Why a claim received less than it asked. The list in [`ClaimResult::reasons`] is in the
/// order the checks run; the first entry is the primary reason.
#[derive(Clone, Debug, PartialEq)]
pub enum ShortageReason {
    /// The law capped the claim at its permit.
    PermitCap { permit_m3d: f64 },
    /// The node has no supply link.
    NoSupply,
    /// The source has nothing to give above its reserve (dry or at its reserve).
    SourceDry { source: usize },
    /// The minimum environmental flow keeps the remaining water in the river.
    EnvironmentalFlow { source: usize },
    /// The source's intake or pipe capacity was used up.
    SourceCapacity { source: usize },
    /// The source's water was used up by claims sharing it in the same ranking group.
    SourceShared { source: usize },
    /// The source's water was used up by claims that rank higher under the law.
    OutrankedAtSource { source: usize },
    /// The node's connection to the source is at capacity.
    LinkCapacity { source: usize },
    /// The treatment plant is at capacity.
    TreatmentCapacity,
    /// Pumps and works stand still without electricity. Not set by the allocation: the game takes the loss
    /// of an outage off the delivered water ([`ClaimResult::cut`]).
    PowerOutage,
}

impl std::fmt::Display for ShortageReason {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::PermitCap { permit_m3d } => {
                write!(f, "capped at permit of {permit_m3d:.0} m3/day")
            }
            Self::NoSupply => write!(f, "no supply link"),
            Self::SourceDry { source } => {
                write!(f, "source {source} has no water above its reserve")
            }
            Self::EnvironmentalFlow { source } => {
                write!(
                    f,
                    "environmental flow keeps the water of source {source} in the river"
                )
            }
            Self::SourceCapacity { source } => {
                write!(f, "intake capacity of source {source} used up")
            }
            Self::SourceShared { source } => {
                write!(f, "water of source {source} shared among claims")
            }
            Self::OutrankedAtSource { source } => {
                write!(f, "water of source {source} taken by higher-ranking claims")
            }
            Self::LinkCapacity { source } => write!(f, "connection to source {source} at capacity"),
            Self::TreatmentCapacity => write!(f, "treatment plant at capacity"),
            Self::PowerOutage => write!(f, "no electricity"),
        }
    }
}

/// Destination of a return flow.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReturnTarget {
    River { reach: usize },
    Aquifer { cell: usize },
}

/// Origin of a return flow.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReturnKind {
    /// Household and industrial effluent (treatment of effluent belongs to the quality module).
    Wastewater,
    /// Cooling-water discharge.
    Cooling,
    /// Irrigation drainage and percolation, livestock return.
    Agricultural,
    /// Backwash from the drinking-water plant.
    TreatmentResidual,
    /// Leakage from the distribution network.
    Leakage,
}

/// Water returned to the environment, m3/day.
#[derive(Clone, Debug, PartialEq)]
pub struct ReturnFlow {
    pub node: usize,
    pub kind: ReturnKind,
    pub target: ReturnTarget,
    pub m3d: f64,
}

/// Withdrawals of a claim, (source index, m3/day) in the order they were made. Most claims draw on one
/// or two sources; these are held in place, since a season keeps some 500,000 of the lists.
#[derive(Clone)]
pub enum Draws {
    Few(usize, [(usize, f64); 2]),
    Many(Vec<(usize, f64)>),
}

impl Draws {
    pub fn push(&mut self, draw: (usize, f64)) {
        match self {
            Self::Few(n, held) if *n < held.len() => {
                held[*n] = draw;
                *n += 1;
            }
            Self::Few(_, held) => {
                let mut all = held.to_vec();
                all.push(draw);
                *self = Self::Many(all);
            }
            Self::Many(all) => all.push(draw),
        }
    }
}

impl Default for Draws {
    fn default() -> Self {
        Self::Few(0, [(0, 0.0); 2])
    }
}

impl std::ops::Deref for Draws {
    type Target = [(usize, f64)];

    fn deref(&self) -> &Self::Target {
        match self {
            Self::Few(n, held) => &held[..*n],
            Self::Many(all) => all,
        }
    }
}

impl std::ops::DerefMut for Draws {
    fn deref_mut(&mut self) -> &mut Self::Target {
        match self {
            Self::Few(n, held) => &mut held[..*n],
            Self::Many(all) => all,
        }
    }
}

impl From<Vec<(usize, f64)>> for Draws {
    fn from(all: Vec<(usize, f64)>) -> Self {
        let mut out = Self::default();
        all.into_iter().for_each(|d| out.push(d));
        out
    }
}

impl PartialEq for Draws {
    fn eq(&self, other: &Self) -> bool {
        **self == **other
    }
}

impl std::fmt::Debug for Draws {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_list().entries(self.iter()).finish()
    }
}

impl<'a> IntoIterator for &'a Draws {
    type Item = &'a (usize, f64);
    type IntoIter = std::slice::Iter<'a, (usize, f64)>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

impl<'a> IntoIterator for &'a mut Draws {
    type Item = &'a mut (usize, f64);
    type IntoIter = std::slice::IterMut<'a, (usize, f64)>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter_mut()
    }
}

/// Result for one claim (one demand of one node).
#[derive(Clone, Debug, PartialEq)]
pub struct ClaimResult {
    pub node: usize,
    pub sector: Sector,
    /// Demand, m3/day.
    pub requested_m3d: f64,
    /// Delivered at the point of use, m3/day. `delivered + shortage = requested`.
    pub delivered_m3d: f64,
    pub shortage_m3d: f64,
    /// Withdrawal per source (source index, m3/day), including treatment and network losses.
    pub withdrawals: Draws,
    /// Why the shortage occurred; empty when there is none.
    pub reasons: Vec<ShortageReason>,
}

impl ClaimResult {
    /// One-line explanation of the shortage for the game's "why" panel.
    pub fn explain(&self) -> String {
        if self.reasons.is_empty() {
            return format!("{:?} at node {}: demand met", self.sector, self.node);
        }
        let why: Vec<String> = self.reasons.iter().map(ToString::to_string).collect();
        format!(
            "{:?} at node {}: short by {:.0} of {:.0} m3/day: {}",
            self.sector,
            self.node,
            self.shortage_m3d,
            self.requested_m3d,
            why.join("; ")
        )
    }
}

/// Water that a claim did not take after all: what stays at its sources, and what does not come back.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Unused {
    pub withdrawals: Vec<(SourceKind, f64)>,
    pub returns: Vec<ReturnFlow>,
}

/// Why a claim takes less than it was given ([`Allocation::cut_use`]).
#[derive(Clone, Debug, PartialEq)]
pub enum Cut {
    /// The users go short, for this reason.
    Short(ShortageReason),
    /// The users ask for less.
    NoDemand,
}

/// Complete result of one allocation.
#[derive(Clone, Debug, PartialEq)]
pub struct Allocation {
    /// One entry per demand, in node order and demand order.
    pub claims: Vec<ClaimResult>,
    /// Total withdrawal per source, m3/day, indexed like the `sources` argument.
    pub source_withdrawal_m3d: Vec<f64>,
    /// Kind of each source (copied for the helper methods).
    pub source_kind: Vec<SourceKind>,
    pub return_flows: Vec<ReturnFlow>,
    /// Consumed water, m3/day (leaves the local cycle).
    pub consumed_m3d: f64,
    /// Water neither consumed nor returned (leakage not reaching an aquifer, return flow
    /// without a target), m3/day.
    pub lost_m3d: f64,
}

impl Allocation {
    /// Shortage of a sector, m3/day.
    pub fn shortage_by_sector(&self, sector: Sector) -> f64 {
        self.claims
            .iter()
            .filter(|c| c.sector == sector)
            .map(|c| c.shortage_m3d)
            .sum()
    }

    /// Takes only the share `factor` of what claim `claim` was given: withdrawals, losses, consumption
    /// and return flows shrink with it. `nodes` are those of the allocation. Returns the difference.
    pub fn cut_use(&mut self, nodes: &[Node], claim: usize, factor: f64, why: Cut) -> Unused {
        let mut out = Unused::default();
        let gone = 1.0 - factor.clamp(0.0, 1.0);
        if gone <= 0.0 || self.claims[claim].delivered_m3d <= 0.0 {
            return out;
        }
        let node = self.claims[claim].node;
        let first = self.claims.partition_point(|c| c.node < node);
        let c = &mut self.claims[claim];
        let demand = &nodes[node].demands[claim - first];
        let less = gone * c.delivered_m3d;
        c.delivered_m3d -= less;
        match why {
            Cut::Short(reason) => {
                c.shortage_m3d += less;
                c.reasons.push(reason);
            }
            Cut::NoDemand => c.requested_m3d -= less,
        }
        let mut withdrawn = 0.0;
        for (source, m3) in &mut c.withdrawals {
            let less = gone * *m3;
            *m3 -= less;
            withdrawn += less;
            self.source_withdrawal_m3d[*source] -= less;
            out.withdrawals.push((self.source_kind[*source], less));
        }
        let (used_up, lost) = split_use(
            node,
            &nodes[node],
            demand,
            withdrawn,
            less,
            &mut out.returns,
        );
        self.consumed_m3d -= used_up;
        self.lost_m3d -= lost;
        // The return flows stand in the order of the nodes, as `allocate` writes them.
        let from = self.return_flows.partition_point(|f| f.node < node);
        let of_node = self.return_flows[from..].partition_point(|f| f.node == node);
        let flows = &mut self.return_flows[from..from + of_node];
        for r in &out.returns {
            let mut rest = r.m3d;
            for f in flows
                .iter_mut()
                .filter(|f| (f.kind, f.target) == (r.kind, r.target))
            {
                let part = rest.min(f.m3d);
                f.m3d -= part;
                rest -= part;
            }
        }
        out
    }

    /// Withdrawal from each river reach, m3/day (to subtract before routing).
    pub fn river_withdrawal_m3d(&self, n_reaches: usize) -> Vec<f64> {
        let mut v = vec![0.0; n_reaches];
        for (k, kind) in self.source_kind.iter().enumerate() {
            if let SourceKind::River { reach } = kind {
                v[*reach] += self.source_withdrawal_m3d[k];
            }
        }
        v
    }

    /// Pumping of each aquifer cell in m3/s, the `pumping_m3s` argument of `Aquifer::step`.
    pub fn pumping_m3s(&self, n_cells: usize) -> Vec<f64> {
        let mut v = vec![0.0; n_cells];
        for (k, kind) in self.source_kind.iter().enumerate() {
            if let SourceKind::Aquifer { cell } = kind {
                v[*cell] += self.source_withdrawal_m3d[k] / 86_400.0;
            }
        }
        v
    }

    /// Return flow into each river reach, m3/day.
    pub fn return_to_reaches_m3d(&self, n_reaches: usize) -> Vec<f64> {
        let mut v = vec![0.0; n_reaches];
        for r in &self.return_flows {
            if let ReturnTarget::River { reach } = r.target {
                v[reach] += r.m3d;
            }
        }
        v
    }

    /// Return flow into each aquifer cell, m3/day (divide by cell area for mm of recharge).
    pub fn return_to_cells_m3d(&self, n_cells: usize) -> Vec<f64> {
        let mut v = vec![0.0; n_cells];
        for r in &self.return_flows {
            if let ReturnTarget::Aquifer { cell } = r.target {
                v[cell] += r.m3d;
            }
        }
        v
    }

    /// Water balance residual, m3/day: total withdrawal - consumed - returned - lost.
    /// Zero up to rounding.
    pub fn balance_residual_m3d(&self) -> f64 {
        let w: f64 = self.source_withdrawal_m3d.iter().sum();
        let r: f64 = self.return_flows.iter().map(|r| r.m3d).sum();
        w - self.consumed_m3d - r - self.lost_m3d
    }
}

/// Volumes below this, m3/day, count as zero.
pub(super) const EPS: f64 = 1e-9;

struct Claim {
    node: usize,
    demand: usize,
    sector: Sector,
    requested: f64,
    /// Demand still to deliver, m3/day.
    need: f64,
    delivered: f64,
    /// Withdrawal per delivered unit (1 for self-supplied).
    gross: f64,
    public: bool,
    permit_cut: Option<f64>,
    withdrawals: Draws,
    /// Index of the claim's first link in the flat per-claim link flags (`outranked`).
    link_at: usize,
}

/// Ranking groups of a law: lists of claim indices, from what ranks every claim (whether its node
/// is governed, its sector, its seniority). Claims of ungoverned nodes form one pro-rata group of
/// their own, filled first; the law ranks the claims of the governed nodes.
pub(super) fn groups_of(model: &Model, claims: &[(bool, Sector, u32)]) -> Vec<Vec<usize>> {
    let governed = |want: bool| (0..claims.len()).filter(move |&i| claims[i].0 == want);
    let mut groups: Vec<Vec<usize>> = match model {
        Model::Proportional => return vec![(0..claims.len()).collect()],
        Model::SectorPriority(order) => {
            let mut ranked: Vec<Sector> = order.clone();
            for s in Sector::ALL {
                if !ranked.contains(&s) {
                    ranked.push(s);
                }
            }
            ranked
                .iter()
                .map(|s| governed(true).filter(|&i| claims[i].1 == *s).collect())
                .collect()
        }
        Model::Seniority => {
            let mut ranks: Vec<u32> = governed(true).map(|i| claims[i].2).collect();
            ranks.sort_unstable();
            ranks.dedup();
            ranks
                .iter()
                .map(|r| governed(true).filter(|&i| claims[i].2 == *r).collect())
                .collect()
        }
    };
    let free: Vec<usize> = governed(false).collect();
    if !free.is_empty() {
        groups.insert(0, free);
    }
    groups
}

/// Allocates water under `law`.
///
/// `sources` and `nodes` are as described in the module documentation. Panics when a link
/// names a missing source.
pub fn allocate(sources: &[Source], nodes: &[Node], law: &Law) -> Allocation {
    allocate_inner(sources, nodes, law, None).0
}

/// [`allocate`] with an optional reach graph that links the river sources (see
/// [`super::river_call`]); returns the final state of the network sweep with it.
pub(super) fn allocate_inner(
    sources: &[Source],
    nodes: &[Node],
    law: &Law,
    graph: Option<&RiverGraph>,
) -> (Allocation, Option<CallState>) {
    // Usable water per source: available minus reserve (and environmental flow), capped by capacity.
    // The environmental flow of the law is kept only at sources of governed nodes.
    let governed_src = governed_sources(sources.len(), nodes);
    let env: Vec<f64> = sources
        .iter()
        .zip(&governed_src)
        .map(|(s, &governed)| match (s.kind, law.env_flow) {
            _ if !governed => 0.0,
            (SourceKind::River { .. }, EnvFlow::Fixed(q)) => q.max(0.0),
            (SourceKind::River { .. }, EnvFlow::FractionOfMean(f)) => {
                f.clamp(0.0, 1.0) * s.mean_flow_m3d.max(0.0)
            }
            _ => 0.0,
        })
        .collect();
    let mut src_left: Vec<f64> = sources
        .iter()
        .zip(&env)
        .map(|(s, e)| {
            (s.available_m3d - s.reserved_m3d.max(0.0) - e)
                .max(0.0)
                .min(s.capacity_m3d.max(0.0))
        })
        .collect();
    // River-aware sweep: river sources of one river limit each other (river_call.rs).
    let mut net = graph.map(|g| CallState::new(sources, &env, g, &governed_src));
    if let Some(n) = &net {
        n.refresh(&mut src_left);
    }
    let usable0 = src_left.clone();
    // Water left of every link, node by node, and the place of every node's first link.
    let mut link_left: Vec<f64> = Vec::new();
    let mut link_at = Vec::with_capacity(nodes.len());
    for n in nodes {
        link_at.push(link_left.len());
        link_left.extend(n.links.iter().map(|l| {
            assert!(
                l.source < sources.len(),
                "link to missing source {}",
                l.source
            );
            l.max_m3d.max(0.0)
        }));
    }
    let mut treat_left: Vec<f64> = nodes
        .iter()
        .map(|n| n.treatment_capacity_m3d.max(0.0))
        .collect();

    let mut claims: Vec<Claim> = Vec::new();
    // Per claim and link: higher-ranking groups had already drawn on the source when the claim's
    // group started.
    let mut outranked: Vec<bool> = Vec::new();
    for (ni, n) in nodes.iter().enumerate() {
        let t = n.treatment_loss_fraction.clamp(0.0, 0.99);
        let l = n.network_loss_fraction.clamp(0.0, 0.99);
        for (di, d) in n.demands.iter().enumerate() {
            let requested = d.demand_m3d.max(0.0);
            let mut need = requested;
            let mut permit_cut = None;
            if law.enforce_permits
                && n.governed
                && let Some(p) = d.permit_m3d
                && need > p.max(0.0) + EPS
            {
                permit_cut = Some(p.max(0.0));
                need = p.max(0.0);
            }
            claims.push(Claim {
                node: ni,
                demand: di,
                sector: d.sector,
                requested,
                need,
                delivered: 0.0,
                gross: if d.public {
                    1.0 / ((1.0 - t) * (1.0 - l))
                } else {
                    1.0
                },
                public: d.public,
                permit_cut,
                withdrawals: Draws::default(),
                link_at: outranked.len(),
            });
            outranked.resize(outranked.len() + n.links.len(), false);
        }
    }

    let ranks: Vec<(bool, Sector, u32)> = claims
        .iter()
        .map(|c| {
            let n = &nodes[c.node];
            (n.governed, c.sector, n.demands[c.demand].seniority)
        })
        .collect();
    let groups = groups_of(&law.model, &ranks);

    for group in &groups {
        for &ci in group {
            let c = &claims[ci];
            for (li, l) in nodes[c.node].links.iter().enumerate() {
                if let Some(n) = &net {
                    n.refresh_source(l.source, &mut src_left);
                }
                outranked[c.link_at + li] = src_left[l.source] < usable0[l.source] - EPS;
            }
        }
        fill_group(
            group,
            &mut claims,
            nodes,
            &mut src_left,
            &link_at,
            &mut link_left,
            &mut treat_left,
            &mut net,
        );
    }
    if let Some(n) = &net {
        n.refresh(&mut src_left);
    }

    // Results, return flows.
    let mut results = Vec::with_capacity(claims.len());
    let mut source_withdrawal = vec![0.0; sources.len()];
    let mut returns: Vec<ReturnFlow> = Vec::new();
    let (mut consumed, mut lost) = (0.0, 0.0);
    for c in claims {
        let node = &nodes[c.node];
        let d = &node.demands[c.demand];
        let shortage = (c.requested - c.delivered).max(0.0);
        let withdrawn: f64 = c.withdrawals.iter().map(|w| w.1).sum();
        for &(s, v) in &c.withdrawals {
            source_withdrawal[s] += v;
        }
        let (used_up, missing) = split_use(c.node, node, d, withdrawn, c.delivered, &mut returns);
        consumed += used_up;
        lost += missing;
        let reasons = if shortage > EPS {
            explain_claim(
                &c,
                &outranked,
                nodes,
                &src_left,
                &usable0,
                &env,
                sources,
                &link_left[link_at[c.node]..],
                &treat_left,
            )
        } else {
            Vec::new()
        };
        results.push(ClaimResult {
            node: c.node,
            sector: c.sector,
            requested_m3d: c.requested,
            delivered_m3d: c.delivered,
            shortage_m3d: shortage,
            withdrawals: c.withdrawals,
            reasons,
        });
    }
    let allocation = Allocation {
        claims: results,
        source_withdrawal_m3d: source_withdrawal,
        source_kind: sources.iter().map(|s| s.kind).collect(),
        return_flows: returns,
        consumed_m3d: consumed,
        lost_m3d: lost,
    };
    (allocation, net)
}

/// Splits a withdrawal into treatment residual, leakage and delivery and adds the return flows to `out`.
/// Returns the water consumed and the water lost without a target.
fn split_use(
    index: usize,
    node: &Node,
    d: &NodeDemand,
    withdrawn: f64,
    delivered: f64,
    out: &mut Vec<ReturnFlow>,
) -> (f64, f64) {
    let (residual, leakage) = if d.public {
        let t = node.treatment_loss_fraction.clamp(0.0, 0.99);
        let l = node.network_loss_fraction.clamp(0.0, 0.99);
        (withdrawn * t, withdrawn * (1.0 - t) * l)
    } else {
        (0.0, 0.0)
    };
    let consumed = delivered * d.consumptive_fraction.clamp(0.0, 1.0);
    let back = delivered - consumed;
    let ctx = Route {
        node: index,
        n: node,
    };
    let mut lost = 0.0;
    if residual > 0.0 {
        lost += ctx.emit(out, ReturnKind::TreatmentResidual, residual, 0.0);
    }
    if leakage > 0.0 {
        let aq = node.leak_aquifer_share.clamp(0.0, 1.0);
        lost += ctx.emit_leak(out, leakage, aq);
    }
    if back > 0.0 {
        let (kind, aq) = match d.sector {
            Sector::Agriculture | Sector::Livestock => (
                ReturnKind::Agricultural,
                node.agri_aquifer_share.clamp(0.0, 1.0),
            ),
            Sector::Energy => (ReturnKind::Cooling, 0.0),
            _ => (ReturnKind::Wastewater, 0.0),
        };
        lost += ctx.emit(out, kind, back, aq);
    }
    (consumed, lost)
}

struct Route<'a> {
    node: usize,
    n: &'a Node,
}

impl Route<'_> {
    /// Splits `v` between aquifer (share `aq`) and river; returns the volume without a target.
    fn emit(&self, out: &mut Vec<ReturnFlow>, kind: ReturnKind, v: f64, aq: f64) -> f64 {
        let mut lost = 0.0;
        let to_aq = v * aq;
        let to_river = v - to_aq;
        match (self.n.return_cell, self.n.return_reach) {
            (Some(cell), _) if to_aq > 0.0 => {
                out.push(self.flow(kind, ReturnTarget::Aquifer { cell }, to_aq))
            }
            _ => lost += to_aq,
        }
        match self.n.return_reach {
            Some(reach) if to_river > 0.0 => {
                out.push(self.flow(kind, ReturnTarget::River { reach }, to_river))
            }
            _ => lost += to_river,
        }
        lost
    }

    /// Leakage never reaches a river: the aquifer share is returned, the rest is lost.
    fn emit_leak(&self, out: &mut Vec<ReturnFlow>, v: f64, aq: f64) -> f64 {
        match self.n.return_cell {
            Some(cell) if aq > 0.0 => {
                out.push(self.flow(ReturnKind::Leakage, ReturnTarget::Aquifer { cell }, v * aq));
                v * (1.0 - aq)
            }
            _ => v,
        }
    }

    fn flow(&self, kind: ReturnKind, target: ReturnTarget, m3d: f64) -> ReturnFlow {
        ReturnFlow {
            node: self.node,
            kind,
            target,
            m3d,
        }
    }
}

/// Progressive filling of one ranking group.
///
/// Every round, each active claim asks its first usable link for its remaining need; where the
/// asks on a source, a link or a treatment plant exceed what it has left at the start of the
/// round, every ask on it is scaled by the same factor, so the order of the claims does not
/// matter. The work per round is proportional to the claims still active (a claim that has its
/// water or no usable link left stays inactive: the capacities only shrink) and the buffers are
/// reused between rounds. With the river-aware sweep a draw changes the limit of every source on
/// its river, so `src_left` of a river source is computed where it is read (a network of a thousand
/// reaches has thousands of draws a day). `link_left` holds the links node by node, those of a node
/// from `link_at`.
#[allow(clippy::too_many_arguments)]
fn fill_group(
    group: &[usize],
    claims: &mut [Claim],
    nodes: &[Node],
    src_left: &mut [f64],
    link_at: &[usize],
    link_left: &mut [f64],
    treat_left: &mut [f64],
    net: &mut Option<CallState>,
) {
    let mut src_ask = vec![0.0; src_left.len()];
    let mut link_ask = vec![0.0; link_left.len()];
    let mut treat_ask = vec![0.0; treat_left.len()];
    // One ask of a round: claim, link, source-side volume and the source's, link's and
    // treatment's water left at the start of the round.
    struct Ask {
        claim: usize,
        link: usize,
        want: f64,
        src0: f64,
        link0: f64,
        treat0: f64,
    }
    let mut asks: Vec<Ask> = Vec::new();
    let mut active: Vec<usize> = group.to_vec();
    // With the river-aware sweep a source's water can change by the draws of others: every
    // claim stays in the scan then.
    let compact = net.is_none();
    // Every round exhausts a constraint or satisfies a claim; the bound is a safety net.
    let max_rounds = 4 * (group.len() + src_left.len() + claims.len() + 4);
    for _ in 0..max_rounds {
        asks.clear();
        active.retain(|&ci| {
            let c = &claims[ci];
            if c.need <= EPS || (c.public && treat_left[c.node] <= EPS) {
                return !compact;
            }
            let node = &nodes[c.node];
            let Some(li) = (0..node.links.len()).find(|&li| {
                let s = node.links[li].source;
                if let Some(n) = net.as_ref() {
                    n.refresh_source(s, src_left);
                }
                node.may_use(li, c.sector, c.public)
                    && link_left[link_at[c.node] + li] > EPS
                    && src_left[s] > EPS
            }) else {
                return !compact;
            };
            let s = node.links[li].source;
            let want = c.need * c.gross;
            asks.push(Ask {
                claim: ci,
                link: li,
                want,
                src0: src_left[s],
                link0: link_left[link_at[c.node] + li],
                treat0: treat_left[c.node],
            });
            src_ask[s] += want;
            link_ask[link_at[c.node] + li] += want;
            if c.public {
                treat_ask[c.node] += want;
            }
            true
        });
        if asks.is_empty() {
            return;
        }
        // Scale factors from the state at the start of the round, so claim order is irrelevant.
        for a in &asks {
            let (node_i, public, gross) = {
                let c = &claims[a.claim];
                (c.node, c.public, c.gross)
            };
            let li = a.link;
            let s = nodes[node_i].links[li].source;
            let mut f = (a.src0 / src_ask[s])
                .min(a.link0 / link_ask[link_at[node_i] + li])
                .min(1.0);
            if public {
                f = f.min(a.treat0 / treat_ask[node_i]);
            }
            if let Some(n) = net.as_ref() {
                n.refresh_source(s, src_left);
            }
            let take = (a.want * f)
                .min(src_left[s])
                .min(link_left[link_at[node_i] + li]);
            let take = if public {
                take.min(treat_left[node_i])
            } else {
                take
            };
            src_left[s] -= take;
            if let Some(n) = net.as_mut() {
                n.draw(s, take);
            }
            link_left[link_at[node_i] + li] -= take;
            if public {
                treat_left[node_i] -= take;
            }
            let c = &mut claims[a.claim];
            c.delivered += take / gross;
            c.need = (c.need - take / gross).max(0.0);
            match c.withdrawals.iter_mut().find(|w| w.0 == s) {
                Some(w) => w.1 += take,
                None => c.withdrawals.push((s, take)),
            }
        }
        // Clear the sums of this round (only the entries it touched).
        for a in &asks {
            let c = &claims[a.claim];
            src_ask[nodes[c.node].links[a.link].source] = 0.0;
            link_ask[link_at[c.node] + a.link] = 0.0;
            treat_ask[c.node] = 0.0;
        }
    }
}

/// Reasons of a claim's shortage; `link_left` starts at the first link of its node.
#[allow(clippy::too_many_arguments)]
fn explain_claim(
    c: &Claim,
    outranked: &[bool],
    nodes: &[Node],
    src_left: &[f64],
    usable0: &[f64],
    env: &[f64],
    sources: &[Source],
    link_left: &[f64],
    treat_left: &[f64],
) -> Vec<ShortageReason> {
    let mut r = Vec::new();
    if let Some(p) = c.permit_cut {
        r.push(ShortageReason::PermitCap { permit_m3d: p });
    }
    if c.need <= EPS {
        return r; // the whole shortfall is the permit cut
    }
    let node = &nodes[c.node];
    if !(0..node.links.len()).any(|li| node.may_use(li, c.sector, c.public)) {
        r.push(ShortageReason::NoSupply);
        return r;
    }
    if c.public && treat_left[c.node] <= EPS {
        r.push(ShortageReason::TreatmentCapacity);
    }
    for (li, l) in node.links.iter().enumerate() {
        if !node.may_use(li, c.sector, c.public) {
            continue;
        }
        let s = l.source;
        let reason = if link_left[li] <= EPS {
            ShortageReason::LinkCapacity { source: s }
        } else if src_left[s] <= EPS {
            let src = &sources[s];
            let above_reserve = (src.available_m3d - src.reserved_m3d.max(0.0)).max(0.0);
            if usable0[s] <= EPS {
                if env[s] > 0.0 && above_reserve > EPS {
                    ShortageReason::EnvironmentalFlow { source: s }
                } else {
                    ShortageReason::SourceDry { source: s }
                }
            } else if src.capacity_m3d < above_reserve - env[s] - EPS {
                ShortageReason::SourceCapacity { source: s }
            } else if outranked[c.link_at + li] {
                ShortageReason::OutrankedAtSource { source: s }
            } else {
                ShortageReason::SourceShared { source: s }
            }
        } else {
            continue;
        };
        if !r.contains(&reason) {
            r.push(reason);
        }
    }
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    fn river(avail: f64) -> Source {
        Source {
            kind: SourceKind::River { reach: 0 },
            available_m3d: avail,
            capacity_m3d: f64::INFINITY,
            reserved_m3d: 0.0,
            mean_flow_m3d: avail,
        }
    }

    fn demand(sector: Sector, m3d: f64) -> NodeDemand {
        NodeDemand {
            sector,
            demand_m3d: m3d,
            consumptive_fraction: 0.5,
            public: false,
            permit_m3d: None,
            seniority: 0,
        }
    }

    fn link(source: usize) -> Link {
        Link {
            source,
            max_m3d: f64::INFINITY,
        }
    }

    fn law(model: Model) -> Law {
        Law {
            model,
            enforce_permits: false,
            env_flow: EnvFlow::Off,
        }
    }

    fn close(a: f64, b: f64) {
        assert!((a - b).abs() < 1e-6, "{a} != {b}");
    }

    /// Conservation checks shared by all scenarios.
    fn check(a: &Allocation, sources: &[Source], law: &Law) {
        for c in &a.claims {
            close(c.delivered_m3d + c.shortage_m3d, c.requested_m3d);
            assert!(c.delivered_m3d >= -1e-12 && c.shortage_m3d >= -1e-9);
        }
        for (k, s) in sources.iter().enumerate() {
            let e = match (s.kind, law.env_flow) {
                (SourceKind::River { .. }, EnvFlow::Fixed(q)) => q,
                (SourceKind::River { .. }, EnvFlow::FractionOfMean(f)) => f * s.mean_flow_m3d,
                _ => 0.0,
            };
            let w = a.source_withdrawal_m3d[k];
            assert!(w <= s.capacity_m3d + 1e-6, "capacity exceeded");
            assert!(
                w <= (s.available_m3d - s.reserved_m3d - e).max(0.0) + 1e-6,
                "availability or reserve violated"
            );
        }
        assert!(
            a.balance_residual_m3d().abs() < 1e-6,
            "residual {}",
            a.balance_residual_m3d()
        );
    }

    #[test]
    fn ample_water_meets_all_demand() {
        let s = [river(1000.0)];
        let n = [Node::new(
            vec![
                demand(Sector::Household, 100.0),
                demand(Sector::Agriculture, 300.0),
            ],
            vec![link(0)],
        )];
        let l = law(Model::Proportional);
        let a = allocate(&s, &n, &l);
        check(&a, &s, &l);
        close(a.source_withdrawal_m3d[0], 400.0);
        assert!(a.claims.iter().all(|c| c.reasons.is_empty()));
    }

    #[test]
    fn proportional_cuts_everyone_equally() {
        let s = [river(200.0)];
        let n = [
            Node::new(vec![demand(Sector::Household, 100.0)], vec![link(0)]),
            Node::new(vec![demand(Sector::Agriculture, 300.0)], vec![link(0)]),
        ];
        let l = law(Model::Proportional);
        let a = allocate(&s, &n, &l);
        check(&a, &s, &l);
        close(a.claims[0].delivered_m3d, 50.0);
        close(a.claims[1].delivered_m3d, 150.0);
        assert_eq!(
            a.claims[0].reasons,
            vec![ShortageReason::SourceShared { source: 0 }]
        );
    }

    #[test]
    fn sector_priority_serves_household_first() {
        let s = [river(200.0)];
        let n = [
            Node::new(vec![demand(Sector::Agriculture, 300.0)], vec![link(0)]),
            Node::new(vec![demand(Sector::Household, 100.0)], vec![link(0)]),
        ];
        let l = law(Model::SectorPriority(vec![Sector::Household]));
        let a = allocate(&s, &n, &l);
        check(&a, &s, &l);
        close(a.claims[1].delivered_m3d, 100.0);
        close(a.claims[0].delivered_m3d, 100.0);
        assert_eq!(
            a.claims[0].reasons,
            vec![ShortageReason::OutrankedAtSource { source: 0 }]
        );
        // Reversed order: agriculture first.
        let l2 = law(Model::SectorPriority(vec![
            Sector::Agriculture,
            Sector::Household,
        ]));
        let a2 = allocate(&s, &n, &l2);
        close(a2.claims[0].delivered_m3d, 200.0);
        close(a2.claims[1].delivered_m3d, 0.0);
    }

    #[test]
    fn seniority_orders_by_right_and_shares_ties() {
        let s = [river(150.0)];
        let mut junior = demand(Sector::Household, 100.0);
        junior.seniority = 1900;
        let mut senior_a = demand(Sector::Agriculture, 100.0);
        senior_a.seniority = 1850;
        let mut senior_b = demand(Sector::Agriculture, 100.0);
        senior_b.seniority = 1850;
        let n = [
            Node::new(vec![junior], vec![link(0)]),
            Node::new(vec![senior_a], vec![link(0)]),
            Node::new(vec![senior_b], vec![link(0)]),
        ];
        let l = law(Model::Seniority);
        let a = allocate(&s, &n, &l);
        check(&a, &s, &l);
        close(a.claims[1].delivered_m3d, 75.0);
        close(a.claims[2].delivered_m3d, 75.0);
        close(a.claims[0].delivered_m3d, 0.0);
        assert!(matches!(
            a.claims[0].reasons[0],
            ShortageReason::OutrankedAtSource { .. }
        ));
    }

    #[test]
    fn permit_quota_caps_claim() {
        let s = [river(1000.0)];
        let mut d = demand(Sector::Agriculture, 300.0);
        d.permit_m3d = Some(120.0);
        let n = [Node::new(vec![d], vec![link(0)])];
        let mut l = law(Model::Proportional);
        l.enforce_permits = true;
        let a = allocate(&s, &n, &l);
        check(&a, &s, &l);
        close(a.claims[0].delivered_m3d, 120.0);
        assert_eq!(
            a.claims[0].reasons,
            vec![ShortageReason::PermitCap { permit_m3d: 120.0 }]
        );
        l.enforce_permits = false;
        close(allocate(&s, &n, &l).claims[0].delivered_m3d, 300.0);
    }

    #[test]
    fn environmental_flow_stays_in_river() {
        let mut s = [river(100.0)];
        s[0].mean_flow_m3d = 200.0;
        let n = [Node::new(
            vec![demand(Sector::Agriculture, 100.0)],
            vec![link(0)],
        )];
        // Fixed 30 m3/day: 70 can be taken.
        let mut l = law(Model::Proportional);
        l.env_flow = EnvFlow::Fixed(30.0);
        let a = allocate(&s, &n, &l);
        check(&a, &s, &l);
        close(a.source_withdrawal_m3d[0], 70.0);
        assert_eq!(
            a.claims[0].reasons,
            vec![ShortageReason::SourceShared { source: 0 }]
        );
        // 60 % of the mean (120) exceeds the flow: nothing may be taken.
        l.env_flow = EnvFlow::FractionOfMean(0.6);
        let a = allocate(&s, &n, &l);
        check(&a, &s, &l);
        close(a.source_withdrawal_m3d[0], 0.0);
        assert_eq!(
            a.claims[0].reasons,
            vec![ShortageReason::EnvironmentalFlow { source: 0 }]
        );
        // Aquifer sources are not subject to the river rule.
        s[0].kind = SourceKind::Aquifer { cell: 0 };
        close(allocate(&s, &n, &l).claims[0].delivered_m3d, 100.0);
    }

    /// Two nodes on their own river sources; the second is outside the law (a unit abroad).
    fn governed_and_foreign() -> ([Source; 2], [Node; 2]) {
        let mut s = [river(100.0), river(100.0)];
        s[1].kind = SourceKind::River { reach: 1 };
        for src in &mut s {
            src.mean_flow_m3d = 200.0;
        }
        let node = |source: usize| {
            let mut farm = demand(Sector::Agriculture, 80.0);
            farm.permit_m3d = Some(30.0);
            let mut home = demand(Sector::Household, 50.0);
            home.permit_m3d = Some(30.0);
            Node::new(vec![farm, home], vec![link(source)])
        };
        let mut n = [node(0), node(1)];
        n[1].governed = false;
        (s, n)
    }

    #[test]
    fn the_law_leaves_ungoverned_nodes_as_without_a_law() {
        let (s, n) = governed_and_foreign();
        let none = allocate(&s, &n, &law(Model::Proportional));
        let foreign = |a: &Allocation| -> Vec<f64> {
            a.claims
                .iter()
                .filter(|c| c.node == 1)
                .map(|c| c.delivered_m3d)
                .collect()
        };
        let strict = Law {
            model: Model::SectorPriority(vec![Sector::Household]),
            enforce_permits: true,
            env_flow: EnvFlow::FractionOfMean(0.25),
        };
        let a = allocate(&s, &n, &strict);
        // The governed node: permits cap both claims at 30, the environmental flow keeps 50 of
        // the 100 in the river; household first.
        close(a.source_withdrawal_m3d[0], 50.0);
        close(a.claims[1].delivered_m3d, 30.0);
        close(a.claims[0].delivered_m3d, 20.0);
        // The node abroad: no permit cap, no environmental flow, pro rata as with no law.
        assert_eq!(foreign(&a), foreign(&none));
        close(a.source_withdrawal_m3d[1], 100.0);
        assert!(a.claims.iter().filter(|c| c.node == 1).all(|c| {
            !c.reasons.iter().any(|r| {
                matches!(
                    r,
                    ShortageReason::PermitCap { .. } | ShortageReason::EnvironmentalFlow { .. }
                )
            })
        }));
        for model in [
            Model::Seniority,
            Model::SectorPriority(vec![Sector::Agriculture]),
        ] {
            let l = Law {
                model,
                enforce_permits: true,
                env_flow: EnvFlow::Fixed(60.0),
            };
            assert_eq!(foreign(&allocate(&s, &n, &l)), foreign(&none));
        }
        assert!(a.balance_residual_m3d().abs() < 1e-6);
    }

    #[test]
    fn a_source_shared_with_a_governed_node_keeps_the_law() {
        let (s, mut n) = governed_and_foreign();
        n[1].links = vec![link(0)];
        assert_eq!(governed_sources(2, &n), vec![true, true]);
        // Source 0 drawn on only from abroad, source 1 by nobody.
        n[0].links.clear();
        assert_eq!(governed_sources(2, &n), vec![false, true]);
        let mut l = law(Model::Proportional);
        l.env_flow = EnvFlow::Fixed(60.0);
        // Only the node abroad draws on source 0: no environmental flow is kept there.
        close(allocate(&s, &n, &l).source_withdrawal_m3d[0], 100.0);
    }

    #[test]
    fn falls_back_to_next_source_and_reports_capacity() {
        let mut s = [river(60.0), river(500.0)];
        s[1].kind = SourceKind::Aquifer { cell: 3 };
        s[1].capacity_m3d = 80.0;
        let n = [Node::new(
            vec![demand(Sector::Household, 200.0)],
            vec![link(0), link(1)],
        )];
        let l = law(Model::Proportional);
        let a = allocate(&s, &n, &l);
        check(&a, &s, &l);
        close(a.claims[0].delivered_m3d, 140.0);
        let r = &a.claims[0].reasons;
        assert!(r.contains(&ShortageReason::SourceShared { source: 0 }));
        assert!(r.contains(&ShortageReason::SourceCapacity { source: 1 }));
        close(a.pumping_m3s(5)[3], 80.0 / 86_400.0);
        close(a.river_withdrawal_m3d(1)[0], 60.0);
    }

    #[test]
    fn link_and_treatment_capacity_limit() {
        let s = [river(10_000.0)];
        let mut d = demand(Sector::Household, 1000.0);
        d.public = true;
        let mut n = Node::new(
            vec![d],
            vec![Link {
                source: 0,
                max_m3d: 900.0,
            }],
        );
        n.treatment_capacity_m3d = 600.0;
        let l = law(Model::Proportional);
        let a = allocate(&s, &[n.clone()], &l);
        check(&a, &s, &l);
        close(a.claims[0].delivered_m3d, 600.0);
        assert_eq!(a.claims[0].reasons[0], ShortageReason::TreatmentCapacity);
        n.treatment_capacity_m3d = f64::INFINITY;
        let a = allocate(&s, &[n], &l);
        close(a.claims[0].delivered_m3d, 900.0);
        assert_eq!(
            a.claims[0].reasons,
            vec![ShortageReason::LinkCapacity { source: 0 }]
        );
    }

    #[test]
    fn distribution_loss_and_returns() {
        let s = [river(10_000.0)];
        let mut d = demand(Sector::Household, 800.0);
        d.public = true;
        d.consumptive_fraction = 0.25;
        let mut n = Node::new(vec![d], vec![link(0)]);
        n.network_loss_fraction = 0.2; // 20 % non-revenue (physical) water
        n.treatment_loss_fraction = 0.05;
        n.return_reach = Some(2);
        n.return_cell = Some(1);
        n.leak_aquifer_share = 0.5;
        let l = law(Model::Proportional);
        let a = allocate(&s, &[n], &l);
        check(&a, &s, &l);
        // withdrawal = 800 / (0.95 * 0.8) = 1052.63
        close(a.source_withdrawal_m3d[0], 800.0 / (0.95 * 0.8));
        let w = a.source_withdrawal_m3d[0];
        close(a.return_to_cells_m3d(2)[1], w * 0.95 * 0.2 * 0.5);
        // river gets wastewater (600) and backwash (5 %)
        close(a.return_to_reaches_m3d(3)[2], 600.0 + w * 0.05);
        close(a.consumed_m3d, 200.0);
        close(a.lost_m3d, w * 0.95 * 0.2 * 0.5);
    }

    /// Cutting a claim to a share afterwards gives what the allocation of the smaller demand gives, and the
    /// difference is handed out.
    #[test]
    fn unused_water_is_the_difference_to_the_smaller_demand() {
        let s = [river(10_000.0)];
        let node = |first: f64| {
            let mut a = demand(Sector::Household, first);
            a.public = true;
            a.consumptive_fraction = 0.25;
            let b = demand(Sector::Industry, 300.0);
            let mut n = Node::new(vec![a, b], vec![link(0)]);
            n.network_loss_fraction = 0.2;
            n.treatment_loss_fraction = 0.05;
            n.return_reach = Some(0);
            n.return_cell = Some(1);
            n.leak_aquifer_share = 0.5;
            n
        };
        let l = law(Model::Proportional);
        let nodes = [node(800.0)];
        let whole = allocate(&s, &nodes, &l);
        let small = allocate(&s, &[node(200.0)], &l);
        for why in [Cut::NoDemand, Cut::Short(ShortageReason::PowerOutage)] {
            let mut cut = whole.clone();
            let unused = cut.cut_use(&nodes, 0, 0.25, why.clone());
            close(cut.claims[0].delivered_m3d, 200.0);
            let short = matches!(why, Cut::Short(_));
            close(cut.claims[0].shortage_m3d, if short { 600.0 } else { 0.0 });
            close(cut.source_withdrawal_m3d[0], small.source_withdrawal_m3d[0]);
            close(cut.consumed_m3d, small.consumed_m3d);
            close(cut.lost_m3d, small.lost_m3d);
            close(
                cut.return_to_reaches_m3d(1)[0],
                small.return_to_reaches_m3d(1)[0],
            );
            close(
                cut.return_to_cells_m3d(2)[1],
                small.return_to_cells_m3d(2)[1],
            );
            let gone: f64 = unused.withdrawals.iter().map(|w| w.1).sum();
            close(
                gone,
                whole.source_withdrawal_m3d[0] - small.source_withdrawal_m3d[0],
            );
            let back: f64 = unused.returns.iter().map(|r| r.m3d).sum();
            let returned = |a: &Allocation| a.return_flows.iter().map(|r| r.m3d).sum::<f64>();
            close(back, returned(&whole) - returned(&small));
        }
        // Nothing to cut.
        let mut same = whole.clone();
        assert_eq!(
            same.cut_use(&nodes, 1, 1.0, Cut::NoDemand),
            Unused::default()
        );
        assert_eq!(same, whole);
    }

    #[test]
    fn agricultural_return_split_and_missing_target() {
        let s = [river(10_000.0)];
        let mut d = demand(Sector::Agriculture, 1000.0);
        d.consumptive_fraction = 0.6;
        let mut n = Node::new(vec![d], vec![link(0)]);
        n.return_reach = Some(0);
        n.return_cell = Some(0);
        n.agri_aquifer_share = 0.25;
        let l = law(Model::Proportional);
        let a = allocate(&s, &[n.clone()], &l);
        check(&a, &s, &l);
        close(a.return_to_cells_m3d(1)[0], 100.0);
        close(a.return_to_reaches_m3d(1)[0], 300.0);
        n.return_reach = None;
        n.return_cell = None;
        let a = allocate(&s, &[n], &l);
        check(&a, &s, &l);
        close(a.lost_m3d, 400.0);
    }

    #[test]
    fn no_supply_reason_and_explain() {
        let n = [Node::new(vec![demand(Sector::Livestock, 10.0)], vec![])];
        let a = allocate(&[], &n, &law(Model::Proportional));
        assert_eq!(a.claims[0].reasons, vec![ShortageReason::NoSupply]);
        assert!(a.claims[0].explain().contains("no supply link"));
        assert_eq!(a.shortage_by_sector(Sector::Livestock), 10.0);
    }

    /// Deterministic pseudo-random scenarios: conservation under every model.
    #[test]
    fn conservation_on_random_scenarios() {
        let mut x: u64 = 12345;
        let mut rnd = move || {
            x = x
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            ((x >> 33) as f64) / f64::from(1u32 << 31)
        };
        for case in 0..60 {
            let n_src = 1 + (rnd() * 4.0) as usize;
            let sources: Vec<Source> = (0..n_src)
                .map(|k| Source {
                    kind: if k % 2 == 0 {
                        SourceKind::River { reach: k }
                    } else {
                        SourceKind::Aquifer { cell: k }
                    },
                    available_m3d: rnd() * 1000.0,
                    capacity_m3d: if rnd() < 0.3 {
                        rnd() * 300.0
                    } else {
                        f64::INFINITY
                    },
                    reserved_m3d: rnd() * 50.0,
                    mean_flow_m3d: rnd() * 1000.0,
                })
                .collect();
            let n_nodes = 1 + (rnd() * 5.0) as usize;
            let nodes: Vec<Node> = (0..n_nodes)
                .map(|_| {
                    let demands = (0..(1 + (rnd() * 3.0) as usize))
                        .map(|_| NodeDemand {
                            sector: Sector::ALL[(rnd() * 5.0) as usize % 5],
                            demand_m3d: rnd() * 400.0,
                            consumptive_fraction: rnd(),
                            public: rnd() < 0.5,
                            permit_m3d: if rnd() < 0.4 {
                                Some(rnd() * 300.0)
                            } else {
                                None
                            },
                            seniority: (rnd() * 3.0) as u32,
                        })
                        .collect();
                    let links = (0..n_src)
                        .filter_map(|s| {
                            if rnd() < 0.7 {
                                let m = if rnd() < 0.3 {
                                    rnd() * 200.0
                                } else {
                                    f64::INFINITY
                                };
                                Some(Link {
                                    source: s,
                                    max_m3d: m,
                                })
                            } else {
                                None
                            }
                        })
                        .collect();
                    let mut n = Node::new(demands, links);
                    n.treatment_capacity_m3d = if rnd() < 0.4 {
                        rnd() * 300.0
                    } else {
                        f64::INFINITY
                    };
                    n.treatment_loss_fraction = rnd() * 0.1;
                    n.network_loss_fraction = rnd() * 0.4;
                    n.return_reach = if rnd() < 0.7 { Some(0) } else { None };
                    n.return_cell = if rnd() < 0.7 { Some(0) } else { None };
                    n.agri_aquifer_share = rnd();
                    n.leak_aquifer_share = rnd();
                    n
                })
                .collect();
            for model in [
                Model::Proportional,
                Model::SectorPriority(vec![Sector::Agriculture, Sector::Household]),
                Model::Seniority,
            ] {
                let l = Law {
                    model,
                    enforce_permits: case % 2 == 0,
                    env_flow: if case % 3 == 0 {
                        EnvFlow::FractionOfMean(0.1)
                    } else {
                        EnvFlow::Off
                    },
                };
                let a = allocate(&sources, &nodes, &l);
                check(&a, &sources, &l);
                // Determinism.
                assert_eq!(a, allocate(&sources, &nodes, &l));
                // A shortage always has a reason.
                for c in &a.claims {
                    if c.shortage_m3d > 1e-6 {
                        assert!(
                            !c.reasons.is_empty(),
                            "case {case}: unexplained shortage {c:?}"
                        );
                    }
                }
            }
        }
    }
}
