//! Diarrhoeal disease by drinking-water service level with sanitation and handwashing
//! modifiers.
//!
//! Expected cases per season = population * baseline incidence * relative risks * flood
//! multiplier * season length / 365. Relative risks multiply (an independence assumption
//! that overstates combined effects; flagged in docs/modules/quality.md).
//!
//! Sources:
//! - Wolf et al. 2022, Lancet 400, 48-59 (124 studies, children in low and middle income
//!   settings, relative risk against unimproved or no intervention): handwashing promotion
//!   0.70 (0.64-0.76), point-of-use filtration 0.50 (0.41-0.60), solar disinfection 0.63,
//!   chlorination 0.66, sanitation overall 0.76 (0.61-0.94), sewer connection 0.53, improved
//!   on-premises supply with higher water quality 0.48 (0.26-0.87, two studies). No study
//!   covered safely managed services.
//! - Flood multiplier 1.40 (1.29-1.52, 42 studies); from the 2020 review
//!   in docs/research/quality.md (PubMed 33284047, not read in full).
//! - Service ladder after the WHO/UNICEF JMP: safely managed (improved, on premises,
//!   available when needed, free of faecal and priority chemical contamination), basic,
//!   limited, unimproved, surface water.
//! - Microbial risk classes for thermotolerant coliforms after WHO (Guidelines 4th ed., and
//!   Lloyd and Bartram 1991): conforming below 1 per 100 mL, low risk 1 to 10, intermediate
//!   10 to 100, high above 100.
//!
//! Wolf et al. 2022, table 1 (relative risk against an unimproved source): improved source
//! not on premises 0.81 (0.70-0.94, p 0.006), improved source on premises 0.79 (0.60-1.03,
//! p 0.076), on premises with higher water quality 0.48 (0.26-0.87), continuous supply on
//! premises 0.73 (0.37-1.44). Wolf et al. 2023 (Lancet 2023; the burden-of-disease
//! analysis, PMC10290941) uses only 0.48 for safely managed water, 0.53 for sewer-connected
//! sanitation and 0.70 for handwashing in its main text and gives nothing for the basic and
//! limited rungs there. The defaults for limited (0.81) and basic (0.79) are a mapping of
//! the "not on premises" and "on premises" rows of the 2022 table onto the JMP rungs, not
//! values the paper assigns to them; the unimproved and surface rungs are the reference (1.0).
//! They are inputs.

use super::aquifer::Guidelines;
use super::treatment::Water;

/// Drinking-water service level (JMP ladder).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Service {
    Surface = 0,
    Unimproved = 1,
    Limited = 2,
    Basic = 3,
    SafelyManaged = 4,
}

/// Sanitation level.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sanitation {
    None,
    Improved,
    Sewer,
}

/// WHO microbial risk class of drinking water by thermotolerant coliforms per 100 mL.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MicrobialClass {
    Conforming,
    Low,
    Intermediate,
    High,
}

/// Class of a tap water coliform count (per 100 mL).
pub fn microbial_class(fc_per_100ml: f64) -> MicrobialClass {
    if fc_per_100ml < 1.0 {
        MicrobialClass::Conforming
    } else if fc_per_100ml <= 10.0 {
        MicrobialClass::Low
    } else if fc_per_100ml <= 100.0 {
        MicrobialClass::Intermediate
    } else {
        MicrobialClass::High
    }
}

/// True when the chemicals meet the WHO guideline values.
pub fn chemically_safe(w: &Water, g: &Guidelines) -> bool {
    w.nitrate_no3 <= g.nitrate_no3_mg_l
        && w.arsenic <= g.arsenic_ug_l
        && w.fluoride <= g.fluoride_mg_l
        && w.microcystin <= g.microcystin_ug_l
}

