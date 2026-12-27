//! Player-facing texts of policy levels.
//!
//! The level of a numeric policy is a model quantity (a price ratio, a share of the mean flow,
//! a strictness from 0 to 1). The `[policy.display]` table of `policies.toml` says how the
//! player reads it: a number format ([`LevelFormat`]), a sentence with the placeholder
//! `{value}`, an optional sentence for the default level and optional named steps. Nothing
//! here changes a simulation result.

use crate::data::{Config, LevelFormat, PolicyDef};

/// Values of the country that some formats need.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextContext {
    /// Reference tariff, EUR per m3 (`society.toml`).
    pub tariff_ref_eur_m3: f64,
    /// Current GDP, million EUR per year.
    pub gdp_meur_year: f64,
}

impl TextContext {
    pub fn new(cfg: &Config, gdp_meur_year: f64) -> Self {
        Self {
            tariff_ref_eur_m3: cfg.country.country.tariff_ref_eur_m3,
            gdp_meur_year,
        }
    }
}

/// `x` with `decimals` decimals, never "-0".
fn number(x: f64, decimals: u32) -> String {
    let s = format!("{:.*}", decimals as usize, x);
    if s.starts_with('-') && s[1..].chars().all(|c| c == '0' || c == '.') {
        s[1..].to_string()
    } else {
        s
    }
}

/// Million EUR for a sentence: "170 million EUR", "4.5 million EUR", "1.2 billion EUR".
fn money(meur: f64) -> String {
    if meur.abs() >= 1000.0 {
        format!("{} billion EUR", number(meur / 1000.0, 1))
    } else if meur.abs() >= 10.0 {
        format!("{} million EUR", number(meur, 0))
    } else {
        format!("{} million EUR", number(meur, 1))
    }
}

/// The number of a level with its unit, e.g. "20 %" or "0.68 EUR".
pub fn level_value(def: &PolicyDef, level: f64, ctx: &TextContext) -> String {
    let d = &def.display;
    match d.format {
        Some(LevelFormat::Percent) | Some(LevelFormat::GdpShare) => {
            format!("{} %", number(100.0 * level, d.decimals))
        }
        Some(LevelFormat::EffectPercent) => {
            format!("{} %", number(100.0 * def.effect_scale * level, d.decimals))
        }
        Some(LevelFormat::TariffEur) => {
            format!("{} EUR", number(level * ctx.tariff_ref_eur_m3, d.decimals))
        }
        Some(LevelFormat::EurPerTonne) => {
            format!("{} EUR per tonne of CO2", number(level, d.decimals))
        }
        Some(LevelFormat::EurPerYear) => format!("{} EUR a year", number(level, d.decimals)),
        Some(LevelFormat::ReturnYears) => number(level, d.decimals),
        Some(LevelFormat::HaPerDayCap) => {
            format!(
                "{} ha",
                number(def.effect_scale * (1.0 - level), d.decimals)
            )
        }
        None => number(level, 2),
    }
}

/// Sentence of a level of a numeric policy for the player, e.g. "Strict: groundwater permits
/// cut by 48 %". Allocation policies (choices) return their explanation.
pub fn level_text(def: &PolicyDef, level: f64, ctx: &TextContext) -> String {
    let d = &def.display;
    if d.format.is_none() {
        return d.explain.clone();
    }
    let fill = |t: &str| {
        t.replace("{value}", &level_value(def, level, ctx))
            .replace("{money}", &money(level * ctx.gdp_meur_year))
    };
    if (level - def.default).abs() < 1e-9
        && let Some(off) = &d.off
    {
        return fill(off);
    }
    let text = fill(&d.text);
    match d.steps.iter().rev().find(|s| level >= s.from - 1e-9) {
        Some(step) => format!("{}: {}", step.name, lower_first(&text)),
        None => text,
    }
}

/// `text` with a lower-case first letter (after a step name).
fn lower_first(text: &str) -> String {
    let mut c = text.chars();
    match c.next() {
        Some(f) => f.to_lowercase().chain(c).collect(),
        None => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::test_config;

    fn ctx(cfg: &Config) -> TextContext {
        TextContext::new(cfg, 200_000.0)
    }

    #[test]
    fn every_shipped_policy_has_readable_levels() {
        let cfg = test_config();
        let c = ctx(&cfg);
        for p in cfg.policies.iter().filter(|p| p.display.format.is_some()) {
            for level in [p.min, p.default, 0.5 * (p.min + p.max), p.max] {
                let t = level_text(p, level, &c);
                assert!(!t.is_empty() && !t.contains('{'), "{}: {t}", p.id);
            }
        }
    }

    #[test]
    fn tariff_is_shown_in_euro_per_cubic_metre() {
        let cfg = test_config();
        let p = cfg.policy("tariff").unwrap();
        let reference = cfg.country.country.tariff_ref_eur_m3;
        let v = level_value(p, 2.0, &ctx(&cfg));
        assert_eq!(v, format!("{:.2} EUR", 2.0 * reference));
        assert!(level_text(p, 2.0, &ctx(&cfg)).contains(&v));
    }

    #[test]
    fn strictness_shows_the_cut_and_the_step() {
        let cfg = test_config();
        let p = cfg.policy("pumping_quota").unwrap();
        // Full strictness cuts the permits by effect_scale.
        let cut = format!("{} %", number(100.0 * p.effect_scale, 0));
        let t = level_text(p, 1.0, &ctx(&cfg));
        assert!(t.contains(&cut), "{t}");
        assert!(t.starts_with(&p.display.steps.last().unwrap().name), "{t}");
        // The default level reads as "no law".
        assert_eq!(
            level_text(p, p.default, &ctx(&cfg)),
            *p.display.off.as_ref().unwrap()
        );
    }

    #[test]
    fn gdp_share_names_the_money() {
        let cfg = test_config();
        let p = cfg.policy("water_tax").unwrap();
        let t = level_text(p, 0.001, &TextContext::new(&cfg, 200_000.0));
        assert!(t.contains("0.10 %") && t.contains("200 million EUR"), "{t}");
    }

    #[test]
    fn numbers_never_read_minus_zero() {
        assert_eq!(number(-0.001, 2), "0.00");
        assert_eq!(number(-1.5, 1), "-1.5");
        assert_eq!(money(4.26), "4.3 million EUR");
        assert_eq!(money(2500.0), "2.5 billion EUR");
    }
}
