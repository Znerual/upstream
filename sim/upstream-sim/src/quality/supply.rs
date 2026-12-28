//! Drinking-water chain per demand node: raw water from the sources that actually supply it,
//! treatment train per source class, tap water, and diarrhoeal health outcome per season.
//!
//! The chain is driven day by day from the water allocation of the basin: every public claim
//! of a node names the sources and volumes it was supplied from; the raw water of the node is
//! the volume-weighted mix of those sources' concentrations, each source treated by the train
//! of its class (spring, aquifer, river, reservoir) before mixing. Households on their own
//! wells (non-public claims) drink the raw source water. The daily service level follows the
//! tap water ([`super::health::effective_service`]) and the daily cases are accumulated into
//! a season report ([`SupplySystem::season_report`]) that the game shows.
//!
//! Units: pathogens per 100 mL, nitrate as mg NO3/L, volumes in m3, cost in USD per m3 (the
//! unit of [`super::treatment::Stage::cost_per_m3`]).
//!
//! Microbial raw water: surface sources carry the faecal coliform concentration of the river
//! or lake; virus and protozoa are caller-set ratios to it (assumed, as in
//! `docs/modules/quality.md`). Groundwater classes have an input baseline concentration that
//! rises with heavy rain (fast conduit flow in karst; the multiplier is a heuristic input).
//! Cyanotoxin follows lake chlorophyll in bloom: microcystin = ratio * chlorophyll * bloom
//! risk (ratio assumed). External supplies (transfer, desalination, reuse) are treated as
//! clean.

use super::aquifer::{Guidelines, nitrate_n_to_no3};
use super::epidemic::{CholeraDay, CholeraParams, CholeraState, Exposure, Mixing, MobilityParams};
use super::health::{
    ChronicCounter, Group, HealthParams, Sanitation, Service, microbial_class, season_outcome,
};
use super::treatment::{Conditions, Stage, TreatmentTrain, Water, tap_water};
use crate::water_use::allocate::{Allocation, Node, SourceKind};

/// Class of a supply source; selects the treatment train and the microbial raw-water model.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SourceClass {
    Spring,
    Aquifer,
    River,
    Reservoir,
    /// Transfer, desalination, reuse: not modelled, treated as clean.
    External,
}

impl SourceClass {
    pub const ALL: [SourceClass; 5] = [
        SourceClass::Spring,
        SourceClass::Aquifer,
        SourceClass::River,
        SourceClass::Reservoir,
        SourceClass::External,
    ];

    pub fn of(kind: SourceKind) -> Self {
        match kind {
            SourceKind::Spring(_) => Self::Spring,
            SourceKind::Aquifer { .. } => Self::Aquifer,
            SourceKind::River { .. } => Self::River,
            SourceKind::Reservoir(_) => Self::Reservoir,
            _ => Self::External,
        }
    }

    pub fn index(self) -> usize {
        self as usize
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "spring" => Some(Self::Spring),
            "aquifer" | "well" | "groundwater" => Some(Self::Aquifer),
            "river" => Some(Self::River),
            "reservoir" | "lake" => Some(Self::Reservoir),
            "external" => Some(Self::External),
            _ => None,
        }
    }
}

/// A treatment stage by name: coagulation_filtration, slow_sand, chlorination, uv,
/// ultrafiltration, reverse_osmosis, nitrate_ion_exchange, activated_alumina, activated_carbon.
pub fn stage_by_name(name: &str) -> Option<Stage> {
    match name.trim() {
        "coagulation_filtration" => Some(Stage::coagulation_filtration()),
        "slow_sand" => Some(Stage::slow_sand()),
        "chlorination" => Some(Stage::chlorination()),
        "uv" => Some(Stage::uv()),
        "ultrafiltration" => Some(Stage::ultrafiltration()),
        "reverse_osmosis" => Some(Stage::reverse_osmosis()),
        "nitrate_ion_exchange" => Some(Stage::nitrate_ion_exchange()),
        "activated_alumina" => Some(Stage::activated_alumina()),
        "activated_carbon" => Some(Stage::activated_carbon()),
        _ => None,
    }
}

/// Concentrations of a source on a day, from the quality layer of the basin.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SourceWater {
    /// Faecal coliforms, per 100 mL (surface sources; groundwater uses the baseline).
    pub fc_per_100ml: f64,
    /// Nitrate-N, mg N/L.
    pub nitrate_n_mg_l: f64,
    /// Dissolved solids, mg/L.
    pub tds_mg_l: f64,
    /// Chlorophyll-a (ug/L) and bloom risk (0..1) of a lake source.
    pub chl_ug_l: f64,
    pub bloom_risk: f64,
    /// Turbidity of a surface source from its suspended sediment, or of a karst spring after storms,
    /// NTU (0 without a sediment layer).
    pub turbidity_ntu: f64,
    /// Faecal indicator per 100 mL that comes from people infected with cholera, routed down
    /// the river network (`RiverQuality::route_tracer`); `None` for sources without the
    /// transport (groundwater: the node's own load `w` applies).
    pub infected_fc_per_100ml: Option<f64>,
}

/// Coefficients shared by all nodes.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct SupplyParams {
    /// Treatment train per source class, indexed by [`SourceClass::index`].
    pub trains: [TreatmentTrain; 5],
    /// Virus and protozoa per faecal coliform (assumed ratios).
    pub virus_per_fc: f64,
    pub protozoa_per_fc: f64,
    /// Groundwater baseline faecal coliforms per 100 mL for springs and aquifers.
    pub spring_fc_base: f64,
    pub aquifer_fc_base: f64,
    /// Factor on the groundwater baseline at heavy-rain intensity 1.
    pub groundwater_rain_multiplier: f64,
    /// Microcystin (ug/L) per ug/L chlorophyll at bloom risk 1.
    pub microcystin_per_chl: f64,
    /// Share of consumers with intermittent supply and the log reduction of ingress water.
    pub intermittent_share: f64,
    pub ingress_log: f64,
    pub guidelines: Guidelines,
    pub health: HealthParams,
    /// Handwashing and point-of-use filter shares in the population.
    pub handwashing: f64,
    pub filter: f64,
    /// Daily runoff above which a day counts as heavy rain (mm); the intensity is
    /// `min(1, runoff / (2 * threshold))` above it.
    pub heavy_rain_runoff_mm: f64,
    /// Cholera transmission and outcome ([`super::epidemic`]).
    pub cholera: CholeraParams,
    /// Mobility of people between the nodes for the cholera model (gravity model, see
    /// [`super::epidemic::Mixing::gravity`]).
    pub mobility: MobilityParams,
    /// Volume share of sewage in the public tap water: a cross-connection between sewer and
    /// supply (0 = none; failure scenario input), and the faecal indicator of sewage per 100 mL
    /// (raw domestic sewage 1e6 to 1e8, Metcalf and Eddy; assumed 1e7).
    pub cross_connection_share: f64,
    pub sewage_fc_per_100ml: f64,
}

