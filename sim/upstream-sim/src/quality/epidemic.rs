//! Severe waterborne epidemics: cholera (SIWR transmission with a drinking-water dose-response).
//!
//! The diarrhoea model of [`super::health`] is an incidence multiplier (Wolf et al. 2022) and
//! has no pathogen, so it cannot produce an epidemic. This module adds one pathogen with a
//! real transmission structure. It needs introduction (an infected person, see
//! [`CholeraState::seed`]); without infected people nothing happens, whatever the water
//! quality. It spreads only while the water supply or the hygiene fails.
//!
//! # Model
//!
//! Compartments per demand node as fractions of its people: susceptible `s`, infected `i`
//! (shedding, with or without symptoms), recovered `r`, and the environmental pathogen load `w`
//! (proportional to the Vibrio concentration released into the local waters).
//!
//! The structure is the SIWR model of Tien and Earn (2010, Bull. Math. Biol. 72, 1506-1533),
//! equation (1) in the non-dimensional form restated in arXiv:1605.06790, with the loss of
//! immunity of the exponential model of that paper:
//!
//! ```text
//! (1) s' = omega r - lambda s
//! (2) i' = lambda s - gamma i
//! (3) r' = gamma i - omega r
//! (4) w' = xi (i - w)
//! (8) lambda = beta_I i - ln(1 - P(dose(w, tap water)))
//! ```
//!
//! The numbers are those of the section "Severe epidemics" of docs/modules/quality.md, which
//! lists the whole chain (5) to (10) with the parameters and their sources.
//!
//! In Tien and Earn the water route is the bilinear term `beta_W s w`. Here it is replaced by
//! the saturating dose-response of the infection hazard that Codeco (2001, BMC Infect. Dis. 1, 1,
//! hazard `a B / (K + B)` with an aquatic reservoir `B`) uses, with the concentration taken
//! from the drinking water of the node (the saturation is the beta-Poisson curve below). The basic reproduction number of the linearised model is Tien and Earn's
//! equation (2), `R0 = (beta_I + beta_W) / (gamma + mu)`, with `mu = 0` (no demography at
//! turn scale): [`CholeraParams::r0`].
//!
//! * Vibrio concentration in a water of faecal indicator `c` (per 100 mL): `v = rho w c / 100`
//!   per mL. The pathogens are carried by the faecal contamination, so every treatment stage,
//!   flood and intermittent-supply effect of [`super::treatment`] acts on it through the
//!   indicator `c` of the tap water (`tap.bacteria`); `rho` is the pathogen per indicator
//!   organism when the whole community is infected (assumed).
//! * Dose per person and day `d = V v a m` with `V` the drinking water (2 L, the QMRA default
//!   of the WHO guidelines), `a` the gastric-acid barrier (the fit below is for buffered
//!   volunteers; the infectious dose is about 1e4 times higher without bicarbonate, Cash et
//!   al. 1974, J. Infect. Dis. 129, 45-52, recalled; 1e-3 chosen) and `m` the exposure
//!   multiplier of the player's public-health measures (boil-water notices, hygiene).
//! * Probability of infection per day, beta-Poisson (approximate form; Haas, Rose and
//!   Gerba 1999, Quantitative Microbial Risk Assessment, ch. 9; Vibrio cholerae fit of the
//!   Hornick et al. 1971 volunteer data with buffer, `alpha = 0.25`, `N50 = 243`; values as
//!   listed in the QMRA Wiki and used in a 2024 river QMRA, Discover Water, doi
//!   10.1007/s43832-024-00059-z; the Hornick paper itself was not read):
//!   `P = 1 - (1 + d (2^(1/alpha) - 1) / N50)^(-alpha)`.
//! * Hazard: `lambda = -ln(1 - P_mean) + beta_I i`, `P_mean` weighted over the people on
//!   public supply and on their own wells. The step is solved exactly per day
//!   (`new = s (1 - exp(-lambda))`), so the compartments stay in `[0, 1]` and sum to one.
//! * Direct route `beta_I = gamma R_d m h`, `R_d` the direct reproduction number without
//!   sanitation and `h` the relative risk of the node's sanitation and hand washing (Wolf et
//!   al. 2022, as in [`super::health`]). Tien and Earn's `beta_I` covers person-to-person,
//!   food and household transmission.
//! * Cases are the severe, treatment-seeking cases: `sigma` x new infections with `sigma` = 0.05
//!   (about 75 % of infections are asymptomatic and 80 % of the symptomatic are mild, so about
//!   5 % of infections are severe; Nelson et al. 2009, Nat. Rev. Microbiol. 7, 693-702, as
//!   recalled; WHO cholera fact sheet: most infected people have no symptoms, a minority
//!   becomes severely ill). The ratio is lower for El Tor than for classical cholera (King et
//!   al. 2008, Nature 454, 877-880), so 0.05 is generous.
//! * Case fatality `f(h) = f_treated + (f_untreated - f_treated) (1 - care)`; WHO: below 1 %
//!   in treatment centres; untreated severe cholera kills 25 to 50 % (Sack et al. 2004,
//!   Lancet 363, 223-233; the current WHO fact sheet gives no percentage). `care` in 0..1
//!   is the healthcare level (a knowledge node in the game).
//!
//! Stochastic fade-out is approximated by an extinction floor: when fewer than
//! [`CholeraParams::min_infectious`] infected persons (in country-equivalents, see
//! [`Exposure::scale`]) are left, `i` is set to zero. Without it a deterministic tail of
//! 1e-9 persons would restart an epidemic decades later at the next flood.
//!
//! Units: days, persons as fractions of the node's people, faecal indicator per 100 mL.

