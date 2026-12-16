//! The debrief of a run: what happened and why, in words, from the record of the run
//! (`upstream_game::modes::RunState`). Every line names the numbers it rests on; what the record
//! does not hold is not guessed.

use upstream_game::modes::{
    self, LogEntry, Mode, ModeTables, ObjectiveState, RunState, ScoreSample, Statistic,
};

use super::Campaign;

/// Seasons before the end that the cause chain looks at.
const LOOK_BACK: usize = 8;
/// Causes of the approval named in the chain, and the smallest sum of points worth naming.
const CAUSES: usize = 3;
const MIN_POINTS: f64 = 1.0;

fn season_name(code: &str) -> &'static str {
    match code {
        "MAM" => "spring",
        "JJA" => "summer",
        "SON" => "autumn",
        _ => "winter",
    }
}

/// "summer 2003".
pub fn when(code: &str, year: i32) -> String {
    format!("{} {year}", season_name(code))
}

/// Headline of the end of a run (empty while it goes on).
pub fn headline(run: &RunState) -> String {
    let Some(e) = &run.end else {
        return String::new();
    };
    let at = when(&e.season, e.year);
    match (e.lost.as_str(), run.setup.mode) {
        ("", Mode::Scenario) if e.won => "Scenario won".into(),
        ("", Mode::Scenario) => "Scenario over: an objective was missed".into(),
        ("", _) => format!("The campaign to {} is complete", run.setup.end_year),
        ("day_zero", _) => format!("Lost: Day Zero in the capital, {at}"),
        ("epidemic", _) => format!("Lost: an epidemic out of control, {at}"),
        ("election", _) => format!("Lost: voted out, {at}"),
        (_, _) => format!("Lost: unrest, {at}"),
    }
}

fn window(run: &RunState) -> &[ScoreSample] {
    &run.samples[run.samples.len().saturating_sub(LOOK_BACK)..]
}

/// The worst season of a quantity in the window.
fn worst(w: &[ScoreSample], value: impl Fn(&ScoreSample) -> f64) -> Option<(&ScoreSample, f64)> {
    w.iter()
        .map(|s| (s, value(s)))
        .min_by(|a, b| a.1.total_cmp(&b.1))
}

/// The approval: where it stood, what pulled it down, and the conditions behind it.
fn approval_chain(run: &RunState) -> Vec<String> {
    let w = window(run);
    let (Some(first), Some(last)) = (w.first(), w.last()) else {
        return Vec::new();
    };
    let mut out = vec![format!(
        "Approval went from {:.0} in {} to {:.0} in {}.",
        first.approval,
        when(&first.season, first.year),
        last.approval,
        when(&last.season, last.year)
    )];
    let pulls: Vec<String> = run
        .approval_balance(LOOK_BACK)
        .into_iter()
        .filter(|(label, p)| *p <= -MIN_POINTS && label != "drift back to the baseline")
        .take(CAUSES)
        .map(|(label, p)| format!("{label} ({p:.0} points)"))
        .collect();
    out.push(if pulls.is_empty() {
        "No single cause pulled it down by more than a point in the last two years.".into()
    } else {
        format!(
            "What pulled it down over the last two years: {}.",
            pulls.join(", ")
        )
    });
    if let Some((s, v)) = worst(w, |s| s.delivered_share).filter(|(_, v)| *v < 0.98) {
        out.push(format!(
            "Behind it: only {:.0} % of the water demand was delivered in {}.",
            100.0 * v,
            when(&s.season, s.year)
        ));
    }
    if let Some((s, v)) = worst(w, |s| -s.flood_damage_meur).filter(|(_, v)| *v < -1.0) {
        out.push(format!(
            "Behind it: floods did {:.0} million EUR of damage in {}.",
            -v,
            when(&s.season, s.year)
        ));
    }
    if last.debt_meur > 0.01 * last.gdp_meur_year {
        out.push(format!(
            "Behind it: the water fund owed {:.0} million EUR ({:.1} % of GDP).",
            last.debt_meur,
            100.0 * last.debt_meur / last.gdp_meur_year.max(1.0)
        ));
    }
    out
}