impl Default for SupplyParams {
    fn default() -> Self {
        let train = |names: &[&str]| {
            TreatmentTrain::new(names.iter().filter_map(|n| stage_by_name(n)).collect())
        };
        Self {
            trains: [
                train(&["chlorination"]),
                train(&[]),
                train(&["coagulation_filtration", "chlorination"]),
                train(&["coagulation_filtration", "chlorination"]),
                train(&[]),
            ],
            virus_per_fc: 0.01,
            protozoa_per_fc: 0.001,
            spring_fc_base: 1.0,
            aquifer_fc_base: 0.1,
            groundwater_rain_multiplier: 20.0,
            microcystin_per_chl: 0.05,
            intermittent_share: 0.0,
            ingress_log: 2.0,
            guidelines: Guidelines::default(),
            health: HealthParams::default(),
            handwashing: 0.8,
            filter: 0.0,
            heavy_rain_runoff_mm: 20.0,
            cholera: CholeraParams::default(),
            mobility: MobilityParams::default(),
            cross_connection_share: 0.0,
            sewage_fc_per_100ml: 1.0e7,
        }
    }
}

/// Population of a node.
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct NodePeople {
    /// People on public supply and people on their own wells or springs.
    pub public: f64,
    pub private: f64,
    /// Share of all people connected to a sewer (the rest has improved on-site sanitation).
    pub sewer_share: f64,
}

/// One node's chain on one day.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct NodeSupplyDay {
    /// Raw water of the public supply (volume-weighted mix), treated water and tap water.
    pub raw: Water,
    pub treated: Water,
    pub tap: Water,
    /// Water of own wells (untreated).
    pub private: Water,
    /// Share of the public supply by source index (source, share).
    pub shares: Vec<(usize, f64)>,
    pub service: Option<Service>,
    pub cases: f64,
    pub deaths: f64,
    /// Cholera cases and deaths of the day (included in `cases` and `deaths`).
    pub cholera_cases: f64,
    pub cholera_deaths: f64,
    /// Treatment cost of the day, USD, and the part for water from rivers and reservoirs.
    pub cost_usd: f64,
    pub surface_cost_usd: f64,
    /// Public volume of the day, m3.
    pub volume_m3: f64,
}

/// Season summary of a node, for the game.
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct NodeSeason {
    pub days: u32,
    pub cases: f64,
    pub deaths: f64,
    /// Cholera cases and deaths of the season (included in `cases` and `deaths`) and the
    /// largest share of the node's people infected on a day.
    pub cholera_cases: f64,
    pub cholera_deaths: f64,
    pub cholera_infected_max: f64,
    pub cost_usd: f64,
    /// Part of the cost for water from rivers and reservoirs, USD.
    #[serde(default)]
    pub surface_cost_usd: f64,
    pub volume_m3: f64,
    /// Mean tap-water nitrate, mg NO3/L, and its season maximum.
    pub nitrate_mean: f64,
    pub nitrate_max: f64,
    /// Mean tap-water faecal indicator per 100 mL.
    pub bacteria_mean: f64,
    /// Days on which the tap water met the microbial guideline (< 1 per 100 mL) and all
    /// chemical guidelines.
    pub days_compliant: u32,
    pub days_microbial_fail: u32,
    pub days_nitrate_fail: u32,
    /// Mean raw-water nitrate of the public supply, mg NO3/L.
    pub raw_nitrate_mean: f64,
    /// Mean and highest raw-water turbidity of the public supply and mean tap turbidity, NTU,
    /// and the days the tap water was above 1 NTU (the operational limit of Directive (EU)
    /// 2020/2184 at the plant, "none to exceed 1 NTU").
    pub raw_turbidity_mean: f64,
    pub raw_turbidity_max: f64,
    pub turbidity_mean: f64,
    pub days_turbid: u32,
    /// Mean relative risk of the public group (against the baseline).
    pub relative_risk_mean: f64,
    /// Person-years of exposure above the nitrate guideline (public and private).
    pub nitrate_person_years: f64,
}

/// Public-health state the game sets for the next season.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct PublicHealth {
    /// Healthcare level 0..1 (case fatality of cholera interpolates with it).
    pub care_level: f64,
    /// Multiplier on the dose and the direct route from boil-water notices and hygiene
    /// promotion (1 = none).
    pub exposure_multiplier: f64,
    /// Country people per catchment person (see [`Exposure::scale`]).
    pub scale: f64,
}

impl Default for PublicHealth {
    fn default() -> Self {
        Self {
            care_level: 1.0,
            exposure_multiplier: 1.0,
            scale: 1.0,
        }
    }
}

/// Drinking-water chain of all nodes with the season accumulators.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct SupplySystem {
    pub params: SupplyParams,
    pub people: Vec<NodePeople>,
    /// Treatment train of a node's own plant (index = node); where set, it replaces the train
    /// of the source class for every source of that node. Empty or `None`: the class trains of
    /// `params`. The game sets it from the plants the player built.
    pub node_trains: Vec<Option<TreatmentTrain>>,
    /// Cholera compartments per node.
    pub cholera: Vec<CholeraState>,
    /// Time shares of the residents of a node in the other nodes (empty: nobody travels).
    pub mixing: Mixing,
    /// Public-health state set by the game each season.
    pub measures: PublicHealth,
    /// Per node: governed by the player (empty: every node). `measures` and the cholera
    /// imports of the player's country act on governed nodes only; the others (units abroad)
    /// take `foreign_measures`.
    pub governed: Vec<bool>,
    /// Public-health state of the nodes the player does not govern (no public-health law of
    /// the player, the base care level).
    pub foreign_measures: PublicHealth,
    season: Vec<NodeSeason>,
    chronic: Vec<ChronicCounter>,
}

