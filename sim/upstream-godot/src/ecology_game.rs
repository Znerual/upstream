//! Ecological status of the rivers in the game (roadmap item 17, `docs/modules/ecology.md`).
//!
//! Every season the campaign scores every unit's reach with `upstream_sim::ecology` from the
//! season's simulation: the daily outflow against the natural reference run
//! (`Game::attach_natural_reference`), the residual flow of the diversions and the peaking of the
//! storage plants (`hydro.rs`), the water temperature and nutrients of the quality chain, the
//! barriers (plants and reservoir dams) with the fish passes the player built, and the
//! reconnected floodplain, the fine sediment above the reference, and the hydromorphological
//! survey of the package (fish region, barriers, impoundments, residual-flow and hydropeaking
//! reaches of the NGP 2021). The status of a reach is the one-out-all-out class of its elements
//! averaged over the last four seasons. The national figures count the player's units, weighted
//! by reach length.

use std::collections::VecDeque;
use std::path::Path;

use std::collections::BTreeMap;

use upstream_sim::ecology::{self, Class, ReachInput, ReachScore, Survey, Thresholds};

/// The national result of a season.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct EcologySeason {
    /// Share of the player's river length in each class (high to bad).
    pub class_share: [f64; 5],
    /// Share in good or better status, and the length-weighted mean class score (1 high to 0
    /// bad), which is the ecology index of the society crate.
    pub good_share: f64,
    pub mean_score: f64,
    /// Units of the player whose class improved and declined against the season before.
    pub improved: Vec<usize>,
    pub declined: Vec<usize>,
}

/// Ecology of a campaign.
#[derive(Clone, Debug)]
pub struct EcologyGame {
    pub thresholds: Thresholds,
    /// Seasonal scores of every unit (the last `thresholds.seasons`).
    seasons: Vec<VecDeque<ReachScore>>,
    /// Status of every unit (combined over the seasons) and its class.
    pub status: Vec<ReachScore>,
    pub classes: Vec<Option<Class>>,
    /// Fish passes built per unit (number of barriers they serve).
    pub fish_passes: Vec<usize>,
    /// Hydromorphological survey of every unit (NGP 2021 layers: fish river, fish region,
    /// barriers, impoundments, residual-flow and hydropeaking reaches) from the package
    /// (`landscape/ecology/reaches.csv` and `barriers.csv`); `None` for a unit without one.
    pub survey: Vec<Option<Survey>>,
    /// The season inputs of the last `thresholds.seasons` seasons of every unit, kept only when
    /// `keep_inputs` is set (the validation scores the water bodies with them).
    pub keep_inputs: bool,
    pub recent_inputs: Vec<VecDeque<ReachInput>>,
    /// Good share at the first scored season (the approval responds to the change).
    pub start_good_share: Option<f64>,
    /// Every season: (year + season / 4, national result).
    pub history: Vec<(f64, EcologySeason)>,
}

impl EcologyGame {
    /// Reads `regions/common/ecology.toml` and an optional `regions/<region>/ecology.toml`, and the
    /// barrier survey of the package (`landscape/ecology/barriers.csv`, optional); `None` without
    /// the common table.
    pub fn load(
        package_dir: &Path,
        regions_dir: &Path,
        region: &str,
        units: usize,
    ) -> Result<Option<Self>, String> {
        let read = |p: &Path| {
            if p.exists() {
                std::fs::read_to_string(p).map_err(|e| format!("{}: {e}", p.display()))
            } else {
                Ok(String::new())
            }
        };
        let common = read(&regions_dir.join("common/ecology.toml"))?;
        if common.trim().is_empty() {
            return Ok(None);
        }
        let local = read(&regions_dir.join(region).join("ecology.toml"))?;
        let mut eco = Self::new(Thresholds::from_layers(&[&common, &local])?, units);
        let reaches = read(&package_dir.join("landscape/ecology/reaches.csv"))?;
        let barriers = read(&package_dir.join("landscape/ecology/barriers.csv"))?;
        for (u, row) in parse_survey(&reaches, &barriers)? {
            if let Some(s) = eco.survey.get_mut(u) {
                *s = Some(row);
            }
        }
        Ok(Some(eco))
    }