/// Caps the service level by water quality: safely managed requires a conforming sample and
/// chemical compliance. Otherwise the level drops: low-risk water to basic, intermediate
/// to limited, high to unimproved (assumption of this module, the JMP only states the
/// two safely-managed criteria).
pub fn effective_service(access: Service, tap: &Water, g: &Guidelines) -> Service {
    let chem = chemically_safe(tap, g);
    let cap = match microbial_class(tap.bacteria) {
        MicrobialClass::Conforming if chem => Service::SafelyManaged,
        MicrobialClass::Conforming | MicrobialClass::Low => Service::Basic,
        MicrobialClass::Intermediate => Service::Limited,
        MicrobialClass::High => Service::Unimproved,
    };
    if (access as u8) <= (cap as u8) {
        access
    } else {
        cap
    }
}

/// Health parameters.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct HealthParams {
    /// Baseline diarrhoea incidence with surface water and no sanitation, episodes per
    /// person per year (input; for children under five about 2 to 4 in many settings,
    /// verify per region).
    pub baseline_incidence: f64,
    /// Relative risk by service level, indexed by [`Service`] as usize.
    pub rr_water: [f64; 5],
    /// Relative risks for improved sanitation and sewer connection (Wolf et al. 2022).
    pub rr_sanitation: f64,
    pub rr_sewer: f64,
    /// Relative risk of handwashing with soap (Wolf et al. 2022).
    pub rr_handwashing: f64,
    /// Relative risk of point-of-use filtration (Wolf et al. 2022).
    pub rr_filter: f64,
    /// Incidence multiplier at flood intensity 1.
    pub flood_multiplier: f64,
    /// Case fatality ratio (deaths per episode; input).
    pub case_fatality: f64,
}

impl Default for HealthParams {
    fn default() -> Self {
        Self {
            baseline_incidence: 3.0,
            rr_water: [1.0, 1.0, 0.81, 0.79, 0.48],
            rr_sanitation: 0.76,
            rr_sewer: 0.53,
            rr_handwashing: 0.70,
            rr_filter: 0.50,
            flood_multiplier: 1.40,
            case_fatality: 0.0005,
        }
    }
}

/// A group of people with the same exposure.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Group {
    pub people: f64,
    /// Water service level before the quality cap.
    pub access: Service,
    pub sanitation: Sanitation,
    /// Share practising handwashing with soap (0..1).
    pub handwashing: f64,
    /// Share using point-of-use filters (0..1).
    pub filter: f64,
}

/// Health outcome of a season.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Outcome {
    /// Expected diarrhoea episodes.
    pub cases: f64,
    /// Expected deaths.
    pub deaths: f64,
    /// Combined relative risk against the baseline.
    pub relative_risk: f64,
}

/// Expected diarrhoea of `group` during `days`, with tap water `tap` and flood intensity
/// `flood` (0..1).
pub fn season_outcome(
    p: &HealthParams,
    g: &Guidelines,
    group: &Group,
    tap: &Water,
    flood: f64,
    days: f64,
) -> Outcome {
    let service = effective_service(group.access, tap, g);
    let mix = |rr: f64, share: f64| 1.0 - share.clamp(0.0, 1.0) * (1.0 - rr);
    let san = match group.sanitation {
        Sanitation::None => 1.0,
        Sanitation::Improved => p.rr_sanitation,
        Sanitation::Sewer => p.rr_sewer,
    };
    let rr = p.rr_water[service as usize]
        * san
        * mix(p.rr_handwashing, group.handwashing)
        * mix(p.rr_filter, group.filter)
        * (1.0 + (p.flood_multiplier - 1.0) * flood.clamp(0.0, 1.0));
    let cases = group.people.max(0.0) * p.baseline_incidence * rr * days / 365.0;
    Outcome {
        cases,
        deaths: cases * p.case_fatality,
        relative_risk: rr,
    }
}

/// Running counter of chronic exposure: person-years above the guideline of one contaminant.
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ChronicCounter {
    pub person_years_above: f64,
}

