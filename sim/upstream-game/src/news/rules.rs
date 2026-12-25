//! Rules and texts of the simulated news: `regions/common/news.toml` ([`Rules`]) and `regions/<region>/news.toml`.

use serde::Deserialize;

use crate::economy2::rules::Sourced;

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Couplings {
    /// The news of the season move the confidence of the households.
    pub confidence: Sourced<bool>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AttentionRules {
    pub fast_half_life_days: Sourced<f64>,
    pub fast_weight: Sourced<f64>,
    pub slow_half_life_days: Sourced<f64>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EffectRules {
    pub confidence_on_news: Sourced<f64>,
    pub index_deviation: Sourced<f64>,
    pub normal_memory: Sourced<f64>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DisplayRules {
    pub front_page_items: Sourced<usize>,
    pub keep_seasons: Sourced<u32>,
}

/// A kind of news and its texts; see the comments of the table.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Kind {
    pub id: String,
    pub label: String,
    pub tone: f64,
    pub weight: u32,
    pub threshold: f64,
    pub full: f64,
    pub pause: u32,
    pub headline: String,
    pub deck: String,
    pub story: String,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rules {
    pub couplings: Couplings,
    pub attention: AttentionRules,
    pub effect: EffectRules,
    pub display: DisplayRules,
    pub kind: Vec<Kind>,
}

#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
struct CountryRules {
    enabled: bool,
}

/// The rules when both tables exist and the region enables the news.
pub fn parse(common: &str, region: &str) -> Result<Option<Rules>, String> {
    if common.trim().is_empty() || region.trim().is_empty() {
        return Ok(None);
    }
    let e = |e: toml::de::Error| format!("news.toml: {e}");
    let rules: Rules = toml::from_str(common).map_err(e)?;
    let country: CountryRules = toml::from_str(region).map_err(e)?;
    check(&rules)?;
    Ok(country.enabled.then_some(rules))
}

fn check(r: &Rules) -> Result<(), String> {
    let a = &r.attention;
    if a.fast_half_life_days.value <= 0.0
        || a.slow_half_life_days.value <= 0.0
        || !(0.0..=1.0).contains(&a.fast_weight.value)
        || r.effect.index_deviation.value <= 0.0
        || !(0.0..1.0).contains(&r.effect.normal_memory.value)
    {
        return Err("news.toml: bad value of attention or effect".into());
    }
    for id in super::KINDS {
        if r.kind.iter().filter(|k| k.id == id).count() != 1 {
            return Err(format!("news.toml: kind {id} is needed once"));
        }
    }
    for k in &r.kind {
        if !super::KINDS.contains(&k.id.as_str()) {
            return Err(format!("news.toml: unknown kind {}", k.id));
        }
        let texts = [&k.label, &k.headline, &k.deck, &k.story];
        if texts.iter().any(|t| t.trim().is_empty())
            || !(-1.0..=1.0).contains(&k.tone)
            || !(1..=3).contains(&k.weight)
            || k.full <= 0.0
        {
            return Err(format!("news.toml: bad kind {}", k.id));
        }
    }
    let sources = [
        &r.couplings.confidence.source,
        &a.fast_half_life_days.source,
        &a.fast_weight.source,
        &a.slow_half_life_days.source,
        &r.effect.confidence_on_news.source,
        &r.effect.index_deviation.source,
        &r.effect.normal_memory.source,
        &r.display.front_page_items.source,
        &r.display.keep_seasons.source,
    ];
    if sources.iter().any(|s| s.trim().is_empty()) {
        return Err("news.toml: a value without a source".into());
    }
    Ok(())
}