impl SupplySystem {
    pub fn new(params: SupplyParams, people: Vec<NodePeople>) -> Self {
        let n = people.len();
        Self {
            params,
            people,
            node_trains: Vec::new(),
            cholera: vec![CholeraState::default(); n],
            mixing: Mixing::default(),
            measures: PublicHealth::default(),
            governed: Vec::new(),
            foreign_measures: PublicHealth::default(),
            season: vec![NodeSeason::default(); n],
            chronic: vec![ChronicCounter::default(); n],
        }
    }

    /// Whether node `k` is governed by the player.
    pub fn is_governed(&self, k: usize) -> bool {
        self.governed.get(k).copied().unwrap_or(true)
    }

    /// Public-health state of node `k`: `measures` for a governed node, `foreign_measures`
    /// otherwise.
    pub fn measures_of(&self, k: usize) -> PublicHealth {
        if self.is_governed(k) {
            self.measures
        } else {
            self.foreign_measures
        }
    }

    /// Introduces `persons` infected people (country equivalents) with cholera, spread over
    /// the governed nodes in proportion to their people (the imports enter the player's
    /// country; units abroad get none of them).
    pub fn introduce_cholera(&mut self, persons: f64) {
        let governed: Vec<bool> = (0..self.people.len())
            .map(|k| self.is_governed(k))
            .collect();
        let total: f64 = self
            .people
            .iter()
            .zip(&governed)
            .filter(|(_, g)| **g)
            .map(|(p, _)| p.public + p.private)
            .sum();
        if total <= 0.0 || persons <= 0.0 {
            return;
        }
        let scale = self.measures.scale.max(1e-12);
        for ((st, p), _) in self
            .cholera
            .iter_mut()
            .zip(&self.people)
            .zip(&governed)
            .filter(|(_, g)| **g)
        {
            let n = p.public + p.private;
            // Node persons: share of the import, scaled down to the catchment.
            st.seed(persons * n / total / scale, n);
        }
    }

    /// Share of the people infected (shedding) among the people whose wastewater goes to
    /// each of `reaches` reaches (`Node::return_reach`), for the river transport of cholera.
    pub fn infected_share_by_reach(&self, nodes: &[Node], reaches: usize) -> Vec<f64> {
        let mut num = vec![0.0; reaches];
        let mut den = vec![0.0; reaches];
        for (k, node) in nodes.iter().enumerate() {
            let (Some(r), Some(c), Some(p)) =
                (node.return_reach, self.cholera.get(k), self.people.get(k))
            else {
                continue;
            };
            if r < reaches {
                let n = p.public + p.private;
                num[r] += n * c.i;
                den[r] += n;
            }
        }
        num.iter()
            .zip(&den)
            .map(|(a, b)| if *b > 0.0 { a / b } else { 0.0 })
            .collect()
    }

    /// Heavy-rain intensity of a day with `runoff_mm` of basin runoff (0..1).
    pub fn heavy_rain(&self, runoff_mm: f64) -> f64 {
        let t = self.params.heavy_rain_runoff_mm.max(1e-9);
        if runoff_mm <= t {
            0.0
        } else {
            ((runoff_mm - t) / t).min(1.0)
        }
    }

    fn raw_water(&self, class: SourceClass, s: &SourceWater, rain: f64) -> Water {
        let p = &self.params;
        let bacteria = match class {
            SourceClass::Spring | SourceClass::Aquifer => {
                let base = if class == SourceClass::Spring {
                    p.spring_fc_base
                } else {
                    p.aquifer_fc_base
                };
                base * (1.0 + (p.groundwater_rain_multiplier - 1.0) * rain.clamp(0.0, 1.0))
            }
            SourceClass::River | SourceClass::Reservoir => s.fc_per_100ml,
            SourceClass::External => 0.0,
        };
        let clean = class == SourceClass::External;
        Water {
            bacteria,
            virus: bacteria * p.virus_per_fc,
            protozoa: bacteria * p.protozoa_per_fc,
            nitrate_no3: if clean {
                0.0
            } else {
                nitrate_n_to_no3(s.nitrate_n_mg_l)
            },
            tds: if clean { 0.0 } else { s.tds_mg_l },
            microcystin: if class == SourceClass::Reservoir {
                p.microcystin_per_chl * s.chl_ug_l * s.bloom_risk
            } else {
                0.0
            },
            turbidity_ntu: match class {
                SourceClass::River | SourceClass::Reservoir | SourceClass::Spring => {
                    s.turbidity_ntu.max(0.0)
                }
                _ => 0.0,
            },
            ..Water::default()
        }
    }