/// Transmission, dose-response and outcome parameters of cholera (region-independent).
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct CholeraParams {
    /// Drinking water per person and day, mL.
    pub drinking_ml_per_day: f64,
    /// Beta-Poisson `alpha` and `N50` (cells) for infection.
    pub alpha: f64,
    pub n50: f64,
    /// Vibrio per faecal indicator organism at full prevalence.
    pub vibrio_per_fc: f64,
    /// Multiplier of the dose for the gastric-acid barrier: the dose-response fit is for
    /// volunteers with buffered stomachs, people drinking water have normal acid.
    pub acid_barrier: f64,
    /// Share of infections that are severe, treatment-seeking cases (reported cases).
    pub severe_share: f64,
    /// Mean incubation period, days (1/kappa): infected persons are exposed (not yet shedding,
    /// no symptoms) for this mean time before they become infectious and cases.
    pub incubation_days: f64,
    /// Mean duration of infectiousness, days (1/gamma).
    pub infectious_days: f64,
    /// Environmental decay rate of the load `w`, per day (xi).
    pub env_decay_per_day: f64,
    /// Loss rate of Vibrio in the rivers relative to the faecal-coliform loss rate of the
    /// reach (1: the same kinetics), for the transport down the network.
    pub river_decay_factor: f64,
    /// Rate of loss of immunity, per day (omega).
    pub immunity_loss_per_day: f64,
    /// Direct reproduction number without sanitation or hygiene.
    pub direct_r0: f64,
    /// Case fatality with full care and without care, deaths per severe case.
    pub cfr_treated: f64,
    pub cfr_untreated: f64,
    /// Fewer infected persons (country equivalents) than this: fade-out.
    pub min_infectious: f64,
}

impl Default for CholeraParams {
    fn default() -> Self {
        Self {
            drinking_ml_per_day: 2000.0,
            alpha: 0.25,
            n50: 243.0,
            vibrio_per_fc: 1.4,
            acid_barrier: 3.0e-4,
            severe_share: 0.05,
            incubation_days: 1.8,
            infectious_days: 5.0,
            env_decay_per_day: 0.2,
            river_decay_factor: 1.0,
            immunity_loss_per_day: 1.0 / (5.0 * 365.0),
            direct_r0: 0.8,
            cfr_treated: 0.01,
            cfr_untreated: 0.30,
            min_infectious: 0.5,
        }
    }
}

impl CholeraParams {
    /// Beta-Poisson probability of infection for a dose of `cells` (approximate form).
    pub fn infection_probability(&self, cells: f64) -> f64 {
        if cells <= 0.0 {
            return 0.0;
        }
        let k = 2f64.powf(1.0 / self.alpha) - 1.0;
        1.0 - (1.0 + cells * k / self.n50).powf(-self.alpha)
    }

    /// Slope of the infection probability at zero dose, per cell.
    pub fn dose_slope(&self) -> f64 {
        self.alpha * (2f64.powf(1.0 / self.alpha) - 1.0) / self.n50
    }

    /// Case fatality at healthcare level `care` (0..1).
    pub fn case_fatality(&self, care: f64) -> f64 {
        let c = care.clamp(0.0, 1.0);
        self.cfr_treated + (self.cfr_untreated - self.cfr_treated) * (1.0 - c)
    }

    /// Vibrio per mL in water of `fc_per_100ml` while a fraction `w` of the community sheds.
    pub fn vibrio_per_ml(&self, w: f64, fc_per_100ml: f64) -> f64 {
        self.vibrio_per_fc * w * fc_per_100ml / 100.0
    }

    /// Basic reproduction number of the linearised model (Tien and Earn 2010, eq. 2 with
    /// `mu = 0`): `(beta_I + beta_W) / gamma`. `beta_W` is the infections per infected person
    /// and day through water at the dose slope at zero, for people who drink water of
    /// `fc_per_100ml`; `direct` is the relative risk of the direct route (sanitation and
    /// hygiene) and `multiplier` the public-health exposure multiplier.
    pub fn r0(&self, fc_per_100ml: f64, direct: f64, multiplier: f64) -> f64 {
        let gamma = 1.0 / self.infectious_days;
        let beta_w = self.dose_slope()
            * self.drinking_ml_per_day
            * self.acid_barrier
            * self.vibrio_per_ml(1.0, fc_per_100ml);
        let beta_i = gamma * self.direct_r0 * direct;
        (beta_i + beta_w * multiplier) / gamma
    }
}