    pub fn new(thresholds: Thresholds, units: usize) -> Self {
        Self {
            thresholds,
            seasons: vec![VecDeque::new(); units],
            status: vec![ReachScore::default(); units],
            classes: vec![None; units],
            fish_passes: vec![0; units],
            survey: vec![None; units],
            keep_inputs: false,
            recent_inputs: vec![VecDeque::new(); units],
            start_good_share: None,
            history: Vec::new(),
        }
    }

    /// Scores the season's inputs (one per unit), updates the status and returns the national
    /// result over the player's units (`own`), weighted by `length_km`.
    pub fn step(
        &mut self,
        t: f64,
        inputs: &[ReachInput],
        length_km: &[f64],
        own: &[bool],
    ) -> EcologySeason {
        let keep = self.thresholds.seasons.max(1);
        let before = self.classes.clone();
        for (u, input) in inputs.iter().enumerate().take(self.seasons.len()) {
            let s = ecology::score(input, &self.thresholds);
            let q = &mut self.seasons[u];
            q.push_back(s);
            while q.len() > keep {
                q.pop_front();
            }
            let list: Vec<ReachScore> = q.iter().cloned().collect();
            self.status[u] = ecology::combine(&list, &self.thresholds);
            self.classes[u] = Some(self.status[u].class());
            if self.keep_inputs {
                let r = &mut self.recent_inputs[u];
                r.push_back(input.clone());
                while r.len() > keep {
                    r.pop_front();
                }
            }
        }
        let mut out = EcologySeason::default();
        let mut total = 0.0;
        for (u, class) in self.classes.iter().enumerate() {
            let (Some(c), true) = (class, own.get(u).copied().unwrap_or(true)) else {
                continue;
            };
            let w = length_km.get(u).copied().unwrap_or(1.0).max(0.0);
            total += w;
            out.class_share[*c as usize] += w;
            out.mean_score += w * c.score();
            if let Some(Some(b)) = before.get(u) {
                if c < b {
                    out.improved.push(u);
                } else if c > b {
                    out.declined.push(u);
                }
            }
        }
        if total > 0.0 {
            for v in &mut out.class_share {
                *v /= total;
            }
            out.mean_score /= total;
        } else {
            out.mean_score = 0.5;
        }
        out.good_share = out.class_share[0] + out.class_share[1];
        // The status of the first full year is the reference of the approval.
        if self.start_good_share.is_none() && self.history.len() + 1 >= keep {
            self.start_good_share = Some(out.good_share);
        }
        self.history.push((t, out.clone()));
        out
    }
}

/// Rows of a CSV table with a header, as maps from the column name; `what` names the file in
/// errors.
fn csv_rows<'a>(text: &'a str, what: &str) -> Result<Vec<BTreeMap<&'a str, &'a str>>, String> {
    let mut lines = text.lines().filter(|l| !l.trim().is_empty());
    let Some(head) = lines.next() else {
        return Ok(Vec::new());
    };
    let names: Vec<&str> = head.split(',').map(str::trim).collect();
    lines
        .map(|l| {
            let f: Vec<&str> = l.split(',').map(str::trim).collect();
            if f.len() != names.len() {
                return Err(format!("{what}: bad line {l:?}"));
            }
            Ok(names.iter().copied().zip(f).collect())
        })
        .collect()
}

fn number(row: &BTreeMap<&str, &str>, key: &str, what: &str) -> Result<f64, String> {
    row.get(key)
        .and_then(|x| x.parse::<f64>().ok())
        .ok_or(format!("{what}: column {key} missing or not a number"))
}