/// Why the run ended as it did, from the last event back to its causes.
pub fn cause_chain(run: &RunState, tables: &ModeTables) -> Vec<String> {
    let Some(e) = &run.end else {
        return Vec::new();
    };
    let w = window(run);
    let last_text = |part: &str| {
        run.log
            .iter()
            .rev()
            .find(|l| l.text.contains(part))
            .map(|l| l.text.clone())
    };
    match e.lost.as_str() {
        "election" => {
            let mut out: Vec<String> = last_text("Election lost").into_iter().collect();
            if w.last().is_some_and(|s| s.approval > 55.0) {
                out.push(
                    "Most voters approved of the government: the vote was lost against the odds. \
                     Every election keeps a risk, and it shrinks as approval rises."
                        .into(),
                );
            }
            out.extend(approval_chain(run));
            out
        }
        "unrest" => {
            let mut out = vec!["Approval stayed too low for too many seasons in a row.".into()];
            out.extend(approval_chain(run));
            out
        }
        "day_zero" => {
            let mut out =
                vec!["The capital's supply found no water and its reserve was empty.".into()];
            if let (Some(a), Some(b)) = (w.first(), w.last()) {
                out.push(format!(
                    "The reserve went from {:.1} Mm3 in {} to {:.1} Mm3 in {}.",
                    a.capital_reserve_m3 / 1.0e6,
                    when(&a.season, a.year),
                    b.capital_reserve_m3 / 1.0e6,
                    when(&b.season, b.year)
                ));
                let short = w.iter().filter(|s| s.capital_shortage > 0.01).count();
                out.push(format!(
                    "The capital lacked water in {short} of the last {} seasons; in the last one \
                     {:.0} % of its demand found none.",
                    w.len(),
                    100.0 * b.capital_shortage
                ));
            }
            out
        }
        "epidemic" => {
            let mut out = Vec::new();
            if let Some((s, v)) = worst(w, |s| -s.deaths_per_100k) {
                out.push(format!(
                    "Water-borne disease killed {:.0} of every 100,000 people in {}.",
                    -v,
                    when(&s.season, s.year)
                ));
            }
            if let Some((s, v)) = worst(w, |s| s.safe_share) {
                out.push(format!(
                    "Only {:.0} % of the people had safe drinking water in {}, {:.0} % were \
                     connected and supplied.",
                    100.0 * v,
                    when(&s.season, s.year),
                    100.0 * s.served_share
                ));
            }
            out.extend(
                run.log
                    .iter()
                    .rev()
                    .filter(|l| l.kind == "health")
                    .take(2)
                    .map(|l| l.text.clone()),
            );
            out
        }
        _ => e
            .objectives
            .iter()
            .filter(|o| !o.met)
            .map(|o| missed(run, tables, o))
            .collect(),
    }
}

/// A missed objective and the season that decided it, or the way from the start to the end.
fn missed(run: &RunState, tables: &ModeTables, state: &ObjectiveState) -> String {
    let text = format!("Missed: {}.", state.text);
    let Some(o) = tables
        .scenario(&run.setup.scenario)
        .and_then(|s| s.objective.iter().find(|o| o.id == state.id))
    else {
        return text;
    };
    let counted: Vec<(&ScoreSample, f64)> = run
        .samples
        .iter()
        .filter(|s| o.counts(s))
        .map(|s| (s, modes::value_of(o.quantity, s)))
        .collect();
    let (Some(first), Some(last)) = (counted.first(), counted.last()) else {
        return text;
    };
    let say = |v: f64| modes::target_text(o.quantity, v);
    if o.statistic == Statistic::End {
        return format!(
            "{text} It went from {} in {} to {} in {}.",
            say(first.1),
            when(&first.0.season, first.0.year),
            say(last.1),
            when(&last.0.season, last.0.year)
        );
    }
    let sign = if o.at_least { 1.0 } else { -1.0 };
    let Some((s, v)) = counted
        .iter()
        .min_by(|a, b| (sign * a.1).total_cmp(&(sign * b.1)))
    else {
        return text;
    };
    format!(
        "{text} The season that cost most was {}: {}.",
        when(&s.season, s.year),
        say(*v)
    )
}

/// The events of the run worth a line: world news of the first rank, the largest flood of a
/// season, every epidemic, election defeats and Day Zero warnings, at most `max`, in the order they happened.
pub fn key_events(run: &RunState, max: usize) -> Vec<LogEntry> {
    let mut rank: Vec<(f64, usize)> = run
        .log
        .iter()
        .enumerate()
        .map(|(i, l)| {
            let size = match l.kind.as_str() {
                "flood" => l.weight,
                "health" => 100.0 + 10.0 * l.weight,
                "day_zero" => 500.0,
                "world" => 20.0 * l.weight,
                // The turns of a collapse of the Atlantic circulation (sandbox only).
                "climate" => 900.0,
                _ if l.text.contains("lost") => 1000.0,
                _ if l.text.starts_with("Election") => 0.0,
                _ => 10.0,
            };
            (size, i)
        })
        .filter(|(size, _)| *size > 0.0)
        .collect();
    // A flood season hits many units: its largest flood stands for it.
    let all = rank.clone();
    rank.retain(|(size, i)| {
        let l = &run.log[*i];
        l.kind != "flood"
            || !all.iter().any(|(other, j)| {
                let m = &run.log[*j];
                m.kind == "flood"
                    && (m.year, &m.season) == (l.year, &l.season)
                    && (*other > *size || (*other == *size && j < i))
            })
    });
    rank.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
    rank.truncate(max);
    rank.sort_by_key(|r| r.1);
    rank.into_iter().map(|(_, i)| run.log[i].clone()).collect()
}

