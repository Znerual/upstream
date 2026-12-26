//! Firms: a balance sheet per named firm and per firm of a synthetic sample, failure, takeover and entry
//! (`docs/modules/economy.md`, section 6).
//!
//! The failure rule follows the model SIMA of the Oesterreichische Nationalbank (Puhr and Schneider 2021, "Have mitigating
//! measures helped prevent insolvencies in Austria amid the COVID-19 pandemic?", Monetary Policy and the Economy Q4/20-Q1/21): a
//! firm fails when its equity or its cash falls below a threshold, in percent of the balance sheet. The balance sheets start from
//! the quartiles of the annual accounts of the section; the ratios of a real firm are not known, so its balance sheet, its
//! profits and its failure are simulated and say nothing about the real firm.
//!
//! In a quarter, all in percent of the balance sheet:
//!
//! `profit = (margin + 100 c T d - B (r0 + dr) - e) / 4`, taxed when positive, with the contribution margin `c`, turnover `T`,
//! demand deviation `d`, bank debt `B`, interest `r0 + dr` and cost not covered by prices `e`; the margin moves around the distribution of the
//! section with a persistence per year. Equity and cash take the profit; above their target a share is paid out, below it owners
//! and banks restore a share.

use super::rules::{FirmRules, NameParts, SectionRules};
use super::tables::{NamedFirm, Ratios};
use crate::rng;

/// Quartiles to standard deviations of a normal distribution.
const QUARTILE: f64 = 0.674_489_75;

/// A standard normal number (Box and Muller 1958), limited to +-2.9 so that no draw leaves the range that quartiles support.
fn normal(seed: &mut u64) -> f64 {
    let (u, v) = (1.0 - rng::next_f64(seed), rng::next_f64(seed));
    ((-2.0 * u.ln()).sqrt() * (2.0 * std::f64::consts::PI * v).cos()).clamp(-2.9, 2.9)
}

/// Value of a distribution with the given quartiles (two half normals) at `z` standard deviations.
fn at(q: &[f64; 3], z: f64) -> f64 {
    let g = z / QUARTILE;
    q[1] + g * if g < 0.0 { q[1] - q[0] } else { q[2] - q[1] }
}

/// A group of firms: one section in one state.
#[derive(Clone, Debug)]
pub struct Group {
    pub section: char,
    pub state: usize,
    /// Cells of the group and the output of each, million EUR a year.
    pub cells: Vec<(usize, f64)>,
    ratios: Ratios,
    rules: SectionRules,
    /// Electricity cost, percent of the output.
    energy_share: f64,
}

/// Static data of the firm layer. Firms: first the named ones, then the sample group by group.
#[derive(Clone, Debug)]
pub struct Firms {
    pub groups: Vec<Group>,
    /// Group of every named firm; `None` for sections without balance-sheet data (they follow their cell and never fail).
    pub named_group: Vec<Option<usize>>,
    /// Share of a named firm in its cell and in its group.
    pub named_share: Vec<f64>,
    pub(super) named_weight: Vec<f64>,
    /// Value added of every named firm over that of the cells of its group: what the group loses when the firm closes as a
    /// whole.
    pub(super) named_value: Vec<f64>,
    /// Weight of a sample firm in its group.
    sample_weight: Vec<f64>,
    sample: usize,
}

/// Balance sheets and the state of the groups.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct FirmState {
    pub seed: u64,
    pub equity: Vec<f64>,
    pub cash: Vec<f64>,
    margin: Vec<f64>,
    target_equity: Vec<f64>,
    target_cash: Vec<f64>,
    debt: Vec<f64>,
    /// How often the place of a firm was taken by a successor; 0: the firm of the start.
    pub generation: Vec<u16>,
    /// Output of the groups lost to failures (negative) or won by entry, share.
    pub capacity: Vec<f64>,
    /// Number of firms of the groups over the start.
    pub count: Vec<f64>,
}

/// What a group sees in the quarter.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Conditions {
    /// Demand of the group against its trend, share.
    pub demand: f64,
    /// Interest rate against normal times, percentage points.
    pub interest: f64,
    /// Price of electricity against the reference, share (0.1: 10 % dearer).
    pub electricity: f64,
    /// Cost that the prices do not cover yet, percent of the output (`prices.rs`; it contains the electricity).
    pub squeeze: f64,
    /// Yearly GDP growth against its trend, percentage points.
    pub growth: f64,
}