/// Exposure of a node on one day.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Exposure {
    /// People of the node on public supply and on their own wells.
    pub public: f64,
    pub private: f64,
    /// Faecal indicator of the tap water and of the private water, per 100 mL.
    pub tap_fc: f64,
    pub private_fc: f64,
    /// Share of the faecal indicator of the tap water and of the private water that comes
    /// from infected people (the `w` of eq. 5 for that water). `None`: the node's own
    /// environmental load `w` (eq. 4), the local route. The drinking-water chain sets it
    /// from the river transport of [`super::river::RiverQuality::route_tracer`] for river
    /// and reservoir sources.
    pub tap_share: Option<f64>,
    pub private_share: Option<f64>,
    /// Multiplier of dose and direct route from the player's public-health measures (1 = none).
    pub multiplier: f64,
    /// Relative risk of the direct route from sanitation and hand washing (1 = none).
    pub direct_rr: f64,
    /// Healthcare level, 0..1.
    pub care: f64,
    /// Country people per node person (the node is a sample; 1 = no scaling).
    pub scale: f64,
}

impl Default for Exposure {
    fn default() -> Self {
        Self {
            public: 0.0,
            private: 0.0,
            tap_fc: 0.0,
            private_fc: 0.0,
            tap_share: None,
            private_share: None,
            multiplier: 1.0,
            direct_rr: 1.0,
            care: 1.0,
            scale: 1.0,
        }
    }
}

/// Result of one day.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CholeraDay {
    /// New infections, severe cases (at the onset of symptoms, after the incubation) and
    /// deaths, persons.
    pub infections: f64,
    pub cases: f64,
    pub deaths: f64,
    /// Share of the people infected (shedding) at the end of the day.
    pub infected: f64,
}

/// Compartments of one node (fractions of its people): SEIWR.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct CholeraState {
    pub s: f64,
    /// Exposed: infected, in the incubation period, not yet shedding.
    pub e: f64,
    pub i: f64,
    pub r: f64,
    pub w: f64,
}

impl Default for CholeraState {
    fn default() -> Self {
        Self {
            s: 1.0,
            e: 0.0,
            i: 0.0,
            r: 0.0,
            w: 0.0,
        }
    }
}

impl CholeraState {
    /// Introduces `persons` infected people (node persons, not scaled) into a node of
    /// `people`. Travellers arrive shedding, so they enter the infectious compartment.
    pub fn seed(&mut self, persons: f64, people: f64) {
        if people <= 0.0 || persons <= 0.0 {
            return;
        }
        let f = (persons / people).min(self.s);
        self.s -= f;
        self.i += f;
    }

    /// Infected persons of the node (incubating and shedding).
    pub fn infected_persons(&self, people: f64) -> f64 {
        (self.e + self.i) * people
    }

    /// True while somebody in the node carries the infection.
    pub fn active(&self) -> bool {
        self.e > 0.0 || self.i > 0.0
    }

    /// Hazard of infection through drinking water at this node, per day: `-ln(1 - Pbar)` of
    /// eq. 8, with `Pbar` the beta-Poisson probability (eq. 7) averaged over the public and
    /// private people of the node.
    pub fn water_hazard(&self, p: &CholeraParams, e: &Exposure) -> f64 {
        let people = e.public + e.private;
        if people <= 0.0 {
            return 0.0;
        }
        let dose = |fc: f64, share: Option<f64>| {
            p.drinking_ml_per_day
                * p.acid_barrier
                * p.vibrio_per_ml(share.unwrap_or(self.w), fc)
                * e.multiplier
        };
        let p_water = (e.public * p.infection_probability(dose(e.tap_fc, e.tap_share))
            + e.private * p.infection_probability(dose(e.private_fc, e.private_share)))
            / people;
        -(1.0 - p_water.clamp(0.0, 1.0 - 1e-12)).ln()
    }

    /// Direct transmission rate `beta_I` of the node, per day and infected share present.
    pub fn direct_beta(p: &CholeraParams, e: &Exposure) -> f64 {
        p.direct_r0 * e.direct_rr * e.multiplier / p.infectious_days.max(1e-9)
    }

    /// Advances one day of a single node without mobility: the hazard is the water route of
    /// the node plus the direct route of its own infected people.
    pub fn step(&mut self, p: &CholeraParams, e: &Exposure) -> CholeraDay {
        let lambda = self.water_hazard(p, e) + Self::direct_beta(p, e) * self.i;
        self.advance(p, e, lambda)
    }

    /// Advances one day with the force of infection `lambda` (per day; from [`Self::step`] or
    /// from the mobility of [`Mixing`]). Each transition is solved exactly per day
    /// (`new = s (1 - exp(-lambda))`, onsets `e (1 - exp(-kappa))`, recoveries
    /// `i (1 - exp(-gamma))`), so the compartments stay in `[0, 1]` and sum to one.
    pub fn advance(&mut self, p: &CholeraParams, e: &Exposure, lambda: f64) -> CholeraDay {
        let people = e.public + e.private;
        if people <= 0.0 {
            return CholeraDay::default();
        }
        let gamma = 1.0 / p.infectious_days.max(1e-9);
        let kappa = 1.0 / p.incubation_days.max(1e-9);
        let new = self.s * (-(-lambda.max(0.0)).exp_m1());
        let onset = self.e * (-(-kappa).exp_m1());
        let recovered = self.i * (-(-gamma).exp_m1());
        let lost = self.r * (-(-p.immunity_loss_per_day).exp_m1());
        self.s += lost - new;
        self.e += new - onset;
        self.i += onset - recovered;
        self.r += recovered - lost;
        // Environmental load relaxes to the infected share (exact step of eq. 4).
        self.w = self.i + (self.w - self.i) * (-p.env_decay_per_day).exp();
        // Fade-out below one infected person.
        if (self.e + self.i) * people * e.scale < p.min_infectious {
            self.r += self.e + self.i;
            self.e = 0.0;
            self.i = 0.0;
        }
        let cases = onset * people * p.severe_share;
        CholeraDay {
            infections: new * people,
            cases,
            deaths: cases * p.case_fatality(e.care),
            infected: self.i,
        }
    }
}