impl Campaign {
    /// Hidden violations in words, with the names of the neighbour and the treaty.
    pub fn violation_lines(&self) -> Vec<String> {
        let cfg = self.config();
        self.run()
            .state
            .violations
            .iter()
            .map(|v| {
                let n = cfg
                    .neighbour(&v.neighbour)
                    .map_or(v.neighbour.as_str(), |n| n.name.as_str());
                let t = cfg
                    .treaty(&v.treaty)
                    .map_or(v.treaty.as_str(), |t| t.name.as_str());
                let years = if v.first_year == v.last_year {
                    format!("in {}", v.first_year)
                } else {
                    format!("between {} and {}", v.first_year, v.last_year)
                };
                format!(
                    "{n} broke the treaty \"{t}\" in {} season{} {years}; nothing measured it.",
                    v.seasons,
                    if v.seasons == 1 { "" } else { "s" }
                )
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use upstream_game::modes::{RunEnd, RunSetup, Score};

    fn tables() -> ModeTables {
        ModeTables::from_strs(
            include_str!("../../../../regions/common/modes.toml"),
            include_str!("../../../../regions/austria/scenarios.toml"),
        )
        .unwrap()
    }

    #[test]
    fn a_missed_objective_names_its_worst_season() {
        let mut run = lost("");
        run.setup.scenario = "drought-2003".into();
        for s in &mut run.samples {
            s.year += 3;
        }
        run.samples[5].delivered_share = 0.6;
        let o = run.objectives(&tables(), "ybbs-greimpersdorf");
        run.end.as_mut().unwrap().objectives = o;
        let c = cause_chain(&run, &tables()).join(" ");
        assert!(
            c.contains("The season that cost most was summer 2004: 60"),
            "{c}"
        );
    }

    fn lost(reason: &str) -> RunState {
        let mut run = RunState::new(RunSetup::default());
        for i in 0..10 {
            run.samples.push(ScoreSample {
                in_opposition: false,
                year: 2000 + i / 4,
                season: ["MAM", "JJA", "SON", "DJF"][i as usize % 4].into(),
                approval: 60.0 - 3.0 * f64::from(i),
                delivered_share: if i == 7 { 0.6 } else { 1.0 },
                safe_share: 0.9,
                served_share: 0.8,
                deaths_per_100k: f64::from(i),
                gdp_meur_year: 1.0e5,
                capital_reserve_m3: 1.0e6 * f64::from(10 - i),
                capital_shortage: if i > 7 { 0.7 } else { 0.0 },
                approval_causes: vec![("farm shortage".into(), -2.0), ("economy".into(), 0.5)],
                ..ScoreSample::default()
            });
        }
        run.end = Some(RunEnd {
            year: 2002,
            season: "JJA".into(),
            lost: reason.into(),
            score: Score::default(),
            grade: String::new(),
            objectives: Vec::new(),
            won: false,
        });
        run
    }

    #[test]
    fn an_election_defeat_names_the_causes_of_the_approval() {
        let mut run = lost("election");
        run.log.push(LogEntry {
            year: 2002,
            season: "JJA".into(),
            kind: "politics".into(),
            text: "Election lost (approval 33, chance 18 percent).".into(),
            weight: 0.0,
        });
        let c = cause_chain(&run, &tables()).join(" ");
        assert!(c.starts_with("Election lost"), "{c}");
        assert!(c.contains("farm shortage (-16 points)"), "{c}");
        assert!(c.contains("60 % of the water demand"), "{c}");
        assert!(!c.contains("against the odds"), "{c}");
        assert_eq!(headline(&run), "Lost: voted out, summer 2002");
    }

    #[test]
    fn every_loss_has_a_chain_with_numbers() {
        for reason in ["day_zero", "epidemic", "unrest"] {
            let c = cause_chain(&lost(reason), &tables());
            assert!(c.len() >= 2, "{reason}: {c:?}");
            assert!(c.iter().any(|l| l.chars().any(|x| x.is_ascii_digit())));
        }
    }

    #[test]
    fn key_events_keep_the_largest_in_time_order() {
        let mut run = lost("");
        for (i, w) in [5.0, 900.0, 3.0, 400.0].into_iter().enumerate() {
            run.log.push(LogEntry {
                year: 1990 + i as i32,
                season: "JJA".into(),
                kind: "flood".into(),
                text: format!("flood {w}"),
                weight: w,
            });
        }
        let years: Vec<i32> = key_events(&run, 2).iter().map(|l| l.year).collect();
        assert_eq!(years, vec![1991, 1993]);
    }
}