impl ChronicCounter {
    /// Adds `people` exposed for `days` at `concentration` against `guideline`.
    pub fn add(&mut self, people: f64, concentration: f64, guideline: f64, days: f64) {
        if concentration > guideline {
            self.person_years_above += people * days / 365.0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn clean() -> Water {
        Water::default()
    }

    fn group(access: Service) -> Group {
        Group {
            people: 100_000.0,
            access,
            sanitation: Sanitation::None,
            handwashing: 0.0,
            filter: 0.0,
        }
    }

    /// Default relative risks are the Wolf et al. (2022) point estimates (table 1 and
    /// abstract): not on premises 0.81, on premises 0.79, higher quality 0.48, sewer 0.53,
    /// handwashing 0.70, filtration 0.50, improved sanitation 0.76.
    #[test]
    fn default_relative_risks_are_wolf_2022_point_estimates() {
        let p = HealthParams::default();
        assert_eq!(p.rr_water, [1.0, 1.0, 0.81, 0.79, 0.48]);
        assert_eq!(p.rr_sanitation, 0.76);
        assert_eq!(p.rr_sewer, 0.53);
        assert_eq!(p.rr_handwashing, 0.70);
        assert_eq!(p.rr_filter, 0.50);
        let g = Guidelines::default();
        assert_eq!(g.arsenic_ug_l, 10.0);
        assert_eq!(g.fluoride_mg_l, 1.5);
        assert_eq!(g.nitrate_no3_mg_l, 50.0);
        assert_eq!(g.microcystin_ug_l, 1.0);
    }

    #[test]
    fn service_ladder_and_modifiers() {
        let p = HealthParams::default();
        let g = Guidelines::default();
        let base = season_outcome(&p, &g, &group(Service::Surface), &clean(), 0.0, 365.0);
        assert!((base.cases - 100_000.0 * 3.0).abs() < 1e-6);
        let safe = season_outcome(&p, &g, &group(Service::SafelyManaged), &clean(), 0.0, 365.0);
        assert!((safe.relative_risk - 0.48).abs() < 1e-12);
        let mut gr = group(Service::Unimproved);
        gr.sanitation = Sanitation::Sewer;
        gr.handwashing = 1.0;
        let o = season_outcome(&p, &g, &gr, &clean(), 0.0, 365.0);
        assert!((o.relative_risk - 0.53 * 0.70).abs() < 1e-12);
        // Half the people filter: risk interpolates.
        let mut gf = group(Service::Unimproved);
        gf.filter = 0.5;
        let o = season_outcome(&p, &g, &gf, &clean(), 0.0, 365.0);
        assert!((o.relative_risk - 0.75).abs() < 1e-12);
    }

    #[test]
    fn flood_season_and_quality_cap() {
        let p = HealthParams::default();
        let g = Guidelines::default();
        let dry = season_outcome(&p, &g, &group(Service::Basic), &clean(), 0.0, 91.0);
        let wet = season_outcome(&p, &g, &group(Service::Basic), &clean(), 1.0, 91.0);
        assert!((wet.cases / dry.cases - 1.40).abs() < 1e-12);
        // Contaminated tap water downgrades a safely managed service.
        let dirty = Water {
            bacteria: 500.0,
            ..clean()
        };
        assert_eq!(
            effective_service(Service::SafelyManaged, &dirty, &g),
            Service::Unimproved
        );
        let arsenic = Water {
            arsenic: 40.0,
            ..clean()
        };
        assert_eq!(
            effective_service(Service::SafelyManaged, &arsenic, &g),
            Service::Basic
        );
        let bad = season_outcome(&p, &g, &group(Service::SafelyManaged), &dirty, 0.0, 91.0);
        let good = season_outcome(&p, &g, &group(Service::SafelyManaged), &clean(), 0.0, 91.0);
        assert!(bad.cases > 2.0 * good.cases);
        assert_eq!(microbial_class(0.5), MicrobialClass::Conforming);
        assert_eq!(microbial_class(50.0), MicrobialClass::Intermediate);
    }

    #[test]
    fn chronic_counter_counts_only_exceedances() {
        let mut c = ChronicCounter::default();
        c.add(1000.0, 12.0, 10.0, 91.25);
        c.add(1000.0, 8.0, 10.0, 91.25);
        assert!((c.person_years_above - 250.0).abs() < 1e-9);
    }
}