/// Mobility of people between the nodes (Sattenspiel and Dietz 1995): `share[k][j]` is the
/// share of the time the residents of node `k` spend in node `j`; every row sums to one.
/// Residents of `k` meet the infected people present in `j` and drink its water there:
///
/// ```text
/// (11) i~_j = sum_l M_lj N_l i_l / sum_l M_lj N_l          infected share present in j
/// (12) lambda_k = sum_j M_kj (H_j + beta_I,j i~_j)        H_j water hazard of node j
/// ```
///
/// With `M` the identity this is the single-node hazard of eq. 8.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Mixing {
    pub share: Vec<Vec<f64>>,
}

/// Gravity model of the trips between units (region-independent parameters).
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct MobilityParams {
    /// Share of a person's time away from home (work, school, shopping), 0..1.
    pub away_share: f64,
    /// Exponent of the destination population (Balcan et al. 2009, gamma).
    pub destination_exponent: f64,
    /// Distance scale of the exponential distance kernel, km (Balcan et al. 2009, r).
    pub distance_km: f64,
}

impl Default for MobilityParams {
    fn default() -> Self {
        Self {
            away_share: 0.1,
            destination_exponent: 0.64,
            distance_km: 82.0,
        }
    }
}

/// Distances between the units of a river network, km: along the network between the reach
/// midpoints (valleys carry the roads in a river catchment), and within a unit the mean
/// distance of two random points of a square of the unit's area (0.5214 sqrt(A)).
pub fn network_distances_km(reaches: &[crate::river::Reach]) -> Vec<Vec<f64>> {
    let n = reaches.len();
    // Downstream path of every reach (itself first) and the distance of its midpoint from
    // the midpoint of each reach on that path.
    let path = |k: usize| {
        let mut out = vec![(k, 0.0)];
        let mut d = 0.5 * reaches[k].length_km.max(0.0);
        let mut at = k;
        while let Some(next) = reaches[at].downstream {
            if next >= n || out.iter().any(|(r, _)| *r == next) {
                break;
            }
            d += 0.5 * reaches[next].length_km.max(0.0);
            out.push((next, d));
            d += 0.5 * reaches[next].length_km.max(0.0);
            at = next;
        }
        out
    };
    let paths: Vec<Vec<(usize, f64)>> = (0..n).map(path).collect();
    let mut dist = vec![vec![f64::INFINITY; n]; n];
    // Place of every reach on the path of `k`.
    let mut place = vec![usize::MAX; n];
    for k in 0..n {
        for (at, &(m, _)) in paths[k].iter().enumerate() {
            place[m] = at;
        }
        for j in 0..n {
            if k == j {
                dist[k][j] = 0.5214 * reaches[k].area_km2.max(0.0).sqrt();
                continue;
            }
            // The first reach on the path of `k` that is also on the path of `j`.
            let common = (paths[j].iter().map(|&(m, dj)| (place[m], dj)))
                .min_by_key(|(at, _)| *at)
                .filter(|(at, _)| *at != usize::MAX);
            if let Some((at, dj)) = common {
                dist[k][j] = paths[k][at].1 + dj;
            }
        }
        for &(m, _) in &paths[k] {
            place[m] = usize::MAX;
        }
    }
    dist
}

/// Pairs of nodes from which [`Mixing::force`] runs on the rayon pool (below, waking the threads costs more
/// than they save), the nodes per block, and the homes summed side by side.
const PARALLEL_PAIRS: usize = 4_000_000;
const PARALLEL_BLOCK: usize = 256;
const HOMES: usize = 8;

impl Mixing {
    /// Gravity mixing (Balcan et al. 2009, PNAS 106, 21484, eq. 1 with the exponential
    /// kernel): trips from `k` to `j` in proportion to `N_j^gamma exp(-d_kj / r)`, the home
    /// unit included with its internal distance; a share `away_share` of the time is spent
    /// on these trips, the rest at home. `people` per node, `distance_km` from
    /// [`network_distances_km`] (infinite: no trips).
    pub fn gravity(people: &[f64], distance_km: &[Vec<f64>], m: &MobilityParams) -> Self {
        let n = people.len();
        let h = m.away_share.clamp(0.0, 1.0);
        let r = m.distance_km.max(1e-6);
        let attraction: Vec<f64> = (people.iter())
            .map(|p| p.powf(m.destination_exponent))
            .collect();
        let share = (0..n)
            .map(|k| {
                let weight: Vec<f64> = (0..n)
                    .map(|j| {
                        let d = distance_km.get(k).and_then(|row| row.get(j)).copied();
                        match d {
                            Some(d) if d.is_finite() && people[j] > 0.0 => {
                                attraction[j] * (-d / r).exp()
                            }
                            _ => 0.0,
                        }
                    })
                    .collect();
                let total: f64 = weight.iter().sum();
                (0..n)
                    .map(|j| {
                        let home = if j == k { 1.0 - h } else { 0.0 };
                        if total > 0.0 {
                            home + h * weight[j] / total
                        } else if j == k {
                            1.0
                        } else {
                            0.0
                        }
                    })
                    .collect()
            })
            .collect();
        Self { share }
    }

