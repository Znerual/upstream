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
}

/// Coefficients shared by all nodes.
#[derive(Clone, Debug)]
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
        }
    }
}

/// Population of a node.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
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
    /// Treatment cost of the day, USD.
    pub cost_usd: f64,
    /// Public volume of the day, m3.
    pub volume_m3: f64,
}

/// Season summary of a node, for the game.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct NodeSeason {
    pub days: u32,
    pub cases: f64,
    pub deaths: f64,
    pub cost_usd: f64,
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
    /// Mean relative risk of the public group (against the baseline).
    pub relative_risk_mean: f64,
    /// Person-years of exposure above the nitrate guideline (public and private).
    pub nitrate_person_years: f64,
}

/// Drinking-water chain of all nodes with the season accumulators.
#[derive(Clone, Debug)]
pub struct SupplySystem {
    pub params: SupplyParams,
    pub people: Vec<NodePeople>,
    /// Treatment train of a node's own plant (index = node); where set, it replaces the train
    /// of the source class for every source of that node. Empty or `None`: the class trains of
    /// `params`. The game sets it from the plants the player built.
    pub node_trains: Vec<Option<TreatmentTrain>>,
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
            season: vec![NodeSeason::default(); n],
            chronic: vec![ChronicCounter::default(); n],
        }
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
        // Volumes per node and source, public and private.
        let mut public = vec![vec![0.0; sources.len()]; n];
        let mut private = vec![vec![0.0; sources.len()]; n];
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
                if s < target.len() {
                    target[s] += m3.max(0.0);
                }
            }
        }
        let mut out = Vec::with_capacity(n);
        for k in 0..n {
            out.push(self.node_day(k, &nodes[k], &public[k], &private[k], alloc, sources, rain));
        }
        out
    }

    #[allow(clippy::too_many_arguments)]
    fn node_day(
        &mut self,
        k: usize,
        node: &Node,
        public: &[f64],
        private: &[f64],
        alloc: &Allocation,
        sources: &[SourceWater],
        rain: f64,
    ) -> NodeSupplyDay {
        let p = &self.params;
        let cond = |bloom: f64| Conditions {
            heavy_rain: rain,
            bloom,
        };
        let mut weights: Vec<(usize, f64)> = public
            .iter()
            .enumerate()
            .filter(|(_, v)| **v > 0.0)
            .map(|(s, v)| (s, *v))
            .collect();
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
            mix(&mut day.raw, w, &raw);
            mix(&mut day.treated, w, &treated);
            day.cost_usd += w * train.cost_per_m3() * public.iter().sum::<f64>();
            day.shares.push((s, w));
        }
        day.tap = tap_water(&day.treated, &day.raw, p.intermittent_share, p.ingress_log);
        day.volume_m3 = public.iter().sum();
        let ptotal: f64 = private.iter().sum();
        if ptotal > 0.0 {
            for (s, v) in private.iter().enumerate().filter(|(_, v)| **v > 0.0) {
                let sw = sources.get(s).copied().unwrap_or_default();
                let raw = self.raw_water(class_of(s), &sw, rain);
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
        day.cases = cases;
        day.deaths = deaths;

        // Season accumulators.
        let g = p.guidelines;
        let s = &mut self.season[k];
        s.days += 1;
        s.cases += cases;
        s.deaths += deaths;
        s.cost_usd += day.cost_usd;
        s.volume_m3 += day.volume_m3;
        s.nitrate_mean += day.tap.nitrate_no3;
        s.nitrate_max = s.nitrate_max.max(day.tap.nitrate_no3);
        s.bacteria_mean += day.tap.bacteria;
        s.raw_nitrate_mean += day.raw.nitrate_no3;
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
        day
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
            withdrawals: w,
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
}
