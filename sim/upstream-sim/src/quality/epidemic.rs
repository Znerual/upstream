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
#[derive(Clone, Copy, Debug, PartialEq)]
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
    /// Mean duration of infectiousness, days (1/gamma).
    pub infectious_days: f64,
    /// Environmental decay rate of the load `w`, per day (xi).
    pub env_decay_per_day: f64,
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
            vibrio_per_fc: 10.0,
            acid_barrier: 1.0e-3,
            severe_share: 0.05,
            infectious_days: 5.0,
            env_decay_per_day: 0.2,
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
    /// New infections, severe cases and deaths, persons.
    pub infections: f64,
    pub cases: f64,
    pub deaths: f64,
    /// Share of the people infected (shedding) at the end of the day.
    pub infected: f64,
}

/// Compartments of one node (fractions of its people).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CholeraState {
    pub s: f64,
    pub i: f64,
    pub r: f64,
    pub w: f64,
}

impl Default for CholeraState {
    fn default() -> Self {
        Self {
            s: 1.0,
            i: 0.0,
            r: 0.0,
            w: 0.0,
        }
    }
}

impl CholeraState {
    /// Introduces `persons` infected people (node persons, not scaled) into a node of `people`.
    pub fn seed(&mut self, persons: f64, people: f64) {
        if people <= 0.0 || persons <= 0.0 {
            return;
        }
        let f = (persons / people).min(self.s);
        self.s -= f;
        self.i += f;
    }

    /// Infected persons of the node.
    pub fn infected_persons(&self, people: f64) -> f64 {
        self.i * people
    }

    /// Advances one day.
    pub fn step(&mut self, p: &CholeraParams, e: &Exposure) -> CholeraDay {
        let people = e.public + e.private;
        if people <= 0.0 {
            return CholeraDay::default();
        }
        let gamma = 1.0 / p.infectious_days.max(1e-9);
        // Water route: probability of infection averaged over the two groups.
        let dose = |fc: f64| {
            p.drinking_ml_per_day * p.acid_barrier * p.vibrio_per_ml(self.w, fc) * e.multiplier
        };
        let p_water = (e.public * p.infection_probability(dose(e.tap_fc))
            + e.private * p.infection_probability(dose(e.private_fc)))
            / people;
        let beta_i = gamma * p.direct_r0 * e.direct_rr * e.multiplier;
        let lambda = -(1.0 - p_water.clamp(0.0, 1.0 - 1e-12)).ln() + beta_i * self.i;
        let new = self.s * (-(-lambda).exp_m1());
        let recovered = self.i * (-(-gamma).exp_m1());
        let lost = self.r * (-(-p.immunity_loss_per_day).exp_m1());
        self.s += lost - new;
        self.i += new - recovered;
        self.r += recovered - lost;
        // Environmental load relaxes to the infected share (exact step of eq. 4).
        self.w = self.i + (self.w - self.i) * (-p.env_decay_per_day).exp();
        // Fade-out below one infected person.
        if self.i * people * e.scale < p.min_infectious {
            self.r += self.i;
            self.i = 0.0;
        }
        let infections = new * people;
        let cases = infections * p.severe_share;
        CholeraDay {
            infections,
            cases,
            deaths: cases * p.case_fatality(e.care),
            infected: self.i,
        }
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
            assert!((st.s + st.i + st.r - 1.0).abs() < 1e-9);
            assert!(st.s >= -1e-12 && st.i >= 0.0 && st.r >= -1e-12 && st.w >= 0.0);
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
        let bad = p.r0(1000.0, direct, m);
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
        assert!(run(1000.0) > 2000.0, "{}", run(1000.0));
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
}
