//! Drinking-water treatment trains and distribution.
//!
//! A train is a list of stages. Each stage has a log10 removal for bacteria, viruses and
//! protozoa and a removal fraction for chemical contaminants. Performance drops in heavy
//! rain (high turbidity and flow) and during cyanobacterial blooms (filter clogging, higher
//! coagulant demand) through multipliers on the log removal: effective log removal =
//! log * (1 + (rain_factor - 1) * rain) * (1 + (bloom_factor - 1) * bloom), with `rain` and
//! `bloom` in 0..1. Chemical removal fractions combine multiplicatively over the stages:
//! remaining = prod (1 - f).
//!
//! Units: pathogens per 100 mL, chemicals in the units of [`super::aquifer::Guidelines`].
//!
//! Presets are literature-based typical values, not region data: they are inputs that a
//! region file may override. Sources and caveats:
//! - Coagulation, flocculation, sedimentation and rapid filtration: about 1.6 log
//!   Cryptosporidium (0.4 to 3.7) and 1.5 log Giardia (0 to 3.3) for coagulation-sedimentation
//!   (Health Canada enteric protozoa technical document); WHO-cited ranges for granular
//!   filtration 0.2 to 4.4 bacteria, 0.4 to 3.3 protozoa, 0.0 to 3.5 viruses (WHO 2011/2017
//!   Guidelines, chapter 7). The preset sits in the middle of these ranges.
//! - Heavy rain: coagulation-filtration falls to about 1.5 log against about 2.7 to 3.1 log
//!   in normal weather, UV from 2 to 6 log to 1.5 to 4 log (Norwegian QMRA table at
//!   PMC7930114 table 10; cited in docs/research/quality.md, search summary only), hence the rain factors
//!   0.5 for coagulation-filtration and 0.7 for UV.
//! - Chlorine is effective against bacteria and most viruses but weak against
//!   Cryptosporidium (CT-based, WHO 2017 chapter 7); membranes 3 to 6 log; reverse osmosis
//!   removes dissolved ions (nitrate, arsenic, fluoride, salts) with high rejection; ion
//!   exchange for nitrate, activated alumina for arsenic and fluoride, granular activated
//!   carbon for microcystin. The numbers for chemical removal are typical design values
//!   (assumed, not verified against primary sources).

/// Concentrations in raw or treated water.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Water {
    /// Bacteria (faecal indicator, E. coli or thermotolerant coliforms), per 100 mL.
    pub bacteria: f64,
    /// Viruses (reference pathogen), per 100 mL.
    pub virus: f64,
    /// Protozoa (Cryptosporidium or Giardia), per 100 mL.
    pub protozoa: f64,
    /// Nitrate, mg/L as NO3.
    pub nitrate_no3: f64,
    /// Arsenic, ug/L.
    pub arsenic: f64,
    /// Fluoride, mg/L.
    pub fluoride: f64,
    /// Dissolved solids, mg/L.
    pub tds: f64,
    /// Microcystin, ug/L.
    pub microcystin: f64,
}

/// Chemical removal fractions of a stage (0..1).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ChemicalRemoval {
    pub nitrate: f64,
    pub arsenic: f64,
    pub fluoride: f64,
    pub tds: f64,
    pub microcystin: f64,
}

/// Operating conditions of the day or season, both in 0..1.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Conditions {
    /// Heavy-rain intensity (0 dry weather, 1 extreme event), for example from the share of
    /// the season with runoff above a high percentile.
    pub heavy_rain: f64,
    /// Cyanobacterial bloom intensity in the source, for example the lake bloom risk.
    pub bloom: f64,
}

/// One treatment stage.
#[derive(Clone, Debug, PartialEq)]
pub struct Stage {
    pub name: String,
    pub log_bacteria: f64,
    pub log_virus: f64,
    pub log_protozoa: f64,
    pub chemical: ChemicalRemoval,
    /// Multiplier of the log removal at `heavy_rain = 1`.
    pub rain_factor: f64,
    /// Multiplier of the log removal and microcystin removal at `bloom = 1`.
    pub bloom_factor: f64,
    /// Cost, USD per m3 (input; typical 0.05 to 0.3 for conventional treatment, about 0.8 to
    /// 1 for reverse osmosis, docs/research/quality.md).
    pub cost_per_m3: f64,
}

impl Stage {
    fn base(name: &str, b: f64, v: f64, p: f64, cost: f64) -> Self {
        Self {
            name: name.to_string(),
            log_bacteria: b,
            log_virus: v,
            log_protozoa: p,
            chemical: ChemicalRemoval::default(),
            rain_factor: 1.0,
            bloom_factor: 1.0,
            cost_per_m3: cost,
        }
    }

    /// Coagulation, flocculation, sedimentation and rapid sand filtration.
    pub fn coagulation_filtration() -> Self {
        Self {
            rain_factor: 0.5,
            bloom_factor: 0.7,
            ..Self::base("coagulation-filtration", 2.0, 1.5, 2.5, 0.08)
        }
    }

