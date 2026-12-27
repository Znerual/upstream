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
    pub worse: Sourced<f64>,
    pub keep_seasons: Sourced<u32>,
}

fn yes() -> bool {
    true
}

fn endless() -> f64 {
    f64::INFINITY
}

/// One way to tell a kind of news. Without conditions it fits every item of the kind.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Text {
    /// Sizes it fits: from (included) and below.
    #[serde(default)]
    pub from: f64,
    #[serde(default = "endless")]
    pub below: f64,
    /// Only for an event that goes on (true) or that is new (false).
    pub goes_on: Option<bool>,
    /// Weight in print instead of that of the kind.
    pub weight: Option<u32>,
    pub headline: String,
    pub deck: String,
    pub story: String,
}

impl Text {
    pub fn fits(&self, size: f64, goes_on: bool) -> bool {
        size >= self.from && size < self.below && self.goes_on.is_none_or(|g| g == goes_on)
    }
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
    /// Smallest size that the newspaper prints.
    #[serde(default)]
    pub print_from: f64,
    /// False: the item counts, but the story of another kind tells it.
    #[serde(default = "yes")]
    pub prints: bool,
    /// Seasons after which an event that goes on is printed again; 0: every season is an event of its own.
    #[serde(default)]
    pub repeat: u32,
    /// Sentences behind the story of a firm with a failed supplier or customer in the firm network; `{cause}` is its name.
    #[serde(default)]
    pub after_supplier: Option<String>,
    #[serde(default)]
    pub after_customer: Option<String>,
    pub text: Vec<Text>,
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
        || r.display.worse.value < 1.0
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
        let mut texts = k.text.iter().flat_map(|t| [&t.headline, &t.deck, &t.story]);
        // Every item finds a text: the conditions change only at these sizes.
        let sizes = k.text.iter().flat_map(|t| [t.from, t.below]);
        let mut sizes = sizes.filter(|x| x.is_finite()).chain([0.0]);
        let fits = |x: f64, g: bool| k.text.iter().any(|t| t.fits(x, g));
        if k.label.trim().is_empty()
            || texts.any(|t| t.trim().is_empty())
            || !sizes.all(|x| fits(x, false) && fits(x, true))
            || k.text
                .iter()
                .any(|t| !(1..=3).contains(&t.weight.unwrap_or(1)))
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
        &r.display.worse.source,
        &r.display.keep_seasons.source,
    ];
    if sources.iter().any(|s| s.trim().is_empty()) {
        return Err("news.toml: a value without a source".into());
    }
    Ok(())
}