    /// Advances all nodes one day. `sources[k]` is the water of source `k` of the water
    /// system (same order as `Allocation::source_kind`), `runoff_mm` the day's basin runoff
    /// and `bloom` the highest bloom risk among the lake sources.
    pub fn day(
        &mut self,
        alloc: &Allocation,
        nodes: &[Node],
        sources: &[SourceWater],
        runoff_mm: f64,
    ) -> Vec<NodeSupplyDay> {
        let rain = self.heavy_rain(runoff_mm);
        let n = nodes.len().min(self.people.len());
        // Volumes per node and source, public and private: the sources a node drew on, in ascending
        // source order (a node uses a handful of the country's thousands of sources).
        let mut public: Vec<Vec<(usize, f64)>> = vec![Vec::new(); n];
        let mut private: Vec<Vec<(usize, f64)>> = vec![Vec::new(); n];
        let mut seen = vec![0usize; n];
        for c in &alloc.claims {
            if c.node >= n {
                continue;
            }
            let j = seen[c.node];
            seen[c.node] += 1;
            let is_public = nodes[c.node].demands.get(j).is_some_and(|d| d.public);
            let household = matches!(c.sector, crate::water_use::allocate::Sector::Household);
            let target = if is_public {
                &mut public[c.node]
            } else if household {
                &mut private[c.node]
            } else {
                continue;
            };
            for &(s, m3) in &c.withdrawals {
                if s < sources.len() {
                    match target.iter_mut().find(|e| e.0 == s) {
                        Some(e) => e.1 += m3.max(0.0),
                        None => target.push((s, m3.max(0.0))),
                    }
                }
            }
        }
        for row in public.iter_mut().chain(private.iter_mut()) {
            row.sort_by_key(|e| e.0);
        }
        let mut out = Vec::with_capacity(n);
        let mut exposures = Vec::with_capacity(n);
        for k in 0..n {
            let (day, exposure) =
                self.node_day(k, &nodes[k], &public[k], &private[k], alloc, sources, rain);
            out.push(day);
            exposures.push(exposure);
        }
        self.cholera_day(&mut out, &exposures);
        out
    }