    /// Slow sand filtration (over 4 log Cryptosporidium reported for well-run filters).
    pub fn slow_sand() -> Self {
        Self {
            rain_factor: 0.8,
            bloom_factor: 0.6,
            ..Self::base("slow-sand", 3.0, 2.0, 4.0, 0.05)
        }
    }

    /// Free chlorine disinfection: strong against bacteria, weak against protozoa. Loses
    /// efficiency with organic load from blooms.
    pub fn chlorination() -> Self {
        Self {
            bloom_factor: 0.8,
            ..Self::base("chlorination", 4.0, 3.0, 0.3, 0.02)
        }
    }

    /// UV disinfection (2 to 6 log, 1.5 to 4 log in excess rain).
    pub fn uv() -> Self {
        Self {
            rain_factor: 0.7,
            ..Self::base("uv", 4.0, 3.0, 4.0, 0.03)
        }
    }

    /// Ultrafiltration membrane (3 to 6 log).
    pub fn ultrafiltration() -> Self {
        Self {
            bloom_factor: 0.9,
            ..Self::base("ultrafiltration", 4.0, 2.0, 5.0, 0.15)
        }
    }

    /// Reverse osmosis: pathogens 5 log, ions 90 to 99 %.
    pub fn reverse_osmosis() -> Self {
        Self {
            chemical: ChemicalRemoval {
                nitrate: 0.90,
                arsenic: 0.95,
                fluoride: 0.95,
                tds: 0.97,
                microcystin: 0.99,
            },
            ..Self::base("reverse-osmosis", 5.0, 5.0, 5.0, 0.9)
        }
    }

    /// Anion exchange for nitrate.
    pub fn nitrate_ion_exchange() -> Self {
        Self {
            chemical: ChemicalRemoval {
                nitrate: 0.80,
                ..Default::default()
            },
            ..Self::base("nitrate-ion-exchange", 0.0, 0.0, 0.0, 0.25)
        }
    }

    /// Activated alumina for arsenic and fluoride.
    pub fn activated_alumina() -> Self {
        Self {
            chemical: ChemicalRemoval {
                arsenic: 0.90,
                fluoride: 0.90,
                ..Default::default()
            },
            ..Self::base("activated-alumina", 0.0, 0.0, 0.0, 0.2)
        }
    }

    /// Granular activated carbon for cyanotoxins and organics.
    pub fn activated_carbon() -> Self {
        Self {
            chemical: ChemicalRemoval {
                microcystin: 0.80,
                ..Default::default()
            },
            bloom_factor: 0.7,
            ..Self::base("activated-carbon", 0.0, 0.0, 0.0, 0.1)
        }
    }
}

/// An ordered treatment train.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TreatmentTrain {
    pub stages: Vec<Stage>,
}

fn mult(factor: f64, intensity: f64) -> f64 {
    (1.0 + (factor - 1.0) * intensity.clamp(0.0, 1.0)).max(0.0)
}

impl TreatmentTrain {
    pub fn new(stages: Vec<Stage>) -> Self {
        Self { stages }
    }

    /// Cost of the train, USD per m3.
    pub fn cost_per_m3(&self) -> f64 {
        self.stages.iter().map(|s| s.cost_per_m3).sum()
    }

    /// Total effective log removal (bacteria, virus, protozoa) under `cond`.
    pub fn effective_log(&self, cond: &Conditions) -> (f64, f64, f64) {
        let mut l = (0.0, 0.0, 0.0);
        for s in &self.stages {
            let m = mult(s.rain_factor, cond.heavy_rain) * mult(s.bloom_factor, cond.bloom);
            l.0 += s.log_bacteria * m;
            l.1 += s.log_virus * m;
            l.2 += s.log_protozoa * m;
        }
        l
    }

    /// Treats `raw` water under `cond`.
    pub fn treat(&self, raw: &Water, cond: &Conditions) -> Water {
        let (lb, lv, lp) = self.effective_log(cond);
        let mut keep = ChemicalRemoval {
            nitrate: 1.0,
            arsenic: 1.0,
            fluoride: 1.0,
            tds: 1.0,
            microcystin: 1.0,
        };
        for s in &self.stages {
            keep.nitrate *= 1.0 - s.chemical.nitrate.clamp(0.0, 1.0);
            keep.arsenic *= 1.0 - s.chemical.arsenic.clamp(0.0, 1.0);
            keep.fluoride *= 1.0 - s.chemical.fluoride.clamp(0.0, 1.0);
            keep.tds *= 1.0 - s.chemical.tds.clamp(0.0, 1.0);
            // Toxin removal also falls in blooms (cell breakthrough, higher load).
            let r = (s.chemical.microcystin * mult(s.bloom_factor, cond.bloom)).clamp(0.0, 1.0);
            keep.microcystin *= 1.0 - r;
        }
        Water {
            bacteria: raw.bacteria * 10f64.powf(-lb),
            virus: raw.virus * 10f64.powf(-lv),
            protozoa: raw.protozoa * 10f64.powf(-lp),
            nitrate_no3: raw.nitrate_no3 * keep.nitrate,
            arsenic: raw.arsenic * keep.arsenic,
            fluoride: raw.fluoride * keep.fluoride,
            tds: raw.tds * keep.tds,
            microcystin: raw.microcystin * keep.microcystin,
        }
    }
}