/// The survey of every unit from `reaches.csv` (`unit,river_km,fish_km,fish_region,
/// impounded_km,residual_{good,moderate,poor,bad}_km,peaking_{good,moderate,poor}_km`, optionally
/// `morph_{1..5}_km,corridor_km,urban_km,arable_km,sinuosity_km,straight_km` and
/// `catchment_km,cropland_upstream_km,built_upstream_km`) and
/// `barriers.csv` (`unit,fish_region,impassable,passable`), as `pipeline/ecology_reaches.py`
/// writes them (the per-water-body tables of the validation have `wb` in place of `unit` and
/// are read by [`parse_rows`]).
pub fn parse_survey(reaches: &str, barriers: &str) -> Result<Vec<(usize, Survey)>, String> {
    let rows = parse_rows(reaches, barriers, "unit")?;
    rows.into_iter()
        .map(|(k, s)| {
            k.parse::<usize>()
                .map(|u| (u, s))
                .map_err(|_| format!("survey: bad unit {k:?}"))
        })
        .collect()
}

/// Survey rows keyed by the column `key` (`unit`, or `wb` for the water bodies).
pub fn parse_rows(
    reaches: &str,
    barriers: &str,
    key: &str,
) -> Result<BTreeMap<String, Survey>, String> {
    let mut out: BTreeMap<String, Survey> = BTreeMap::new();
    for r in csv_rows(reaches, "reaches")? {
        let w = "reaches";
        let id = r.get(key).ok_or(format!("{w}: no column {key}"))?;
        let s = out.entry((*id).to_string()).or_default();
        s.river_km = number(&r, "river_km", w)?;
        s.fish_km = number(&r, "fish_km", w)?;
        s.fish_region = number(&r, "fish_region", w)? as u16;
        s.impounded_km = number(&r, "impounded_km", w)?;
        for (i, c) in ["good", "moderate", "poor", "bad"].iter().enumerate() {
            s.residual_km[i] = number(&r, &format!("residual_{c}_km"), w)?;
        }
        for (i, c) in ["good", "moderate", "poor"].iter().enumerate() {
            s.peaking_km[i] = number(&r, &format!("peaking_{c}_km"), w)?;
        }
        // Morphology (optional columns of `ecology_reaches.py --morphology`).
        if r.contains_key("corridor_km") {
            for k in 0..5 {
                s.morph_km[k] = number(&r, &format!("morph_{}_km", k + 1), w)?;
            }
            s.corridor_km = number(&r, "corridor_km", w)?;
            s.urban_km = number(&r, "urban_km", w)?;
            s.arable_km = number(&r, "arable_km", w)?;
            s.sinuosity_km = number(&r, "sinuosity_km", w)?;
            s.straight_km = number(&r, "straight_km", w)?;
        }
        // Land cover of the catchment (optional columns of `--landcover`).
        if r.contains_key("catchment_km") {
            s.catchment_km = number(&r, "catchment_km", w)?;
            s.cropland_upstream_km = number(&r, "cropland_upstream_km", w)?;
            s.built_upstream_km = number(&r, "built_upstream_km", w)?;
        }
    }
    for r in csv_rows(barriers, "barriers")? {
        let w = "barriers";
        let id = r.get(key).ok_or(format!("{w}: no column {key}"))?;
        let s = out.entry((*id).to_string()).or_default();
        s.barriers.push((
            number(&r, "fish_region", w)? as u16,
            number(&r, "impassable", w)? as usize,
            number(&r, "passable", w)? as usize,
        ));
    }
    Ok(out)
}

upstream_sim::snapshot! { EcologyGame {
    saved {
        seasons: Vec<VecDeque<ReachScore>>,
        status: Vec<ReachScore>,
        classes: Vec<Option<Class>>,
        fish_passes: Vec<usize>,
        recent_inputs: Vec<VecDeque<ReachInput>>,
        start_good_share: Option<f64>,
        history: Vec<(f64, EcologySeason)>,
    }
    fixed { thresholds, survey, keep_inputs }
} }

#[cfg(test)]
mod tests {
    use super::*;