    /// Force of infection of every node (eq. 11 and 12) from the water hazard `water[j]`,
    /// the direct rate `beta[j]`, the infected share `infected[l]` and the people of the
    /// nodes. Without a matrix (or a wrong size) each node keeps its own hazard.
    pub fn force(&self, water: &[f64], beta: &[f64], infected: &[f64], people: &[f64]) -> Vec<f64> {
        let n = water.len();
        if self.share.len() != n {
            return (0..n).map(|k| water[k] + beta[k] * infected[k]).collect();
        }
        // People who infect nobody and nodes without a hazard add exact zeros: they are left out, which
        // on most days is nearly all of them.
        use rayon::prelude::*;
        let present = self.infected_present(infected, people);
        let hazard: Vec<f64> = (0..n).map(|j| water[j] + beta[j] * present[j]).collect();
        let places: Vec<(usize, f64)> = (hazard.into_iter().enumerate())
            .filter(|(_, h)| *h != 0.0)
            .collect();
        // Some homes at a time: the additions of one home wait for each other, those of different homes
        // do not.
        let mut out = vec![0.0; n];
        let homes = |(block, out): (usize, &mut [f64])| {
            let rows = &self.share[block * HOMES..][..out.len()];
            if let Ok(rows) = <&[Vec<f64>; HOMES]>::try_from(rows) {
                let mut sums = [0.0; HOMES];
                for &(j, h) in &places {
                    for (sum, row) in sums.iter_mut().zip(rows) {
                        *sum += row[j] * h;
                    }
                }
                out.copy_from_slice(&sums);
            } else {
                for (sum, row) in out.iter_mut().zip(rows) {
                    *sum = places.iter().fold(0.0, |sum, &(j, h)| sum + row[j] * h);
                }
            }
        };
        if n * places.len() >= PARALLEL_PAIRS {
            (out.par_chunks_mut(HOMES).enumerate())
                .with_min_len(PARALLEL_BLOCK / HOMES)
                .for_each(homes);
        } else {
            out.chunks_mut(HOMES).enumerate().for_each(homes);
        }
        out
    }