/// Distribution system: recontamination during intermittent supply.
///
/// The tap concentration of the pathogens is `(1 - s) c_treated + s c_source 10^(-ingress_log)`
/// with `s` the share of consumers served by intermittent supply with pressure loss and
/// `ingress_log` the log reduction between the source and the ingress water (soil and
/// sewer water entering leaking pipes, so a larger value means less contamination). Heuristic
/// after the intermittent-supply literature (Kumpel and Nelson 2013, Water Research 47, 5176, find
/// higher contamination in intermittent than in continuous supply); the parameters are inputs.
pub fn tap_water(
    treated: &Water,
    source: &Water,
    intermittent_share: f64,
    ingress_log: f64,
) -> Water {
    let s = intermittent_share.clamp(0.0, 1.0);
    let f = 10f64.powf(-ingress_log);
    Water {
        bacteria: (1.0 - s) * treated.bacteria + s * source.bacteria * f,
        virus: (1.0 - s) * treated.virus + s * source.virus * f,
        protozoa: (1.0 - s) * treated.protozoa + s * source.protozoa * f,
        ..*treated
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn raw() -> Water {
        Water {
            bacteria: 1000.0,
            virus: 10.0,
            protozoa: 1.0,
            nitrate_no3: 80.0,
            arsenic: 50.0,
            fluoride: 3.0,
            tds: 1500.0,
            microcystin: 2.0,
        }
    }

    #[test]
    fn log_removal_adds_over_stages() {
        let train = TreatmentTrain::new(vec![Stage::coagulation_filtration(), Stage::uv()]);
        let out = train.treat(&raw(), &Conditions::default());
        // 2 + 4 = 6 log for bacteria.
        assert!((out.bacteria - 1000.0 * 1e-6).abs() < 1e-12);
        assert!((train.cost_per_m3() - 0.11).abs() < 1e-12);
        // Chemicals untouched by a conventional train.
        assert_eq!(out.nitrate_no3, 80.0);
    }

    #[test]
    fn heavy_rain_and_bloom_reduce_performance() {
        let train = TreatmentTrain::new(vec![Stage::coagulation_filtration(), Stage::uv()]);
        let dry = train.effective_log(&Conditions::default());
        let wet = train.effective_log(&Conditions {
            heavy_rain: 1.0,
            bloom: 0.0,
        });
        let bloom = train.effective_log(&Conditions {
            heavy_rain: 0.0,
            bloom: 1.0,
        });
        assert!(wet.2 < dry.2 && bloom.2 < dry.2);
        // Coagulation-filtration protozoa: 2.5 log dry, 1.25 log in heavy rain.
        let cf = TreatmentTrain::new(vec![Stage::coagulation_filtration()]);
        assert!(
            (cf.effective_log(&Conditions {
                heavy_rain: 1.0,
                bloom: 0.0
            })
            .2 - 1.25)
                .abs()
                < 1e-12
        );
        // Treated concentration is higher in heavy rain.
        let a = train.treat(&raw(), &Conditions::default());
        let b = train.treat(
            &raw(),
            &Conditions {
                heavy_rain: 1.0,
                bloom: 0.0,
            },
        );
        assert!(b.protozoa > a.protozoa);
    }

    #[test]
    fn chemical_removal_needs_advanced_steps() {
        let ro = TreatmentTrain::new(vec![Stage::reverse_osmosis()]);
        let out = ro.treat(&raw(), &Conditions::default());
        assert!(out.nitrate_no3 < 50.0 && out.arsenic < 10.0 && out.fluoride < 1.5);
        let out_bloom = ro.treat(
            &raw(),
            &Conditions {
                heavy_rain: 0.0,
                bloom: 1.0,
            },
        );
        assert!(out_bloom.microcystin >= out.microcystin);
        // Removal fractions multiply: two stages of 80 % and 90 % leave 2 %.
        let two = TreatmentTrain::new(vec![
            Stage::nitrate_ion_exchange(),
            Stage::nitrate_ion_exchange(),
        ]);
        assert!((two.treat(&raw(), &Conditions::default()).nitrate_no3 - 80.0 * 0.04).abs() < 1e-9);
    }

    #[test]
    fn intermittent_supply_recontaminates() {
        let train =
            TreatmentTrain::new(vec![Stage::coagulation_filtration(), Stage::chlorination()]);
        let treated = train.treat(&raw(), &Conditions::default());
        let continuous = tap_water(&treated, &raw(), 0.0, 3.0);
        let intermittent = tap_water(&treated, &raw(), 1.0, 3.0);
        assert_eq!(continuous.bacteria, treated.bacteria);
        assert!(intermittent.bacteria > 100.0 * treated.bacteria);
    }
}