    fn thresholds() -> Thresholds {
        let text = include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../regions/common/ecology.toml"
        ));
        Thresholds::from_layers(&[text]).unwrap()
    }

    #[test]
    fn the_survey_parses() {
        let reaches = "unit,river_km,fish_km,fish_region,impounded_km,residual_good_km,\
                       residual_moderate_km,residual_poor_km,residual_bad_km,peaking_good_km,\
                       peaking_moderate_km,peaking_poor_km\n3,55.5,40,30,1.5,0,2,0,0,0,0,1\n";
        let barriers = "unit,fish_region,impassable,passable\n3,30,12,4\n3,0,5,0\n";
        let v = parse_survey(reaches, barriers).unwrap();
        assert_eq!(v.len(), 1);
        let (u, s) = &v[0];
        assert_eq!(*u, 3);
        assert_eq!(s.fish_region, 30);
        assert_eq!(s.residual_km, [0.0, 2.0, 0.0, 0.0]);
        assert_eq!(s.barriers, vec![(30, 12, 4), (0, 5, 0)]);
        assert_eq!(s.fish_barriers(), (12, 4));
        assert_eq!(s.corridor_km, 0.0, "the morphology columns are optional");
        let with_morph = "unit,river_km,fish_km,fish_region,impounded_km,residual_good_km,\
                          residual_moderate_km,residual_poor_km,residual_bad_km,peaking_good_km,\
                          peaking_moderate_km,peaking_poor_km,morph_1_km,morph_2_km,morph_3_km,\
                          morph_4_km,morph_5_km,corridor_km,urban_km,arable_km,sinuosity_km,\
                          straight_km,catchment_km,cropland_upstream_km,built_upstream_km\n\
                          3,55.5,40,30,1.5,0,2,0,0,0,0,1,10,5,0,2,0,50,5,10,40,8,50,20,3\n";
        let m = &parse_survey(with_morph, "").unwrap()[0].1;
        assert_eq!(m.morph_km, [10.0, 5.0, 0.0, 2.0, 0.0]);
        assert_eq!((m.corridor_km, m.urban_km, m.arable_km), (50.0, 5.0, 10.0));
        assert_eq!((m.sinuosity_km, m.straight_km), (40.0, 8.0));
        assert_eq!(
            (m.catchment_km, m.cropland_upstream_km, m.built_upstream_km),
            (50.0, 20.0, 3.0)
        );
        assert!(parse_survey("", "").unwrap().is_empty());
        assert!(parse_survey("unit,river_km\n1\n", "").is_err());
    }

    #[test]
    fn status_averages_the_year_and_counts_changes() {
        let mut e = EcologyGame::new(thresholds(), 2);
        let q = vec![10.0; 90];
        let natural = ReachInput {
            altered: q.clone(),
            natural: q.clone(),
            ..ReachInput::default()
        };
        let dry = ReachInput {
            altered: vec![1.0; 90],
            natural: q,
            ..ReachInput::default()
        };
        let r = e.step(
            2000.0,
            &[natural.clone(), natural.clone()],
            &[10.0, 30.0],
            &[true, true],
        );
        assert_eq!(r.good_share, 1.0);
        assert!(r.improved.is_empty() && r.declined.is_empty());
        // The second unit dries out: its yearly mean falls, its class declines.
        let mut declined = false;
        for k in 0..4 {
            let r = e.step(
                2000.25 + k as f64 / 4.0,
                &[natural.clone(), dry.clone()],
                &[10.0, 30.0],
                &[true, true],
            );
            declined |= r.declined == vec![1];
        }
        assert!(declined);
        let last = &e.history.last().unwrap().1;
        assert!((last.class_share[0] - 0.25).abs() < 1e-12, "{last:?}");
        assert!(last.mean_score < 0.5);
        // A foreign unit does not count.
        let r = e.step(
            2001.25,
            &[natural.clone(), dry],
            &[10.0, 30.0],
            &[true, false],
        );
        assert_eq!(r.good_share, 1.0);
        assert!(e.start_good_share.is_some());
    }
}