/// A failed firm.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Failure {
    pub named: usize,
    /// Share of the cell it produced.
    pub share: f64,
    /// It was a successor with a generated name already.
    pub generation: u16,
}

/// Results of a quarter.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Quarter {
    /// Insolvencies of the quarter by group, share of the output of the group.
    pub failed_share: Vec<f64>,
    /// Insolvency rate of the sample by group, percent of the firms a year.
    pub rate: Vec<f64>,
    pub failures: Vec<Failure>,
}

impl Firms {
    /// `sectors` gives ratios and demography by section letter; sections without ratios have no firms. `cells[state * n +
    /// product]` is the output, `value` the value added likewise, `national[product]` its sum, `energy[product]` the
    /// electricity cost per output.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        products: &[String],
        cells: &[f64],
        value: &[f64],
        named: &[NamedFirm],
        ratios: &[(char, Ratios)],
        demography: &std::collections::BTreeMap<String, SectionRules>,
        energy: &[f64],
        rules: &FirmRules,
    ) -> Self {
        let n = products.len();
        let m = cells.len() / n;
        let mut groups = Vec::new();
        for (section, q) in ratios {
            let Some(r) = demography.get(&section.to_string()) else {
                continue;
            };
            for state in 0..m {
                let list: Vec<(usize, f64)> = (0..n)
                    .filter(|i| products[*i].starts_with(*section))
                    .map(|i| (state * n + i, cells[state * n + i]))
                    .filter(|c| c.1 > 0.0)
                    .collect();
                let total: f64 = list.iter().map(|c| c.1).sum();
                if total <= 0.0 {
                    continue;
                }
                let cost: f64 = list.iter().map(|(c, x)| x * energy[c % n]).sum();
                groups.push(Group {
                    section: *section,
                    state,
                    cells: list,
                    ratios: *q,
                    rules: *r,
                    energy_share: 100.0 * cost / total,
                });
            }
        }
        // Shares of the named firms in their cells, with both caps.
        let national = |i: usize| (0..m).map(|s| cells[s * n + i]).sum::<f64>();
        let mut named_share: Vec<f64> = named
            .iter()
            .map(|f| {
                let cell = cells[f.state * n + f.product];
                if cell > 0.0 {
                    (f.share * national(f.product) / cell).min(rules.named_share_cap.value)
                } else {
                    0.0
                }
            })
            .collect();
        let mut sums = vec![0.0; cells.len()];
        for (f, s) in named.iter().zip(&named_share) {
            sums[f.state * n + f.product] += s;
        }
        for (f, s) in named.iter().zip(&mut named_share) {
            let sum = sums[f.state * n + f.product];
            if sum > rules.named_total_cap.value {
                *s *= rules.named_total_cap.value / sum;
            }
        }
        let named_group: Vec<Option<usize>> = named
            .iter()
            .map(|f| {
                let cell = f.state * n + f.product;
                groups
                    .iter()
                    .position(|g: &Group| g.cells.iter().any(|c| c.0 == cell))
            })
            .collect();
        let total = |g: &Group| g.cells.iter().map(|c| c.1).sum::<f64>();
        let named_weight: Vec<f64> = named
            .iter()
            .zip(&named_group)
            .zip(&named_share)
            .map(|((f, g), s)| {
                g.map_or(0.0, |g| {
                    s * cells[f.state * n + f.product] / total(&groups[g])
                })
            })
            .collect();
        // The value added of a named firm over that of the cells of its group. The capacity of a group acts on the value
        // added of its cells, and the value added per output differs between them.
        let named_value: Vec<f64> = named
            .iter()
            .zip(&named_group)
            .zip(&named_share)
            .map(|((f, g), s)| {
                g.map_or(0.0, |g| {
                    let all: f64 = groups[g].cells.iter().map(|c| value[c.0]).sum();
                    s * value[f.state * n + f.product] / all.max(1e-12)
                })
            })
            .collect();
        let sample = rules.sample_per_group.value;
        let sample_weight = (0..groups.len())
            .map(|k| {
                let taken: f64 = named_group
                    .iter()
                    .zip(&named_weight)
                    .filter(|(g, _)| **g == Some(k))
                    .map(|(_, w)| w)
                    .sum();
                (1.0 - taken).max(0.0) / sample as f64
            })
            .collect();
        Self {
            groups,
            named_group,
            named_share,
            named_weight,
            named_value,
            sample_weight,
            sample,
        }
    }

    pub fn len(&self) -> usize {
        self.named_group.len() + self.groups.len() * self.sample
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    fn group_of(&self, firm: usize) -> Option<usize> {
        let named = self.named_group.len();
        if firm < named {
            self.named_group[firm]
        } else {
            Some((firm - named) / self.sample)
        }
    }

    fn weight(&self, firm: usize, group: usize) -> f64 {
        self.named_weight
            .get(firm)
            .copied()
            .unwrap_or(self.sample_weight[group])
    }

    /// Balance sheets of the start, drawn from the quartiles.
    pub fn start(&self, seed: u64, rules: &FirmRules) -> FirmState {
        let mut s = FirmState {
            seed,
            generation: vec![0; self.len()],
            capacity: vec![0.0; self.groups.len()],
            count: vec![1.0; self.groups.len()],
            ..FirmState::default()
        };
        let load = rules.quality_loadings.value;
        for f in 0..self.len() {
            let quality = normal(&mut s.seed);
            let mut z = [0.0; 4];
            for (z, w) in z.iter_mut().zip(load) {
                *z = w * quality + (1.0 - w * w).sqrt() * normal(&mut s.seed);
            }
            let (equity, cash, debt) = self.group_of(f).map_or((0.0, 0.0, 0.0), |g| {
                let q = &self.groups[g].ratios;
                if f < self.named_group.len() && rules.named_sound_start.value {
                    (z[0], z[1]) = (z[0].abs(), z[1].abs());
                }
                (
                    at(&q.equity, z[0]).clamp(-25.0, 95.0),
                    at(&q.cash, z[1]).max(0.0),
                    at(&q.bank_debt, z[2]).max(0.0),
                )
            });
            s.equity.push(equity);
            s.cash.push(cash);
            s.target_equity.push(equity);
            s.target_cash.push(cash);
            s.debt.push(debt);
            s.margin.push(z[3]);
        }
        s
    }

    /// One quarter. `named_may_fail` is false before the end of the record: no real firm fails in years that are known.
    pub fn step(
        &self,
        s: &mut FirmState,
        conditions: &[Conditions],
        named_may_fail: bool,
        rules: &FirmRules,
    ) -> Quarter {
        self.step_with(s, conditions, named_may_fail, rules, None)
    }

    /// [`Self::step`] with the fate of every failed named firm: `whole(firm, generation)` is true for one that closes as a
    /// whole and false for one that is continued (`chains.capacity_bound`). The group then loses all of the first and
    /// nothing of the second, in place of `1 - takeover_share` of both. `None`: the mean for all, as for the firms of the sample.
    pub fn step_with(
        &self,
        s: &mut FirmState,
        conditions: &[Conditions],
        named_may_fail: bool,
        rules: &FirmRules,
        whole: Option<&dyn Fn(usize, u16) -> bool>,
    ) -> Quarter {
        // Share of every group in failed named firms with a known fate, and of those that close as a whole.
        let mut known = vec![0.0; self.groups.len()];
        let mut closed = vec![0.0; self.groups.len()];
        let mut out = Quarter {
            failed_share: vec![0.0; self.groups.len()],
            rate: vec![0.0; self.groups.len()],
            failures: Vec::new(),
        };
        let mut margins = vec![(0.0, 0.0); self.groups.len()];
        let named = self.named_group.len();
        let keep = rules.margin_persistence_year.value.powf(0.25);
        let news = (1.0 - keep * keep).sqrt();
        let (low, high) = rules.contribution_margin_bounds.value;
        for f in 0..self.len() {
            let z = normal(&mut s.seed);
            s.margin[f] = keep * s.margin[f] + news * z;
            let Some(k) = self.group_of(f) else {
                continue;
            };
            let (g, c) = (&self.groups[k], &conditions[k]);
            let q = &g.ratios;
            let turnover = q.turnover[1];
            let contribution =
                (1.0 - q.material[1] / 100.0 - rules.flexible_labour_share.value).clamp(low, high);
            let margin = at(&q.operating_result, s.margin[f]);
            let energy = rules.energy_cost_kept.value * g.energy_share * turnover * c.electricity;
            let result =
                margin + 100.0 * contribution * turnover * c.demand - energy - c.squeeze * turnover;
            let interest = s.debt[f] * (rules.interest_on_bank_debt.value + c.interest / 100.0);
            let mut profit = (result - interest) / 4.0;
            if profit > 0.0 {
                profit *= 1.0 - rules.profit_tax.value;
            }
            for (v, target) in [
                (&mut s.equity[f], s.target_equity[f]),
                (&mut s.cash[f], s.target_cash[f]),
            ] {
                *v += profit;
                let share = if *v > target {
                    rules.payout_share.value
                } else {
                    g.rules.refill
                };
                *v -= share * (*v - target);
            }
            let w = self.weight(f, k);
            margins[k].0 += w * (result - q.operating_result[1]);
            margins[k].1 += w;
            let failed = s.cash[f] < rules.cash_threshold.value
                || s.equity[f] < rules.equity_threshold.value;
            if !failed {
                continue;
            }
            // The place goes to a successor with a sound balance sheet.
            s.equity[f] = s.target_equity[f].max(5.0);
            s.cash[f] = s.target_cash[f] + 3.0;
            s.margin[f] = 0.0;
            if f >= named {
                out.rate[k] += 400.0 / self.sample as f64;
            } else if !named_may_fail {
                continue;
            } else {
                out.failures.push(Failure {
                    named: f,
                    share: self.named_share[f],
                    generation: s.generation[f],
                });
                if let Some(whole) = whole {
                    known[k] += w;
                    if whole(f, s.generation[f]) {
                        closed[k] += self.named_value[f];
                    }
                }
            }
            s.generation[f] = s.generation[f].saturating_add(1);
            out.failed_share[k] += w;
        }
        for (k, g) in self.groups.iter().enumerate() {
            let lost = 1.0 - rules.takeover_share.value;
            // Failures and births of normal times are part of the trend; only the difference counts.
            let excess = out.failed_share[k] - known[k] - g.rules.insolvency_rate / 400.0;
            let margin = if margins[k].1 > 0.0 {
                margins[k].0 / margins[k].1
            } else {
                0.0
            };
            let births = (rules.entry_per_growth.value * conditions[k].growth
                + rules.entry_per_margin.value * margin)
                / 400.0;
            s.capacity[k] = (s.capacity[k] * (1.0 - rules.recovery_per_quarter.value)
                - (lost * excess + closed[k])
                + rules.entrant_size.value * births)
                .clamp(-0.5, 0.5);
            s.count[k] = (s.count[k]
                * (1.0 + births - out.rate[k] / 400.0 + g.rules.insolvency_rate / 400.0))
                .clamp(0.2, 5.0);
        }
        out
    }

    /// Birth rate of a group in the quarter, percent a year, for the report.
    pub fn birth_rate(&self, group: usize) -> f64 {
        self.groups[group].rules.birth_rate
    }

    pub fn normal_insolvency(&self, group: usize) -> f64 {
        self.groups[group].rules.insolvency_rate
    }

    /// Range of the sample firms of a group in the state's vectors.
    pub fn sample_range(&self, group: usize) -> std::ops::Range<usize> {
        let start = self.named_group.len() + group * self.sample;
        start..start + self.sample
    }
}

/// A generated firm name (fictional), from two syllables, a word for the business and the legal form of the region's table.
pub fn generated_name(seed: u64, section: &str, parts: &NameParts) -> String {
    let mut s = seed;
    let mut pick = |list: &[String]| -> String {
        let i = rng::next_u64(&mut s) as usize % list.len().max(1);
        list.get(i).cloned().unwrap_or_default()
    };
    let name = pick(&parts.first) + &pick(&parts.second);
    let word = parts.words.get(section).unwrap_or(&parts.other_word);
    [name.as_str(), word, &parts.legal_form].join(" ")
}