    /// Infected share of the people present in every node (eq. 11).
    fn infected_present(&self, infected: &[f64], people: &[f64]) -> Vec<f64> {
        let n = infected.len();
        let ill: Vec<usize> = (0..n).filter(|&l| infected[l] != 0.0).collect();
        if ill.is_empty() {
            return vec![0.0; n];
        }
        // Row by row (the matrix is stored by origin): the same sums in the same order per destination
        // as a loop over the origins of each destination, without striding through the matrix. Large
        // networks (the 5 km country: 4,776 nodes, 23 million entries read twice a day) split the
        // destinations into blocks on the rayon pool; every sum keeps its order, so the result does not
        // depend on the threads.
        use rayon::prelude::*;
        let (mut num, mut den) = (vec![0.0; n], vec![0.0; n]);
        let block = |j0: usize, num: &mut [f64], den: &mut [f64]| {
            for (row, &pl) in self.share.iter().zip(people) {
                for (d, &s) in den.iter_mut().zip(&row[j0..]) {
                    *d += s * pl;
                }
            }
            for &l in &ill {
                let (pl, il) = (people[l], infected[l]);
                for (a, &s) in num.iter_mut().zip(&self.share[l][j0..]) {
                    *a += s * pl * il;
                }
            }
        };
        if n * n >= PARALLEL_PAIRS {
            num.par_chunks_mut(PARALLEL_BLOCK)
                .zip(den.par_chunks_mut(PARALLEL_BLOCK))
                .enumerate()
                .for_each(|(c, (a, d))| block(c * PARALLEL_BLOCK, a, d));
        } else {
            block(0, &mut num, &mut den);
        }
        num.iter()
            .zip(&den)
            .map(|(a, d)| if *d > 0.0 { a / d } else { 0.0 })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn exposure(tap_fc: f64) -> Exposure {
        Exposure {
            public: 10_000.0,
            private: 0.0,
            tap_fc,
            ..Exposure::default()
        }
    }

    /// Beta-Poisson with alpha 0.25 and N50 243: half of the volunteers are infected at 243
    /// cells (the definition of N50, approximate form, within a few percent).
    #[test]
    fn dose_response_has_the_published_median() {
        let p = CholeraParams::default();
        assert!((p.infection_probability(243.0) - 0.5).abs() < 0.01);
        assert_eq!(p.infection_probability(0.0), 0.0);
        let low = p.infection_probability(1.0);
        assert!((low - p.dose_slope()).abs() / low < 0.05);
    }

    #[test]
    fn case_fatality_follows_the_care_level() {
        let p = CholeraParams::default();
        assert!((p.case_fatality(1.0) - 0.01).abs() < 1e-12);
        assert!((p.case_fatality(0.0) - 0.30).abs() < 1e-12);
        assert!(p.case_fatality(0.5) > p.case_fatality(0.9));
    }

    /// Compartments stay in [0, 1] and sum to one, also in a violent epidemic.
    #[test]
    fn compartments_are_conserved() {
        let p = CholeraParams::default();
        let mut st = CholeraState::default();
        st.seed(5.0, 10_000.0);
        for _ in 0..200 {
            st.step(&p, &exposure(1000.0));
            assert!((st.s + st.e + st.i + st.r - 1.0).abs() < 1e-9);
            assert!(st.s >= -1e-12 && st.e >= 0.0 && st.i >= 0.0 && st.r >= -1e-12 && st.w >= 0.0);
        }
    }

    /// Without an infected person nothing happens, however bad the water.
    #[test]
    fn no_introduction_no_epidemic() {
        let p = CholeraParams::default();
        let mut st = CholeraState::default();
        let mut cases = 0.0;
        for _ in 0..365 {
            cases += st.step(&p, &exposure(1.0e5)).cases;
        }
        assert_eq!(cases, 0.0);
    }

    /// Sub-critical (R0 < 1) infections die out; super-critical ones take off. The threshold
    /// is the R0 of Tien and Earn (eq. 2), checked through the growth of the infected share.
    #[test]
    fn threshold_follows_r0() {
        let p = CholeraParams::default();
        let (direct, m) = (0.7, 1.0);
        let good = p.r0(0.01, direct, m);
        let bad = p.r0(10_000.0, direct, m);
        assert!(good < 1.0 && bad > 1.0, "{good} {bad}");
        let run = |fc: f64| {
            let mut st = CholeraState::default();
            st.seed(50.0, 1.0e5);
            let e = Exposure {
                public: 1.0e5,
                tap_fc: fc,
                direct_rr: direct,
                ..Exposure::default()
            };
            let mut cases = 0.0;
            for _ in 0..120 {
                cases += st.step(&p, &e).cases;
            }
            cases
        };
        assert!(run(0.01) < 60.0, "{}", run(0.01));
        assert!(run(10_000.0) > 2000.0, "{}", run(10_000.0));
    }

    /// Exposure multiplier (boil-water notice) and care reduce the burden.
    #[test]
    fn measures_reduce_deaths() {
        let p = CholeraParams::default();
        let run = |multiplier: f64, care: f64| {
            let mut st = CholeraState::default();
            st.seed(50.0, 1.0e5);
            let e = Exposure {
                public: 1.0e5,
                tap_fc: 100.0,
                multiplier,
                care,
                ..Exposure::default()
            };
            (0..200).map(|_| st.step(&p, &e).deaths).sum::<f64>()
        };
        assert!(run(0.1, 0.5) < run(1.0, 0.5));
        assert!(run(1.0, 1.0) < 0.1 * run(1.0, 0.0));
    }

    /// Fade-out: a handful of infections at R0 < 1 end in extinction, not a tail.
    #[test]
    fn extinction_floor_removes_the_tail() {
        let p = CholeraParams::default();
        let mut st = CholeraState::default();
        st.seed(3.0, 1.0e5);
        for _ in 0..200 {
            st.step(&p, &exposure(0.0));
        }
        assert_eq!(st.i, 0.0);
    }

    /// Cases start after the incubation: none on the day of infection, a mean delay of about
    /// the incubation period (one-day steps, so a little longer).
    #[test]
    fn incubation_delays_the_cases() {
        let p = CholeraParams::default();
        let mut st = CholeraState::default();
        let e = Exposure {
            public: 1.0e5,
            tap_fc: 1.0e6,
            tap_share: Some(1.0),
            ..Exposure::default()
        };
        let first = st.step(&p, &e);
        assert!(first.infections > 100.0, "{first:?}");
        assert_eq!(first.cases, 0.0);
        // A cohort infected on one day: mean delay to the onset.
        let mut c = CholeraState {
            s: 0.0,
            e: 1.0,
            ..CholeraState::default()
        };
        let quiet = Exposure {
            public: 1.0e5,
            ..Exposure::default()
        };
        let mut mean = 0.0;
        for day in 1..60 {
            let d = c.advance(&p, &quiet, 0.0);
            mean += f64::from(day) * d.cases / (1.0e5 * p.severe_share);
        }
        assert!((1.5..2.6).contains(&mean), "{mean}");
    }

    #[test]
    fn network_distances_follow_the_river() {
        use crate::river::Reach;
        let r = |downstream, length_km| Reach {
            downstream,
            area_km2: 25.0,
            length_km,
        };
        // Y network: 0 and 1 join in 2.
        let d = network_distances_km(&[r(Some(2), 4.0), r(Some(2), 6.0), r(None, 2.0)]);
        assert!((d[0][2] - 3.0).abs() < 1e-12);
        assert!((d[0][1] - 7.0).abs() < 1e-12);
        assert!((d[1][0] - 7.0).abs() < 1e-12);
        assert!((d[2][2] - 0.5214 * 5.0).abs() < 1e-12);
    }

    /// The force is bit-identical to the plain loops in the documented order: below and above the size of
    /// the pool, with nobody, a few or most of the nodes ill, and with and without hazards in the water.
    #[test]
    fn force_equals_the_plain_sums_bit_for_bit() {
        for (n, ill_every, wet_every) in [
            (61, 1, 1),
            (549, 11, 7),
            (549, 1000, 90),
            (549, 0, 90),
            (2_051, 3, 2),
        ] {
            let people: Vec<f64> = (0..n).map(|k| 1000.0 + (k * 37 % 101) as f64).collect();
            let dist: Vec<Vec<f64>> = (0..n)
                .map(|k| {
                    (0..n)
                        .map(|j| (k as f64 - j as f64).abs() * 3.0 + 1.0)
                        .collect()
                })
                .collect();
            let mixing = Mixing::gravity(&people, &dist, &MobilityParams::default());
            let some = |k: usize, every: usize| every > 0 && k.is_multiple_of(every);
            let value = |k: usize, every: usize| if some(k, every) { k as f64 * 1e-5 } else { 0.0 };
            let water: Vec<f64> = (0..n).map(|k| value(k, wet_every)).collect();
            let beta: Vec<f64> = (0..n).map(|k| 0.1 + (k % 3) as f64 * 0.05).collect();
            let infected: Vec<f64> = (0..n).map(|k| value(k + 1, ill_every)).collect();
            let got = mixing.force(&water, &beta, &infected, &people);
            let (mut num, mut den) = (vec![0.0; n], vec![0.0; n]);
            for l in 0..n {
                for j in 0..n {
                    let m = mixing.share[l][j] * people[l];
                    num[j] += m * infected[l];
                    den[j] += m;
                }
            }
            let present: Vec<f64> = (0..n).map(|j| num[j] / den[j]).collect();
            for (k, g) in got.iter().enumerate() {
                let want: f64 = (0..n)
                    .map(|j| mixing.share[k][j] * (water[j] + beta[j] * present[j]))
                    .sum();
                assert_eq!(g.to_bits(), want.to_bits(), "node {k} of {n}");
            }
        }
    }

    #[test]
    fn gravity_mixing_rows_sum_to_one() {
        let dist = vec![
            vec![2.0, 5.0, 40.0],
            vec![5.0, 2.0, 35.0],
            vec![40.0, 35.0, 2.0],
        ];
        let m = Mixing::gravity(&[1.0e4, 2.0e3, 5.0e4], &dist, &MobilityParams::default());
        for row in &m.share {
            assert!((row.iter().sum::<f64>() - 1.0).abs() < 1e-12);
            assert!(row.iter().all(|x| *x >= 0.0));
        }
        // Home weight at least 1 - away share; the big town draws more than the small one.
        assert!(m.share[1][1] >= 0.8 && m.share[1][2] > m.share[1][0]);
        // Without mobility the force is the single-node hazard of eq. 8.
        let none = Mixing::default();
        let f = none.force(&[0.1, 0.0], &[0.2, 0.3], &[0.5, 0.0], &[1.0, 1.0]);
        assert!((f[0] - 0.2).abs() < 1e-12 && f[1] == 0.0);
    }

    /// Mobility carries cholera from a town with bad water into a town with clean water:
    /// without it the clean town stays free.
    #[test]
    fn mobility_carries_the_epidemic() {
        let p = CholeraParams::default();
        let run = |mixing: &Mixing| {
            let mut st = [CholeraState::default(); 2];
            st[0].seed(20.0, 1.0e5);
            let ex = [
                Exposure {
                    public: 1.0e5,
                    tap_fc: 1.0e4,
                    direct_rr: 0.53,
                    ..Exposure::default()
                },
                Exposure {
                    public: 1.0e5,
                    tap_fc: 0.1,
                    direct_rr: 0.53,
                    ..Exposure::default()
                },
            ];
            let mut cases = [0.0; 2];
            for _ in 0..200 {
                let water: Vec<f64> = (0..2).map(|k| st[k].water_hazard(&p, &ex[k])).collect();
                let beta: Vec<f64> = ex
                    .iter()
                    .map(|e| CholeraState::direct_beta(&p, e))
                    .collect();
                let lambda = mixing.force(&water, &beta, &[st[0].i, st[1].i], &[1.0e5, 1.0e5]);
                for k in 0..2 {
                    cases[k] += st[k].advance(&p, &ex[k], lambda[k]).cases;
                }
            }
            cases
        };
        let alone = run(&Mixing::default());
        let dist = vec![vec![2.0, 10.0], vec![10.0, 2.0]];
        let mixed = run(&Mixing::gravity(
            &[1.0e5, 1.0e5],
            &dist,
            &MobilityParams::default(),
        ));
        assert!(alone[0] > 1000.0 && alone[1] == 0.0, "{alone:?}");
        assert!(mixed[1] > 0.05 * mixed[0], "{mixed:?}");
    }

    /// Hamburg and Altona in 1892 (docs/modules/quality.md, Calibration). Hamburg drank
    /// unfiltered Elbe water, Altona sand-filtered Elbe water taken below Hamburg; their
    /// people mixed. Observed deaths per 100,000: Hamburg 1,344 (8,605 of 640,000), Altona
    /// 229 (328 of 143,000), a ratio of 0.17 (history of sanitation table, tekniskkulturarv.dk;
    /// secondary). Inputs: Hamburg's tap water 3,200 indicator per 100 mL (the middle of the
    /// estimate 1e3 to 1e4 from the city's sewage in the Elbe), Altona's raw water three
    /// times that, filtered by 2 log; sewers without hand washing (0.53); no rehydration.
    #[test]
    fn hamburg_and_altona_1892() {
        let p = CholeraParams::default();
        let (n_h, n_a) = (640_000.0, 143_000.0);
        let ex = [
            Exposure {
                public: n_h,
                tap_fc: 3200.0,
                direct_rr: 0.53,
                care: 0.0,
                ..Exposure::default()
            },
            Exposure {
                public: n_a,
                tap_fc: 3.0 * 3200.0 * 10f64.powf(-2.5),
                direct_rr: 0.53,
                care: 0.0,
                ..Exposure::default()
            },
        ];
        let dist = vec![vec![4.0, 4.0], vec![4.0, 3.0]];
        let mixing = Mixing::gravity(&[n_h, n_a], &dist, &MobilityParams::default());
        let mut st = [CholeraState::default(); 2];
        let mut deaths = [0.0; 2];
        let mut cases_h = 0.0;
        let mut by_day = Vec::new();
        for day in 0..120 {
            // Introduction through the water: for one week 2 % of the faecal indicator at
            // Hamburg's intake comes from cholera patients (ships and the port; a point
            // source, assumed: the speed of the outbreak needs one at this R0).
            let mut ex = ex;
            if day < 7 {
                ex[0].tap_share = Some(2.0e-2);
            }
            let water: Vec<f64> = (0..2).map(|k| st[k].water_hazard(&p, &ex[k])).collect();
            let beta: Vec<f64> = ex
                .iter()
                .map(|e| CholeraState::direct_beta(&p, e))
                .collect();
            let lambda = mixing.force(&water, &beta, &[st[0].i, st[1].i], &[n_h, n_a]);
            for k in 0..2 {
                let d = st[k].advance(&p, &ex[k], lambda[k]);
                deaths[k] += d.deaths;
                if k == 0 {
                    cases_h += d.cases;
                    by_day.push(cases_h);
                }
            }
        }
        // Days from the first case to 41 % and 76 % of the cases (observed about 15 and 25:
        // more than 7,000 cases by the end of August and 13,000 by 10 September after the
        // first death on 16 August, of about 17,000; Deutsches Aerzteblatt 2017).
        let first = by_day.iter().position(|c| *c >= 1.0).unwrap_or(0);
        let reach = |f: f64| by_day.iter().position(|c| *c >= f * cases_h).unwrap_or(0) - first;
        let (d41, d76) = (reach(0.41), reach(0.76));
        let per = |x: f64, n: f64| x / n * 1.0e5;
        let (h, a) = (per(deaths[0], n_h), per(deaths[1], n_a));
        println!(
            "Hamburg {:.0} cases and {h:.0} deaths per 100,000, Altona {a:.0}, ratio {:.2}; R0 {:.2}; 41 % after {d41} d, 76 % after {d76} d",
            per(cases_h, n_h),
            a / h,
            p.r0(3200.0, 0.53, 1.0)
        );
        assert!((700.0..2000.0).contains(&h), "{h}");
        assert!((0.05..0.5).contains(&(a / h)), "{}", a / h);
        assert!(d41 < 40 && d76 < 60, "{d41} {d76}");
    }

    /// Calibration scan (docs/modules/quality.md, Calibration): Hamburg 1892 for a range of
    /// rho * a and tap-water indicator; prints the days to 41 % and 76 % of the cases and the
    /// cases and deaths per 100,000. `cargo test -p upstream-sim hamburg_scan -- --ignored
    /// --nocapture`.
    #[test]
    #[ignore]
    fn hamburg_scan() {
        for kappa in [
            3.0e-5, 1.0e-4, 1.8e-4, 3.0e-4, 6.0e-4, 1.0e-3, 3.0e-3, 1.0e-2,
        ] {
            for c in [1000.0, 3200.0, 10_000.0] {
                let p = CholeraParams {
                    vibrio_per_fc: kappa / 3.0e-4,
                    acid_barrier: 3.0e-4,
                    ..CholeraParams::default()
                };
                let e = Exposure {
                    public: 640_000.0,
                    tap_fc: c,
                    direct_rr: 0.53,
                    care: 0.0,
                    ..Exposure::default()
                };
                let mut st = CholeraState::default();
                st.seed(10.0, 640_000.0);
                let mut daily = Vec::new();
                for _ in 0..120 {
                    daily.push(st.step(&p, &e));
                }
                let total: f64 = daily.iter().map(|d| d.cases).sum();
                let deaths: f64 = daily.iter().map(|d| d.deaths).sum();
                let first = daily.iter().position(|d| d.cases >= 1.0).unwrap_or(0);
                let mut cum = 0.0;
                let (mut d41, mut d76) = (None, None);
                for (k, d) in daily.iter().enumerate() {
                    cum += d.cases;
                    if d41.is_none() && cum >= 0.41 * total {
                        d41 = Some(k - first);
                    }
                    if d76.is_none() && cum >= 0.76 * total {
                        d76 = Some(k - first);
                    }
                }
                println!(
                    "kappa {kappa:.1e} c {c:>6.0} R0 {:>6.2}: 41 % after {:?} d, 76 % after {:?} d, {:.0} cases, {:.0} deaths per 100k",
                    p.r0(c, 0.53, 1.0),
                    d41,
                    d76,
                    total / 6.4,
                    deaths / 6.4
                );
            }
        }
    }
}