    /// Cholera of all nodes on one day: the water hazard of every node, the mobility of
    /// [`Self::mixing`] (eq. 11 and 12 of [`super::epidemic::Mixing`]) and the SEIWR step.
    /// Adds the cases and deaths to the day and season of each node.
    fn cholera_day(&mut self, out: &mut [NodeSupplyDay], exposures: &[Exposure]) {
        let n = out.len().min(exposures.len()).min(self.cholera.len());
        let carried =
            |e: &Exposure| e.tap_share.unwrap_or(0.0) > 0.0 || e.private_share.unwrap_or(0.0) > 0.0;
        if !self.cholera[..n].iter().any(CholeraState::active)
            && !exposures[..n].iter().any(carried)
        {
            return;
        }
        let p = self.params.cholera;
        let water: Vec<f64> = (0..n)
            .map(|j| self.cholera[j].water_hazard(&p, &exposures[j]))
            .collect();
        let beta: Vec<f64> = exposures[..n]
            .iter()
            .map(|e| CholeraState::direct_beta(&p, e))
            .collect();
        let infected: Vec<f64> = self.cholera[..n].iter().map(|c| c.i).collect();
        let people: Vec<f64> = exposures[..n]
            .iter()
            .map(|e| e.public + e.private)
            .collect();
        let lambda = self.mixing.force(&water, &beta, &infected, &people);
        for k in 0..n {
            let c: CholeraDay = self.cholera[k].advance(&p, &exposures[k], lambda[k]);
            let day = &mut out[k];
            day.cases += c.cases;
            day.deaths += c.deaths;
            day.cholera_cases = c.cases;
            day.cholera_deaths = c.deaths;
            let s = &mut self.season[k];
            s.cases += c.cases;
            s.deaths += c.deaths;
            s.cholera_cases += c.cases;
            s.cholera_deaths += c.deaths;
            s.cholera_infected_max = s.cholera_infected_max.max(c.infected);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn node_day(
        &mut self,
        k: usize,
        node: &Node,
        public: &[(usize, f64)],
        private: &[(usize, f64)],
        alloc: &Allocation,
        sources: &[SourceWater],
        rain: f64,
    ) -> (NodeSupplyDay, Exposure) {
        let p = &self.params;
        // Share of the faecal indicator that comes from infected people, per source: the
        // routed river tracer where there is one, else the node's own load (eq. 4).
        let w_local = self.cholera.get(k).map_or(0.0, |c| c.w);
        let infected_share = |sw: &SourceWater, raw_fc: f64| match sw.infected_fc_per_100ml {
            Some(inf) if raw_fc > 0.0 => (inf / raw_fc).clamp(0.0, 1.0),
            Some(_) => 0.0,
            None => w_local,
        };
        // Indicator from infected people in the treated and raw public water, per 100 mL.
        let (mut treated_inf, mut raw_inf) = (0.0, 0.0);
        let cond = |bloom: f64| Conditions {
            heavy_rain: rain,
            bloom,
        };
        let mut weights: Vec<(usize, f64)> =
            public.iter().copied().filter(|(_, v)| *v > 0.0).collect();
        let public_m3: f64 = public.iter().map(|e| e.1).sum();
        if weights.is_empty() {
            // No supply today: assume the node's first link would deliver.
            if let Some(l) = node.links.first() {
                weights.push((l.source, 1.0));
            }
        }
        let total: f64 = weights.iter().map(|(_, v)| v).sum();
        let mut day = NodeSupplyDay::default();
        let class_of = |s: usize| SourceClass::of(alloc.source_kind[s]);
        let mix = |acc: &mut Water, w: f64, x: &Water| {
            acc.bacteria += w * x.bacteria;
            acc.virus += w * x.virus;
            acc.protozoa += w * x.protozoa;
            acc.nitrate_no3 += w * x.nitrate_no3;
            acc.arsenic += w * x.arsenic;
            acc.fluoride += w * x.fluoride;
            acc.tds += w * x.tds;
            acc.microcystin += w * x.microcystin;
            acc.turbidity_ntu += w * x.turbidity_ntu;
        };
        for &(s, v) in &weights {
            let w = if total > 0.0 { v / total } else { 0.0 };
            let class = class_of(s);
            let sw = sources.get(s).copied().unwrap_or_default();
            let raw = self.raw_water(class, &sw, rain);
            let train = self
                .node_trains
                .get(k)
                .and_then(Option::as_ref)
                .unwrap_or(&p.trains[class.index()]);
            let treated = train.treat(&raw, &cond(sw.bloom_risk));
            let phi = infected_share(&sw, raw.bacteria);
            treated_inf += w * treated.bacteria * phi;
            raw_inf += w * raw.bacteria * phi;
            mix(&mut day.raw, w, &raw);
            mix(&mut day.treated, w, &treated);
            let cost = w * train.cost_per_m3_at(raw.turbidity_ntu) * public_m3;
            day.cost_usd += cost;
            if matches!(class, SourceClass::River | SourceClass::Reservoir) {
                day.surface_cost_usd += cost;
            }
            day.shares.push((s, w));
        }
        day.tap = tap_water(&day.treated, &day.raw, p.intermittent_share, p.ingress_log);
        // The same mix for the infected part (treatment removes it like the indicator).
        let ingress = p.intermittent_share.clamp(0.0, 1.0);
        let mut tap_inf =
            (1.0 - ingress) * treated_inf + ingress * raw_inf * 10f64.powf(-p.ingress_log);
        if p.cross_connection_share > 0.0 {
            // Sewage entering the network after treatment (cross-connection).
            let fc = p.cross_connection_share.min(1.0) * p.sewage_fc_per_100ml;
            day.tap.bacteria += fc;
            day.tap.virus += fc * p.virus_per_fc;
            day.tap.protozoa += fc * p.protozoa_per_fc;
            tap_inf += fc * w_local;
        }
        day.volume_m3 = public_m3;
        // Households on their own wells and springs drink groundwater. When the groundwater of a
        // node cannot cover their claim (low yield, demand stress) the allocation tops it up from
        // the river; that water is used for garden, washing and stock, not drunk raw, so only the
        // groundwater share counts for drinking and health. A node without a groundwater link
        // keeps all its sources.
        let is_ground = |s: usize| {
            matches!(
                alloc.source_kind[s],
                SourceKind::Spring(_) | SourceKind::Aquifer { .. }
            )
        };
        let has_ground_link = node.links.iter().any(|l| is_ground(l.source));
        let drunk = |s: usize| !has_ground_link || is_ground(s);
        let ptotal: f64 = private
            .iter()
            .filter(|(s, _)| drunk(*s))
            .map(|(_, v)| v)
            .sum();
        let mut private_inf = 0.0;
        if ptotal > 0.0 {
            for &(s, v) in private.iter().filter(|(s, v)| *v > 0.0 && drunk(*s)) {
                let sw = sources.get(s).copied().unwrap_or_default();
                let raw = self.raw_water(class_of(s), &sw, rain);
                private_inf += v / ptotal * raw.bacteria * infected_share(&sw, raw.bacteria);
                mix(&mut day.private, v / ptotal, &raw);
            }
        } else if let Some(l) = node.links.iter().find(|l| {
            matches!(
                alloc.source_kind[l.source],
                SourceKind::Spring(_) | SourceKind::Aquifer { .. }
            )
        }) {
            // Own wells and springs with no recorded withdrawal: the node's groundwater.
            let sw = sources.get(l.source).copied().unwrap_or_default();
            day.private = self.raw_water(class_of(l.source), &sw, rain);
            private_inf = day.private.bacteria * infected_share(&sw, day.private.bacteria);
        }

        let people = self.people[k];
        let sewer = people.sewer_share.clamp(0.0, 1.0);
        let group = |n: f64, access: Service, sanitation: Sanitation| Group {
            people: n,
            access,
            sanitation,
            handwashing: p.handwashing,
            filter: p.filter,
        };
        let mut cases = 0.0;
        let mut deaths = 0.0;
        let mut rr_public = 1.0;
        for (n, access, water) in [
            (people.public, Service::SafelyManaged, &day.tap),
            (people.private, Service::Basic, &day.private),
        ] {
            if n <= 0.0 {
                continue;
            }
            for (share, san) in [
                (sewer, Sanitation::Sewer),
                (1.0 - sewer, Sanitation::Improved),
            ] {
                let o = season_outcome(
                    &p.health,
                    &p.guidelines,
                    &group(n * share, access, san),
                    water,
                    rain,
                    1.0,
                );
                cases += o.cases;
                deaths += o.deaths;
                if access == Service::SafelyManaged && share >= 0.5 {
                    rr_public = o.relative_risk;
                }
            }
        }
        day.service = Some(super::health::effective_service(
            Service::SafelyManaged,
            &day.tap,
            &p.guidelines,
        ));
        // Cholera exposure of the day; the step runs for all nodes together (mobility).
        let share = |inf: f64, fc: f64| {
            if fc > 0.0 {
                (inf / fc).clamp(0.0, 1.0)
            } else {
                0.0
            }
        };
        let m = self.measures_of(k);
        let hand = 1.0 - p.handwashing.clamp(0.0, 1.0) * (1.0 - p.health.rr_handwashing);
        let direct = (sewer * p.health.rr_sewer + (1.0 - sewer) * p.health.rr_sanitation) * hand;
        let exposure = Exposure {
            public: people.public,
            private: people.private,
            tap_fc: day.tap.bacteria,
            private_fc: day.private.bacteria,
            tap_share: Some(share(tap_inf, day.tap.bacteria)),
            private_share: Some(share(private_inf, day.private.bacteria)),
            multiplier: m.exposure_multiplier,
            direct_rr: direct,
            care: m.care_level,
            scale: m.scale,
        };
        day.cases = cases;
        day.deaths = deaths;

        // Season accumulators.
        let g = p.guidelines;
        let s = &mut self.season[k];
        s.days += 1;
        s.cases += cases;
        s.deaths += deaths;
        s.cost_usd += day.cost_usd;
        s.surface_cost_usd += day.surface_cost_usd;
        s.volume_m3 += day.volume_m3;
        s.nitrate_mean += day.tap.nitrate_no3;
        s.nitrate_max = s.nitrate_max.max(day.tap.nitrate_no3);
        s.bacteria_mean += day.tap.bacteria;
        s.raw_nitrate_mean += day.raw.nitrate_no3;
        s.raw_turbidity_mean += day.raw.turbidity_ntu;
        s.raw_turbidity_max = s.raw_turbidity_max.max(day.raw.turbidity_ntu);
        s.turbidity_mean += day.tap.turbidity_ntu;
        s.days_turbid += u32::from(day.tap.turbidity_ntu > 1.0);
        s.relative_risk_mean += rr_public;
        let micro_fail =
            microbial_class(day.tap.bacteria) != super::health::MicrobialClass::Conforming;
        let nitrate_fail = day.tap.nitrate_no3 > g.nitrate_no3_mg_l;
        s.days_microbial_fail += u32::from(micro_fail);
        s.days_nitrate_fail += u32::from(nitrate_fail);
        s.days_compliant += u32::from(!micro_fail && super::health::chemically_safe(&day.tap, &g));
        self.chronic[k].add(people.public, day.tap.nitrate_no3, g.nitrate_no3_mg_l, 1.0);
        self.chronic[k].add(
            people.private,
            day.private.nitrate_no3,
            g.nitrate_no3_mg_l,
            1.0,
        );
        (day, exposure)
    }

    /// Finishes the season: the per-node summary since the last call; resets the counters.
    pub fn season_report(&mut self) -> Vec<NodeSeason> {
        let mut out = Vec::with_capacity(self.season.len());
        for (s, c) in self.season.iter_mut().zip(self.chronic.iter_mut()) {
            let mut r = *s;
            let d = f64::from(r.days.max(1));
            r.nitrate_mean /= d;
            r.bacteria_mean /= d;
            r.raw_nitrate_mean /= d;
            r.raw_turbidity_mean /= d;
            r.turbidity_mean /= d;
            r.relative_risk_mean /= d;
            r.nitrate_person_years = c.person_years_above;
            out.push(r);
            *s = NodeSeason::default();
            *c = ChronicCounter::default();
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::water_use::allocate::{ClaimResult, Link, NodeDemand, Sector};

    fn node() -> Node {
        let d = |public| NodeDemand {
            sector: Sector::Household,
            demand_m3d: 100.0,
            consumptive_fraction: 0.1,
            public,
            permit_m3d: None,
            seniority: 0,
        };
        Node::new(
            vec![d(true), d(false)],
            vec![
                Link {
                    source: 0,
                    max_m3d: 1e9,
                },
                Link {
                    source: 1,
                    max_m3d: 1e9,
                },
            ],
        )
    }

    fn alloc(w_spring: f64, w_river: f64, w_private: f64) -> Allocation {
        let claim = |sector, w: Vec<(usize, f64)>| ClaimResult {
            node: 0,
            sector,
            requested_m3d: w.iter().map(|x| x.1).sum(),
            delivered_m3d: w.iter().map(|x| x.1).sum(),
            shortage_m3d: 0.0,
            withdrawals: w.into(),
            reasons: vec![],
        };
        Allocation {
            claims: vec![
                claim(Sector::Household, vec![(0, w_spring), (1, w_river)]),
                claim(Sector::Household, vec![(0, w_private)]),
            ],
            source_withdrawal_m3d: vec![w_spring + w_private, w_river],
            source_kind: vec![SourceKind::Spring(0), SourceKind::River { reach: 0 }],
            return_flows: vec![],
            consumed_m3d: 0.0,
            lost_m3d: 0.0,
        }
    }

    fn system() -> SupplySystem {
        SupplySystem::new(
            SupplyParams::default(),
            vec![NodePeople {
                public: 9000.0,
                private: 1000.0,
                sewer_share: 0.9,
            }],
        )
    }

    fn sources(river_fc: f64, nitrate_n: f64) -> Vec<SourceWater> {
        vec![
            SourceWater {
                nitrate_n_mg_l: 1.0,
                ..Default::default()
            },
            SourceWater {
                fc_per_100ml: river_fc,
                nitrate_n_mg_l: nitrate_n,
                ..Default::default()
            },
        ]
    }

    #[test]
    fn raw_water_is_the_allocation_weighted_mix() {
        let mut s = system();
        let d = s.day(
            &alloc(300.0, 100.0, 0.0),
            &[node()],
            &sources(0.0, 3.0),
            1.0,
        );
        // 75 % spring (1.0 mg N/L), 25 % river (3.0): 1.5 mg N/L = 6.64 mg NO3/L.
        let expect = nitrate_n_to_no3(0.75 * 1.0 + 0.25 * 3.0);
        assert!((d[0].raw.nitrate_no3 - expect).abs() < 1e-9);
        assert!((d[0].shares[0].1 - 0.75).abs() < 1e-12);
        // Nitrate is not removed by the default trains.
        assert!((d[0].tap.nitrate_no3 - expect).abs() < 1e-9);
    }

    #[test]
    fn treatment_removes_river_bacteria_and_tap_is_conforming() {
        let mut s = system();
        let d = s.day(
            &alloc(0.0, 400.0, 0.0),
            &[node()],
            &sources(2000.0, 1.0),
            1.0,
        );
        assert!(d[0].raw.bacteria > 1000.0);
        assert!(d[0].tap.bacteria < 1.0, "{}", d[0].tap.bacteria);
        assert_eq!(d[0].service, Some(Service::SafelyManaged));
        assert!(d[0].cost_usd > 0.0);
    }

    #[test]
    fn heavy_rain_degrades_spring_water_and_raises_cases() {
        let dry = {
            let mut s = system();
            s.day(
                &alloc(400.0, 0.0, 100.0),
                &[node()],
                &sources(0.0, 1.0),
                1.0,
            )
        };
        let wet = {
            let mut s = system();
            s.day(
                &alloc(400.0, 0.0, 100.0),
                &[node()],
                &sources(0.0, 1.0),
                60.0,
            )
        };
        assert!(wet[0].raw.bacteria > 10.0 * dry[0].raw.bacteria);
        assert!(wet[0].cases > dry[0].cases);
        // Own untreated wells are hit directly.
        assert!(wet[0].private.bacteria > dry[0].private.bacteria);
    }

    /// A household claim on its own wells that the allocation tops up from a polluted river
    /// drinks only the groundwater share.
    #[test]
    fn own_wells_topped_up_from_the_river_drink_groundwater() {
        let mut a = alloc(300.0, 0.0, 100.0);
        a.claims[1].withdrawals.push((1, 100.0));
        a.source_withdrawal_m3d[1] += 100.0;
        let mut s = system();
        let d = s.day(&a, &[node()], &sources(2000.0, 1.0), 1.0);
        let clean = {
            let mut s = system();
            s.day(
                &alloc(300.0, 0.0, 100.0),
                &[node()],
                &sources(2000.0, 1.0),
                1.0,
            )
        };
        assert!(d[0].private.bacteria < 10.0, "{}", d[0].private.bacteria);
        assert!((d[0].private.bacteria - clean[0].private.bacteria).abs() < 1e-9);
        assert!((d[0].deaths - clean[0].deaths).abs() < 1e-12);
    }

    #[test]
    fn high_nitrate_fails_the_guideline_and_is_counted() {
        let mut s = system();
        // 15 mg N/L = 66 mg NO3/L, above the 50 mg/L guideline.
        for _ in 0..10 {
            s.day(&alloc(0.0, 400.0, 0.0), &[node()], &sources(0.0, 15.0), 1.0);
        }
        let r = s.season_report();
        assert_eq!(r[0].days, 10);
        assert_eq!(r[0].days_nitrate_fail, 10);
        assert_eq!(r[0].days_compliant, 0);
        assert!(r[0].nitrate_mean > 60.0);
        assert!((r[0].nitrate_person_years - 9_000.0 * 10.0 / 365.0).abs() < 1e-6);
        // Counters reset.
        assert_eq!(s.season_report()[0].days, 0);
    }

    #[test]
    fn season_cases_are_daily_sums_and_scale_with_population() {
        let mut s = system();
        let one = s.day(
            &alloc(400.0, 0.0, 100.0),
            &[node()],
            &sources(0.0, 1.0),
            1.0,
        );
        for _ in 0..90 {
            s.day(
                &alloc(400.0, 0.0, 100.0),
                &[node()],
                &sources(0.0, 1.0),
                1.0,
            );
        }
        let r = s.season_report();
        assert!((r[0].cases - 91.0 * one[0].cases).abs() < 1e-6 * r[0].cases);
        let mut big = SupplySystem::new(
            SupplyParams::default(),
            vec![NodePeople {
                public: 18_000.0,
                private: 2000.0,
                sewer_share: 0.9,
            }],
        );
        let two = big.day(
            &alloc(400.0, 0.0, 100.0),
            &[node()],
            &sources(0.0, 1.0),
            1.0,
        );
        assert!((two[0].cases / one[0].cases - 2.0).abs() < 1e-9);
    }

    #[test]
    fn external_sources_are_clean() {
        let s = system();
        let w = s.raw_water(
            SourceClass::External,
            &SourceWater {
                fc_per_100ml: 1e6,
                nitrate_n_mg_l: 30.0,
                ..Default::default()
            },
            1.0,
        );
        assert_eq!(w, Water::default());
        assert_eq!(SourceClass::parse("well"), Some(SourceClass::Aquifer));
        assert!(stage_by_name("uv").is_some() && stage_by_name("nope").is_none());
    }

    #[test]
    fn bloom_produces_microcystin_in_reservoir_water() {
        let s = system();
        let w = s.raw_water(
            SourceClass::Reservoir,
            &SourceWater {
                chl_ug_l: 40.0,
                bloom_risk: 0.8,
                ..Default::default()
            },
            0.0,
        );
        assert!((w.microcystin - 0.05 * 40.0 * 0.8).abs() < 1e-12);
    }

    /// Failure scenarios of cholera on the whole chain (docs/modules/quality.md, "Severe
    /// epidemics"). A node of 10,000 people on a river below sewage outfalls (3,000 faecal
    /// indicator per 100 mL, 20,000 in a flood of ten days in the middle of 120 days), three
    /// infected persons introduced two days before the flood.
    mod cholera_scenarios {
        use super::*;

        struct Run {
            cases: f64,
            deaths: f64,
        }

        fn run(
            train: Option<TreatmentTrain>,
            cross: f64,
            intermittent: f64,
            ingress_log: f64,
            multiplier: f64,
            care: f64,
        ) -> Run {
            let params = SupplyParams {
                cross_connection_share: cross,
                intermittent_share: intermittent,
                ingress_log,
                ..SupplyParams::default()
            };
            let mut s = SupplySystem::new(
                params,
                vec![NodePeople {
                    public: 9000.0,
                    private: 1000.0,
                    sewer_share: 0.9,
                }],
            );
            s.node_trains = vec![train];
            s.measures = PublicHealth {
                care_level: care,
                exposure_multiplier: multiplier,
                scale: 1.0,
            };
            let (mut cases, mut deaths) = (0.0, 0.0);
            for day in 0..120 {
                if day == 53 {
                    // Three infected arrivals two days before the flood.
                    s.introduce_cholera(3.0);
                }
                let runoff = if (55..65).contains(&day) { 60.0 } else { 1.0 };
                let fc = if runoff > 20.0 { 20_000.0 } else { 3000.0 };
                let d = s.day(
                    &alloc(0.0, 400.0, 100.0),
                    &[node()],
                    &sources(fc, 1.0),
                    runoff,
                );
                cases += d[0].cholera_cases;
                deaths += d[0].cholera_deaths;
            }
            Run { cases, deaths }
        }

        fn chlorine() -> Option<TreatmentTrain> {
            Some(TreatmentTrain::new(vec![Stage::chlorination()]))
        }

        fn none() -> Option<TreatmentTrain> {
            Some(TreatmentTrain::new(vec![]))
        }

        /// Normal supply (the default river train, coagulation and chlorination) with an
        /// imported case: no epidemic.
        #[test]
        fn treated_supply_stops_an_imported_case() {
            let r = run(None, 0.0, 0.0, 2.0, 1.0, 1.0);
            println!("normal: {} cases {} deaths", r.cases, r.deaths);
            assert!(r.cases < 30.0, "{}", r.cases);
            assert!(r.deaths < 1.0, "{}", r.deaths);
        }

        /// No treatment and a flood: a severe epidemic. Deaths per 100,000 over the 120 days
        /// lie between the Haiti 2010-11 national rate (about 100) and Hamburg 1892 (about
        /// 1,300; 8,605 deaths among 640,000 people) with the untreated case fatality.
        #[test]
        fn untreated_supply_and_a_flood_give_a_severe_epidemic() {
            let r = run(none(), 0.0, 0.0, 2.0, 1.0, 0.5);
            let per_100k = r.deaths / 10_000.0 * 1.0e5;
            println!(
                "untreated: {} cases {} deaths {per_100k} per 100k",
                r.cases, r.deaths
            );
            assert!(r.cases > 200.0, "{}", r.cases);
            assert!((100.0..2000.0).contains(&per_100k), "{per_100k}");
        }

        /// Chlorination alone (4 log for bacteria) contains the same epidemic.
        #[test]
        fn chlorination_contains_it() {
            let open = run(none(), 0.0, 0.0, 2.0, 1.0, 0.5);
            let chlorinated = run(chlorine(), 0.0, 0.0, 2.0, 1.0, 0.5);
            println!(
                "chlorinated: {} cases {} deaths",
                chlorinated.cases, chlorinated.deaths
            );
            assert!(chlorinated.cases < 0.05 * open.cases);
        }

        /// A sewer cross-connection defeats treatment; a boil-water notice and care reduce it.
        #[test]
        fn cross_connection_and_measures() {
            let treated = chlorine();
            let leak = run(treated.clone(), 1.0e-3, 0.0, 2.0, 1.0, 0.5);
            let clean = run(treated.clone(), 0.0, 0.0, 2.0, 1.0, 0.5);
            println!("leak {} clean {}", leak.cases, clean.cases);
            assert!(leak.cases > 20.0 * clean.cases.max(1.0));
            let boiled = run(treated.clone(), 1.0e-3, 0.0, 2.0, 0.02, 0.5);
            println!(
                "leak {} {} boiled {}",
                leak.cases, leak.deaths, boiled.cases
            );
            assert!(boiled.cases < 0.5 * leak.cases);
            let cared = run(treated, 1.0e-3, 0.0, 2.0, 1.0, 1.0);
            assert!(cared.deaths < 0.1 * leak.deaths);
            assert!((cared.cases - leak.cases).abs() < 1e-6 * leak.cases);
        }

        /// The player's public-health law and care level and the cholera imports of the player's
        /// country skip a node the player does not govern (a unit abroad): it takes the
        /// foreign measures, and the imports go to the governed nodes only.
        #[test]
        fn measures_and_imports_skip_ungoverned_nodes() {
            let people = NodePeople {
                public: 9000.0,
                private: 1000.0,
                sewer_share: 0.9,
            };
            let player = PublicHealth {
                care_level: 1.0,
                exposure_multiplier: 0.02,
                scale: 1.0,
            };
            let abroad = PublicHealth {
                care_level: 0.5,
                exposure_multiplier: 1.0,
                scale: 1.0,
            };
            let mut s = SupplySystem::new(SupplyParams::default(), vec![people; 2]);
            s.measures = player;
            s.foreign_measures = abroad;
            s.governed = vec![true, false];
            assert_eq!(s.measures_of(0), player);
            assert_eq!(s.measures_of(1), abroad);
            s.introduce_cholera(4.0);
            assert!(s.cholera[0].i > 0.0);
            assert_eq!(s.cholera[1].i, 0.0);
            // The same epidemic in a node abroad under the player's measures and in a governed
            // node under the foreign ones.
            let cases = |governed: bool, measures: PublicHealth| {
                let params = SupplyParams {
                    cross_connection_share: 1.0e-3,
                    ..SupplyParams::default()
                };
                let mut s = SupplySystem::new(params, vec![people]);
                s.node_trains = vec![chlorine()];
                s.measures = measures;
                s.foreign_measures = abroad;
                s.governed = vec![governed];
                s.cholera[0].seed(3.0, 10_000.0);
                (0..90)
                    .map(|_| {
                        s.day(
                            &alloc(0.0, 400.0, 100.0),
                            &[node()],
                            &sources(3000.0, 1.0),
                            1.0,
                        )[0]
                        .cholera_cases
                    })
                    .sum::<f64>()
            };
            let foreign = cases(false, player);
            assert_eq!(foreign, cases(true, abroad));
            assert!(cases(true, player) < 0.5 * foreign);
        }

        /// Cholera carried down the river: a town without any infected people that drinks
        /// untreated river water with Vibrio from upstream gets cases; without the routed
        /// infected indicator (and without own infected people) it gets none.
        #[test]
        fn river_transport_infects_a_downstream_town() {
            let run = |infected: Option<f64>| {
                let mut s = SupplySystem::new(
                    SupplyParams::default(),
                    vec![NodePeople {
                        public: 10_000.0,
                        private: 0.0,
                        sewer_share: 0.9,
                    }],
                );
                s.node_trains = vec![none()];
                let mut src = sources(3000.0, 1.0);
                for w in &mut src {
                    w.infected_fc_per_100ml = infected;
                }
                let mut cases = 0.0;
                for _ in 0..60 {
                    cases += s.day(&alloc(0.0, 500.0, 0.0), &[node()], &src, 1.0)[0].cholera_cases;
                }
                cases
            };
            assert_eq!(run(None), 0.0);
            assert_eq!(run(Some(0.0)), 0.0);
            assert!(run(Some(30.0)) > 1.0, "{}", run(Some(30.0)));
        }

        /// The infected share of the people whose wastewater goes to a reach.
        #[test]
        fn infected_share_goes_to_the_return_reach() {
            let mut s = SupplySystem::new(
                SupplyParams::default(),
                vec![
                    NodePeople {
                        public: 1000.0,
                        ..NodePeople::default()
                    };
                    2
                ],
            );
            s.cholera[0].i = 0.1;
            let mut a = node();
            a.return_reach = Some(1);
            let mut b = node();
            b.return_reach = Some(1);
            let shares = s.infected_share_by_reach(&[a, b], 3);
            assert_eq!(shares[0], 0.0);
            assert!((shares[1] - 0.05).abs() < 1e-12);
        }

        /// Intermittent supply: ingress of source water after treatment.
        #[test]
        fn intermittent_supply_lets_cholera_through() {
            let leak = run(chlorine(), 0.0, 1.0, 0.5, 1.0, 0.5);
            let tight = run(chlorine(), 0.0, 0.0, 0.5, 1.0, 0.5);
            assert!(
                leak.cases > 20.0 * tight.cases,
                "{} {}",
                leak.cases,
                tight.cases
            );
        }
    }
}
