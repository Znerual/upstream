//! Freight between the nodes, from published statistics (`upstream-cli transport build`; `docs/research/transport.md`, sections 9 and 10).
//!
//! - **Road at home**: tonnes loaded and unloaded by region and group of goods. The tonnes between two nodes fall with `exp(-km / b)`; the
//!   doubly constrained gravity model of Wilson (1971, "A family of spatial interaction models", Environment and Planning 3) by iterative
//!   proportional fitting. `b` of every group is the tried value that comes closest to the shares of the trips above 50 and 150 km.
//! - **Over the border by road**: tonnes by state and by partner country; `b` from the tonne-kilometres at home.
//! - **Transit by road**: trade between two countries times the share of its routes through the country, scaled to published pairs
//!   and sums.
//! - **Railway**: at home and over the border alike, with the tonnes of the heavy industry of the states; transit as published by country pair.
//! - **Waterway**: published totals by direction, spread over the ports.
//!
//! The distances are those of the routes with a small random term and without the extra costs of single links.
//! Transit flows are divided by the share of the routes through the country: they are the whole trade of the pair on the mode.

use std::collections::BTreeMap;

use serde::Deserialize;
use upstream_sim::storm_field::normal_cdf;

use super::super::csv::Csv;
use super::super::rules::Status;
use super::graph::{Flow, Graph, Layer};
use super::rules::TransportRules;

/// `regions/<country>/transport.toml`. Lists that only the Python step reads are kept as plain values.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    pub country: String,
    pub year: i32,
    pub nodes: NodeList,
    #[serde(default)]
    pub rail_places: BTreeMap<String, [f64; 2]>,
    pub abroad: BTreeMap<String, (f64, f64, String)>,
    /// Names of the nodes for the player; read by the pipeline.
    pub names: BTreeMap<String, String>,
    pub links: LinkList,
    pub tolls: Tolls,
    pub bans: Bans,
    pub extra_cost: ExtraCost,
    pub protection: Protection,
    pub road_trade: RoadTrade,
    pub partners: Partners,
    pub road_transit: RoadTransit,
    pub rail: Rail,
    pub water: Water,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NodeList {
    pub status: Status,
    pub source: String,
    /// Id, longitude, latitude, state, region of the statistics, share of the freight of the region.
    pub value: Vec<(String, f64, f64, u32, String, f64)>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LinkList {
    pub junctions: Vec<String>,
    pub road: Vec<String>,
    pub rail: Vec<String>,
    pub road_abroad: Vec<String>,
    pub rail_abroad: Vec<String>,
    pub water: Vec<(String, String, f64, bool)>,
    #[serde(default)]
    pub water_places: BTreeMap<String, Vec<[f64; 2]>>,
    pub slow_abroad: Vec<String>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tolls {
    pub status: Status,
    pub source: String,
    pub motorway_eur_km: f64,
    pub higher_eur_km: f64,
    pub higher: Vec<String>,
    /// EUR for the section and km of motorway that it replaces.
    pub special: BTreeMap<String, [f64; 2]>,
    pub abroad_eur_km: BTreeMap<String, f64>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bans {
    pub status: Status,
    pub source: String,
    pub closed: Vec<String>,
    pub no_through: Vec<String>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExtraCost {
    pub status: Status,
    pub source: String,
    pub value: BTreeMap<String, f64>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Protection {
    pub status: Status,
    pub source: String,
    pub main_rail: Vec<String>,
    pub avalanche_motorways: Vec<String>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RoadTrade {
    pub status: Status,
    pub source: String,
    pub inbound_total: f64,
    pub outbound_total: f64,
    pub inbound_states: Vec<f64>,
    pub outbound_states: Vec<f64>,
    pub inbound: BTreeMap<String, f64>,
    pub outbound: BTreeMap<String, f64>,
    pub national_total: f64,
    pub national_total_residents: f64,
    pub tkm_million: f64,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Partners {
    pub status: Status,
    pub source: String,
    pub value: BTreeMap<String, BTreeMap<String, f64>>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RoadTransit {
    pub status: Status,
    pub source: String,
    pub total: f64,
    pub pairs: Vec<(String, String, f64)>,
    pub least_share: f64,
    pub groups: Vec<TransitGroup>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TransitGroup {
    pub from: Vec<String>,
    pub to: Vec<String>,
    pub kt: f64,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rail {
    pub status: Status,
    pub source: String,
    pub national_total: f64,
    pub national_mean_km: f64,
    pub inbound_total: f64,
    pub outbound_total: f64,
    pub transit_total: f64,
    /// Code of the state whose share is known.
    pub known_state: u32,
    pub known_inbound: f64,
    pub known_outbound: f64,
    pub border_decay_km: f64,
    pub without: Vec<String>,
    pub aliases: BTreeMap<String, String>,
    pub products: BTreeMap<String, u8>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Water {
    pub status: Status,
    pub source: String,
    pub inbound_east: f64,
    pub inbound_west: f64,
    pub outbound_east: f64,
    pub outbound_west: f64,
    pub transit: f64,
    pub national: f64,
    pub east: String,
    pub west: String,
    pub ports: BTreeMap<String, f64>,
}

impl Settings {
    pub fn parse(text: &str) -> Result<Self, String> {
        toml::from_str(text).map_err(|e| format!("transport.toml of the region: {e}"))
    }

    /// Links of the package (`links.csv`): the measured paths with toll, access and protection.
    pub fn links(&self, measured: &str, rules: &TransportRules) -> Result<String, String> {
        let t = Csv::parse("links.csv", measured)?;
        let text = |c: &str| t.column(c);
        let (id, mode, from, to) = (text("link")?, text("mode")?, text("from")?, text("to")?);
        let [km, hours, climb, motorway, tunnel, top, abroad] = [
            "km",
            "hours",
            "climb_m",
            "motorway_km",
            "tunnel_km",
            "top_m",
            "abroad",
        ]
        .map(|c| t.numbers(c));
        let (km, hours, climb, motorway, tunnel, top, abroad) =
            (km?, hours?, climb?, motorway?, tunnel?, top?, abroad?);
        let known: Vec<&str> = (0..t.len()).map(|r| t.text(r, id)).collect();
        let named = self
            .bans
            .closed
            .iter()
            .chain(&self.bans.no_through)
            .chain(self.extra_cost.value.keys())
            .chain(self.tolls.special.keys())
            .chain(&self.tolls.higher)
            .chain(&self.protection.main_rail)
            .chain(&self.protection.avalanche_motorways);
        for name in named {
            if !known.contains(&name.as_str()) {
                return Err(format!("transport.toml of the region: unknown link {name}"));
            }
        }
        let has = |list: &[String], id: &str| list.iter().any(|x| x == id);
        let mut out = String::from(
            "link,mode,from,to,km,hours,toll_eur,climb_m,extra_eur_t,abroad,access,protection_years,avalanche,tunnel_km,top_m\n",
        );
        for r in 0..t.len() {
            let (id, mode) = (known[r], t.text(r, mode));
            let (a, b) = (t.text(r, from), t.text(r, to));
            let (road, foreign) = (mode == "road", abroad[r] > 0.0);
            let other = km[r] - motorway[r];
            let hours = if road
                && foreign
                && has(
                    &self.links.slow_abroad,
                    id.split_once(':').map_or("", |x| x.1),
                ) {
                km[r] / rules.routes.other_kmh.value
            } else if road && !foreign {
                hours[r].max(
                    motorway[r] / rules.routes.motorway_kmh.value
                        + other / rules.routes.other_kmh.value,
                )
            } else {
                hours[r]
            };
            let toll = if !road {
                0.0
            } else if foreign {
                let rates: Vec<f64> = [a, b]
                    .iter()
                    .filter_map(|n| self.abroad.get(*n))
                    .map(|n| {
                        self.tolls
                            .abroad_eur_km
                            .get(&n.2)
                            .copied()
                            .ok_or(format!("transport.toml of the region: no toll of {}", n.2))
                    })
                    .collect::<Result<_, String>>()?;
                km[r] * rates.iter().sum::<f64>() / rates.len().max(1) as f64
            } else {
                let [fixed, replaced] = self.tolls.special.get(id).copied().unwrap_or_default();
                let rate = if has(&self.tolls.higher, id) {
                    self.tolls.higher_eur_km
                } else {
                    self.tolls.motorway_eur_km
                };
                fixed + rate * (motorway[r] - replaced).max(0.0)
            };
            let access = if has(&self.bans.closed, id) {
                "none"
            } else if has(&self.bans.no_through, id) {
                "no_transit"
            } else {
                "all"
            };
            let is_motorway = road && motorway[r] > rules.protection.motorway_share.value * km[r];
            let years = match mode {
                "water" => rules.protection.water_years.value,
                _ if is_motorway || has(&self.protection.main_rail, id) => {
                    rules.protection.main_years.value
                }
                _ => rules.protection.other_years.value,
            };
            let avalanche = mode != "water"
                && !foreign
                && (!is_motorway || has(&self.protection.avalanche_motorways, id));
            let extra = self.extra_cost.value.get(id).copied().unwrap_or(0.0);
            out += &format!(
                "{id},{mode},{a},{b},{},{hours:.4},{toll:.4},{},{extra},{},{access},{years},{},{},{}\n",
                km[r],
                climb[r],
                u8::from(foreign),
                u8::from(avalanche),
                tunnel[r],
                top[r]
            );
        }
        Ok(out)
    }
}

/// The converted statistics (`pipeline/transport_tables.py`) and the output of the states by product.
#[derive(Clone, Debug)]
pub struct Statistics {
    /// Region, group, tonnes loaded and unloaded, thousand t.
    pub road_regions: Vec<(String, u8, f64, f64)>,
    /// Group, all tonnes, below 50 km, from 150 km.
    pub road_distance: Vec<(u8, f64, f64, f64)>,
    pub rail_groups: Vec<(u8, f64)>,
    /// Country, tonnes from there and to there.
    pub rail_partners: Vec<(String, f64, f64)>,
    pub rail_transit: Vec<(String, String, f64)>,
    pub trade: Vec<(String, String, f64)>,
    /// State, product, output.
    pub output: Vec<(u32, String, f64)>,
}

impl Statistics {
    /// Reads the inputs; `read` gives a file by name, `cells` is `economy/cells.csv` of the package.
    pub fn parse(
        read: impl Fn(&str) -> Result<String, String>,
        cells: &str,
    ) -> Result<Self, String> {
        let table = |name: &str| Csv::parse(name, &read(name)?);
        let rows = |t: &Csv| 0..t.len();
        let t = table("road_regions.csv")?;
        let (region, g, l, u) = (
            t.column("region")?,
            t.numbers("group")?,
            t.numbers("loaded_kt")?,
            t.numbers("unloaded_kt")?,
        );
        let road_regions = rows(&t)
            .map(|r| (t.text(r, region).to_string(), g[r] as u8, l[r], u[r]))
            .collect();
        let t = table("road_distance.csv")?;
        let (g, a, b, c) = (
            t.numbers("group")?,
            t.numbers("total_kt")?,
            t.numbers("below_50_kt")?,
            t.numbers("from_150_kt")?,
        );
        let road_distance = rows(&t).map(|r| (g[r] as u8, a[r], b[r], c[r])).collect();
        let t = table("rail_groups.csv")?;
        let (g, v) = (t.numbers("group")?, t.numbers("kt")?);
        let rail_groups = rows(&t).map(|r| (g[r] as u8, v[r])).collect();
        let t = table("rail_partners.csv")?;
        let (p, a, b) = (
            t.column("country")?,
            t.numbers("inbound_kt")?,
            t.numbers("outbound_kt")?,
        );
        let rail_partners = rows(&t)
            .map(|r| (t.text(r, p).to_string(), a[r], b[r]))
            .collect();
        let pairs = |name: &str| -> Result<Vec<(String, String, f64)>, String> {
            let t = table(name)?;
            let (a, b, v) = (t.column("from")?, t.column("to")?, t.numbers("kt")?);
            Ok(rows(&t)
                .map(|r| (t.text(r, a).to_string(), t.text(r, b).to_string(), v[r]))
                .collect())
        };
        let t = Csv::parse("cells.csv", cells)?;
        let (s, p, v) = (
            t.numbers("state")?,
            t.column("product")?,
            t.numbers("output_meur")?,
        );
        let output = rows(&t)
            .map(|r| (s[r] as u32, t.text(r, p).to_string(), v[r]))
            .collect();
        Ok(Self {
            road_regions,
            road_distance,
            rail_groups,
            rail_partners,
            rail_transit: pairs("rail_transit.csv")?,
            trade: pairs("trade.csv")?,
            output,
        })
    }
}

/// Square matrix, row by row.
#[derive(Clone, Debug, PartialEq)]
struct Matrix {
    n: usize,
    v: Vec<f64>,
}

impl Matrix {
    fn zero(n: usize) -> Self {
        Self {
            n,
            v: vec![0.0; n * n],
        }
    }
}

/// Iterative proportional fitting (Deming and Stephan 1940) of `m` (rows by columns) to the sums of rows and columns; the columns are first
/// scaled to the total of the rows. The last step fits the columns.
fn fit(m: &mut [f64], rows: &[f64], columns: &[f64]) {
    let (total, wanted) = (rows.iter().sum::<f64>(), columns.iter().sum::<f64>());
    let w = columns.len();
    for _ in 0..200 {
        for (r, line) in rows.iter().zip(m.chunks_mut(w)) {
            let s: f64 = line.iter().sum();
            line.iter_mut().for_each(|x| *x *= r / s.max(1e-12));
        }
        for (c, target) in columns.iter().enumerate() {
            let s: f64 = m.iter().skip(c).step_by(w).sum();
            let f = target * total / wanted / s.max(1e-12);
            m.iter_mut().skip(c).step_by(w).for_each(|x| *x *= f);
        }
    }
}

/// The value of `tried` with the least error, the error and what `run` gave with it.
fn best<T>(tried: &[f64], mut run: impl FnMut(f64) -> (f64, T)) -> Result<(f64, f64, T), String> {
    let mut out: Option<(f64, f64, T)> = None;
    for b in tried {
        let (error, x) = run(*b);
        if out.as_ref().is_none_or(|o| error < o.1) {
            out = Some((*b, error, x));
        }
    }
    out.ok_or("transport.toml: no distance to try".into())
}

/// What the model found, for the log and the tests.
#[derive(Clone, Debug, Default)]
pub struct Fit {
    /// Group, `b` in km, share of the tonnes above 50 and 150 km in the statistics and in the model.
    pub road_groups: Vec<(u8, f64, [f64; 2], [f64; 2])>,
    /// `b` of the road trade over the border and its tonne-kilometres at home, million.
    pub border: (f64, f64),
    /// `b` of the railway at home and its mean distance, km.
    pub rail: (f64, f64),
    /// Share of the published railway transit with known countries.
    pub rail_transit_known: f64,
    /// Thousand t in flows below the least one, left out.
    pub dropped_kt: f64,
    /// Tonnes by road at home between the states (`[from * m + to]`, thousand t), trips within a node included, by group.
    pub states: Vec<(u8, Vec<f64>)>,
}

struct Builder<'a> {
    graph: &'a Graph,
    rules: &'a TransportRules,
    cfg: &'a Settings,
    /// Nodes with freight, their states and the shares of their regions.
    home: Vec<usize>,
    states: Vec<u32>,
    codes: Vec<u32>,
    /// Country, node abroad, share.
    entry: Vec<(String, usize, f64)>,
}

impl Builder<'_> {
    /// Distances between the nodes with freight; `inside` within a node.
    fn between(&self, km: &[f64], inside: f64) -> Vec<f64> {
        let n = self.graph.nodes.len();
        let mut d = Vec::with_capacity(self.home.len().pow(2));
        for a in &self.home {
            for b in &self.home {
                d.push(if a == b { inside } else { km[a * n + b] });
            }
        }
        d
    }

    /// Whole-country matrix of a matrix between the nodes with freight, without the diagonal.
    fn spread(&self, m: &[f64], scale: f64) -> Matrix {
        let h = self.home.len();
        let mut out = Matrix::zero(self.graph.nodes.len());
        for i in 0..h {
            for j in (0..h).filter(|j| *j != i) {
                out.v[self.home[i] * out.n + self.home[j]] = m[i * h + j] * scale;
            }
        }
        out
    }

    /// A matrix between the nodes with freight added up over their states, diagonal included.
    fn by_state(&self, m: &[f64], scale: f64) -> Vec<f64> {
        let (h, w) = (self.home.len(), self.codes.len());
        let state: Vec<usize> = self
            .states
            .iter()
            .map(|s| self.codes.iter().position(|c| c == s).unwrap_or(0))
            .collect();
        let mut out = vec![0.0; w * w];
        for (k, x) in m.iter().enumerate() {
            out[state[k / h] * w + state[k % h]] += x * scale;
        }
        out
    }

    /// Tonnes at home by group.
    fn road_home(
        &self,
        s: &Statistics,
        km: &[f64],
        fits: &mut Fit,
    ) -> Result<Vec<(u8, Matrix)>, String> {
        let f = &self.rules.freight;
        let d = self.between(km, f.inside_km.value[0]);
        let h = self.home.len();
        // Share of the trips of a pair above a distance: they spread around the distance of the nodes.
        let above = |limit: f64| -> Vec<f64> {
            d.iter()
                .enumerate()
                .map(|(k, x)| {
                    if k % (h + 1) == 0 {
                        0.0
                    } else {
                        normal_cdf((x.max(1.0) / limit).ln() / f.distance_spread.value)
                    }
                })
                .collect()
        };
        let far = [above(50.0), above(150.0)];
        let scale =
            self.cfg.road_trade.national_total / self.cfg.road_trade.national_total_residents;
        let mut out = Vec::new();
        for (group, total, below, from_150) in &s.road_distance {
            let margin = |unloaded: bool| -> Vec<f64> {
                self.home
                    .iter()
                    .map(|n| {
                        let (_, _, _, _, region, share) = &self.cfg.nodes.value[*n];
                        1e-6 + share
                            * s.road_regions
                                .iter()
                                .filter(|r| r.0 == *region && r.1 == *group)
                                .map(|r| if unloaded { r.3 } else { r.2 })
                                .sum::<f64>()
                    })
                    .collect()
            };
            let (loaded, unloaded) = (margin(false), margin(true));
            if *total <= 0.0 {
                continue;
            }
            let record = [1.0 - below / total, from_150 / total];
            let (b, _, (m, model)) = best(&f.road_decay_km.value, |b| {
                let mut m: Vec<f64> = d.iter().map(|x| (-x / b).exp()).collect();
                fit(&mut m, &loaded, &unloaded);
                let sum: f64 = m.iter().sum();
                let share =
                    [0, 1].map(|k| m.iter().zip(&far[k]).map(|(x, y)| x * y).sum::<f64>() / sum);
                let error = (0..2).map(|k| (share[k] - record[k]).powi(2)).sum();
                (error, (m, share))
            })?;
            fits.road_groups.push((*group, b, record, model));
            let sum: f64 = m.iter().sum();
            fits.states
                .push((*group, self.by_state(&m, total / sum * scale)));
            out.push((*group, self.spread(&m, total / sum * scale)));
        }
        Ok(out)
    }

    /// Trade over the border from the tonnes by state and by country; `weight` of the nodes within their state. Rows are the nodes at
    /// home, columns the nodes abroad.
    fn border(
        &self,
        states: &[f64],
        partners: &BTreeMap<String, f64>,
        km: &[f64],
        b: f64,
        weight: &[f64],
    ) -> Matrix {
        let n = self.graph.nodes.len();
        let entry: Vec<&(String, usize, f64)> = self
            .entry
            .iter()
            .filter(|e| partners.contains_key(&e.0))
            .collect();
        let w = entry.len();
        let mut m = Vec::with_capacity(self.home.len() * w);
        for (i, node) in self.home.iter().enumerate() {
            let state = self.states[i];
            let all: f64 = (0..self.home.len())
                .filter(|k| self.states[*k] == state)
                .map(|k| weight[k])
                .sum();
            let own = weight[i] / all * self.of_state(states, state);
            m.extend(
                entry
                    .iter()
                    .map(|(_, f, share)| own * share * (-km[node * n + f] / b).exp()),
            );
        }
        let total: f64 = states.iter().sum();
        let all: f64 = partners.values().sum();
        for _ in 0..100 {
            for (country, kt) in partners {
                let of = |c: usize| entry[c].0 == *country;
                let s: f64 = (0..m.len()).filter(|k| of(k % w)).map(|k| m[k]).sum();
                let f = kt * total / all / s;
                (0..m.len()).filter(|k| of(k % w)).for_each(|k| m[k] *= f);
            }
            for code in &self.codes {
                let of = |k: usize| self.states[k / w] == *code;
                let s: f64 = (0..m.len()).filter(|k| of(*k)).map(|k| m[k]).sum();
                let f = self.of_state(states, *code) / s;
                (0..m.len()).filter(|k| of(*k)).for_each(|k| m[k] *= f);
            }
        }
        let mut out = Matrix::zero(n);
        for (k, x) in m.iter().enumerate() {
            out.v[self.home[k / w] * n + entry[k % w].1] += x;
        }
        out
    }

    fn of_state(&self, values: &[f64], code: u32) -> f64 {
        let i = self.codes.iter().position(|c| *c == code);
        i.and_then(|i| values.get(i)).copied().unwrap_or(0.0)
    }

    /// Weight of every node in the railway freight: the tonnes of a group follow the output of its industries by state, and within a
    /// state the road tonnes of the group.
    fn heavy(&self, s: &Statistics, unloaded: bool) -> Vec<f64> {
        let mut out = vec![0.0; self.home.len()];
        for (product, group) in &self.cfg.rail.products {
            let by_state: Vec<f64> = self
                .codes
                .iter()
                .map(|c| {
                    s.output
                        .iter()
                        .filter(|o| o.0 == *c && o.1 == *product)
                        .map(|o| o.2)
                        .sum()
                })
                .collect();
            let all: f64 = by_state.iter().sum();
            let road: Vec<f64> = self
                .home
                .iter()
                .map(|n| {
                    let (_, _, _, _, region, share) = &self.cfg.nodes.value[*n];
                    1e-6 + share
                        * s.road_regions
                            .iter()
                            .filter(|r| r.0 == *region && r.1 == *group)
                            .map(|r| if unloaded { r.3 } else { r.2 })
                            .sum::<f64>()
                })
                .collect();
            let rail: f64 = s
                .rail_groups
                .iter()
                .filter(|g| g.0 == *group)
                .map(|g| g.1)
                .sum();
            let same = self
                .cfg
                .rail
                .products
                .values()
                .filter(|g| *g == group)
                .count() as f64;
            for (i, x) in out.iter_mut().enumerate() {
                let state = self.states[i];
                let of: f64 = (0..road.len())
                    .filter(|k| self.states[*k] == state)
                    .map(|k| road[k])
                    .sum();
                let output = self.of_state(&by_state, state) / all.max(1e-12);
                *x += road[i] / of * output * rail / same;
            }
        }
        let all: f64 = out.iter().sum();
        out.iter().map(|x| x / all).collect()
    }

    fn rail_home(
        &self,
        from: &[f64],
        to: &[f64],
        km: &[f64],
        fits: &mut Fit,
    ) -> Result<Matrix, String> {
        let f = &self.rules.freight;
        let r = &self.cfg.rail;
        let mut d = self.between(km, f.inside_km.value[1]);
        let h = self.home.len();
        let served: Vec<bool> = self
            .home
            .iter()
            .map(|n| !r.without.contains(&self.graph.nodes[*n].id))
            .collect();
        for (k, x) in d.iter_mut().enumerate() {
            if !served[k / h] || !served[k % h] {
                *x = 1e6;
            }
        }
        let margin = |w: &[f64]| -> Vec<f64> {
            w.iter()
                .zip(&served)
                .map(|(x, s)| if *s { x + 1e-9 } else { 1e-9 })
                .collect()
        };
        let (from, to) = (margin(from), margin(to));
        let (b, _, (m, mean)) = best(&f.rail_decay_km.value, |b| {
            let mut m: Vec<f64> = d.iter().map(|x| (-x.min(2e4) / b).exp() + 1e-30).collect();
            fit(&mut m, &from, &to);
            let sum: f64 = m.iter().sum();
            let mean = m
                .iter()
                .zip(&d)
                .map(|(x, d)| x * d.min(1000.0))
                .sum::<f64>()
                / sum;
            ((mean - r.national_mean_km).abs(), (m, mean))
        })?;
        fits.rail = (b, mean);
        let sum: f64 = m.iter().sum();
        Ok(self.spread(&m, r.national_total / sum))
    }

    /// Tonnes between countries on the nodes abroad.
    fn transit(&self, pairs: &BTreeMap<(String, String), f64>) -> Matrix {
        let mut out = Matrix::zero(self.graph.nodes.len());
        for ((a, b), kt) in pairs {
            for (_, i, u) in self.entry.iter().filter(|e| e.0 == *a) {
                for (_, j, w) in self.entry.iter().filter(|e| e.0 == *b) {
                    if i != j {
                        out.v[i * out.n + j] += kt * u * w;
                    }
                }
            }
        }
        out
    }

    /// Share of the routes between two countries through the country.
    fn through(&self, home: &[f64], a: &str, b: &str) -> f64 {
        let n = self.graph.nodes.len();
        let mut out = 0.0;
        for (_, i, u) in self.entry.iter().filter(|e| e.0 == a) {
            for (_, j, w) in self.entry.iter().filter(|e| e.0 == b) {
                if i != j {
                    out += u * w * home[i * n + j];
                }
            }
        }
        out
    }

    fn road_transit(&self, s: &Statistics, home: &[f64]) -> BTreeMap<(String, String), f64> {
        let cfg = &self.cfg.road_transit;
        let known = |c: &str| self.cfg.partners.value.contains_key(c);
        let mut out = BTreeMap::new();
        for (a, b, kt) in s
            .trade
            .iter()
            .filter(|t| known(&t.0) && known(&t.1) && t.0 != t.1)
        {
            let share = self.through(home, a, b);
            if share > cfg.least_share {
                out.insert((a.clone(), b.clone()), kt * share);
            }
        }
        for (a, b, kt) in &cfg.pairs {
            out.insert((a.clone(), b.clone()), *kt);
        }
        let named = |k: &(String, String)| cfg.pairs.iter().any(|p| p.0 == k.0 && p.1 == k.1);
        let fits = |list: &[String], c: &String| list.iter().any(|x| x == "*" || x == c);
        let group = |k: &(String, String)| {
            cfg.groups
                .iter()
                .position(|g| fits(&g.from, &k.0) && fits(&g.to, &k.1))
        };
        for (i, g) in cfg.groups.iter().enumerate() {
            let sum: f64 = out
                .iter()
                .filter(|(k, _)| !named(k) && group(k) == Some(i))
                .map(|(_, v)| v)
                .sum();
            for (k, v) in &mut out {
                if !named(k) && group(k) == Some(i) {
                    *v *= g.kt / sum.max(1e-9);
                }
            }
        }
        let all: f64 = out.values().sum();
        out.values_mut().for_each(|v| *v *= cfg.total / all);
        out
    }

    fn rail_transit(&self, s: &Statistics, fits: &mut Fit) -> BTreeMap<(String, String), f64> {
        let known = |c: &str| self.cfg.partners.value.contains_key(c);
        let mut out: BTreeMap<(String, String), f64> = BTreeMap::new();
        for (a, b, kt) in s
            .rail_transit
            .iter()
            .filter(|t| known(&t.0) && known(&t.1) && t.0 != t.1)
        {
            *out.entry((a.clone(), b.clone())).or_default() += kt;
        }
        let all: f64 = out.values().sum();
        fits.rail_transit_known = all / self.cfg.rail.transit_total;
        out.values_mut()
            .for_each(|v| *v *= self.cfg.rail.transit_total / all);
        out
    }

    fn water(&self) -> Result<Vec<(usize, usize, f64)>, String> {
        let w = &self.cfg.water;
        let (east, west) = (self.graph.node(&w.east)?, self.graph.node(&w.west)?);
        let mut out = vec![(west, east, w.transit / 2.0), (east, west, w.transit / 2.0)];
        for (port, share) in &w.ports {
            let p = self.graph.node(port)?;
            out.extend([
                (east, p, w.inbound_east * share),
                (west, p, w.inbound_west * share),
                (p, east, w.outbound_east * share),
                (p, west, w.outbound_west * share),
            ]);
            for (other, x) in w.ports.iter().filter(|o| o.0 != port) {
                // Pairs in proportion to both ports.
                let pairs = 1.0 - w.ports.values().map(|s| s * s).sum::<f64>();
                out.push((p, self.graph.node(other)?, w.national * share * x / pairs));
            }
        }
        Ok(out)
    }
}

/// Tonne-kilometres of `flows` at home, million.
fn at_home(graph: &Graph, layer: Layer, m: &Matrix) -> f64 {
    let flows: Vec<Flow> = flows_of(layer, 0, m, 0.0).0;
    let loads = super::routes::Routes::new(graph, &flows).loads(graph, &Default::default());
    let home = loads.iter().zip(&graph.links).filter(|(_, l)| !l.abroad);
    home.map(|(kt, l)| kt * l.km).sum::<f64>() / 1e3
}

/// The cells of a matrix from `least` thousand t on, and the sum of the others.
fn flows_of(layer: Layer, group: u8, m: &Matrix, least: f64) -> (Vec<Flow>, f64) {
    let (mut out, mut dropped) = (Vec::new(), 0.0);
    for (k, kt) in m.v.iter().enumerate().filter(|(_, kt)| **kt > 0.0) {
        if *kt < least {
            dropped += kt;
            continue;
        }
        out.push(Flow {
            layer,
            group,
            from: k / m.n,
            to: k % m.n,
            kt: *kt,
        });
    }
    (out, dropped)
}

/// The builder of a country, its graph without the extra costs of single links, and the same graph with a small random term, on which
/// the distances are measured.
fn prepare<'a>(
    graph: &'a Graph,
    cfg: &'a Settings,
    rules: &'a TransportRules,
) -> Result<(Builder<'a>, Graph, Graph), String> {
    let home: Vec<usize> = (0..cfg.nodes.value.len())
        .filter(|n| !cfg.nodes.value[*n].4.is_empty())
        .collect();
    if graph
        .nodes
        .iter()
        .zip(&cfg.nodes.value)
        .any(|(a, b)| a.id != b.0)
    {
        return Err("nodes.csv: not the nodes of transport.toml in their order".into());
    }
    let states: Vec<u32> = home.iter().map(|n| cfg.nodes.value[*n].3).collect();
    let mut codes = states.clone();
    codes.sort_unstable();
    codes.dedup();
    let entry = cfg
        .partners
        .value
        .iter()
        .flat_map(|(c, nodes)| nodes.iter().map(move |(n, share)| (c, n, share)))
        .map(|(c, n, share)| Ok((c.clone(), graph.node(n)?, *share)))
        .collect::<Result<Vec<_>, String>>()?;
    let b = Builder {
        graph,
        rules,
        cfg,
        home,
        states,
        codes,
        entry,
    };
    let mut plain = graph.clone();
    for (link, extra) in &cfg.extra_cost.value {
        let l = graph.link(link)?;
        plain.links[l].cost -= extra;
    }
    let mut near = plain.clone();
    near.narrow(0.05 / rules.routes.spread.value, rules.routes.spread.value);
    Ok((b, plain, near))
}

/// Tonnes by road between the states by group of goods, as a table `group,from,to,kt` with the codes of the states: what the
/// statistics of freight say about the trade between the states (`economy2/trade.rs`). Needs no output of the economic model.
pub fn state_tonnes(
    graph: &Graph,
    cfg: &Settings,
    s: &Statistics,
    rules: &TransportRules,
) -> Result<String, String> {
    let (b, _, near) = prepare(graph, cfg, rules)?;
    let mut fits = Fit::default();
    b.road_home(s, &near.pairs(Layer::Road).0, &mut fits)?;
    let mut out = String::from("group,from,to,kt\n");
    let w = b.codes.len();
    for (group, m) in &fits.states {
        for (k, kt) in m.iter().enumerate() {
            out += &format!("{group},{},{},{kt:.3}\n", b.codes[k / w], b.codes[k % w]);
        }
    }
    Ok(out)
}

/// The freight of the country on the graph, by layer, group and pair.
pub fn freight(
    graph: &Graph,
    cfg: &Settings,
    s: &Statistics,
    rules: &TransportRules,
) -> Result<(Vec<Flow>, Fit), String> {
    let (b, plain, near) = prepare(graph, cfg, rules)?;
    let mut fits = Fit::default();
    let (road_km, _) = near.pairs(Layer::Road);
    let (rail_km, _) = near.pairs(Layer::Rail);
    let least = rules.freight.least_kt.value;
    let mut out = Vec::new();
    let mut add = |layer, group, m: &Matrix| {
        let (list, dropped) = flows_of(layer, group, m, least);
        out.extend(list);
        dropped
    };
    let mut dropped = 0.0;
    for (group, m) in b.road_home(s, &road_km, &mut fits)? {
        dropped += add(Layer::Road, group, &m);
    }
    // Road trade over the border.
    let t = &cfg.road_trade;
    let states = |v: &[f64], total: f64| -> Vec<f64> {
        let all: f64 = v.iter().sum();
        v.iter().map(|x| x * total / all).collect()
    };
    let (inbound, outbound) = (
        states(&t.inbound_states, t.inbound_total),
        states(&t.outbound_states, t.outbound_total),
    );
    let weight: Vec<f64> = b
        .home
        .iter()
        .map(|n| {
            let (_, _, _, _, region, share) = &cfg.nodes.value[*n];
            let of = s.road_regions.iter().filter(|r| r.0 == *region);
            of.map(|r| (r.2 + r.3) * share).sum()
        })
        .collect();
    let (decay, _, (km, trade)) = best(&rules.freight.border_decay_km.value, |decay| {
        let mut m = b.border(&inbound, &t.inbound, &road_km, decay, &weight);
        let o = b.border(&outbound, &t.outbound, &road_km, decay, &weight);
        m.v.iter_mut().zip(&o.v).for_each(|(a, b)| *a += b);
        let km = at_home(&plain, Layer::Road, &m);
        ((km - t.tkm_million).abs(), (km, m))
    })?;
    fits.border = (decay, km);
    dropped += add(Layer::Road, 0, &trade);
    // Transit: the pair's whole trade on the mode, of which the published tonnes pass through the country.
    let whole = |m: Matrix, home: &[f64]| Matrix {
        n: m.n,
        v: m.v
            .iter()
            .zip(home)
            .map(|(x, p)| if *p > 0.02 { x / p } else { 0.0 })
            .collect(),
    };
    let (_, home) = graph.pairs(Layer::RoadTransit);
    let m = b.transit(&b.road_transit(s, &home));
    dropped += add(Layer::RoadTransit, 0, &whole(m, &home));
    // Railway.
    let (from, to) = (b.heavy(s, false), b.heavy(s, true));
    dropped += add(
        Layer::Rail,
        0,
        &b.rail_home(&from, &to, &rail_km, &mut fits)?,
    );
    let known = b.codes.iter().position(|c| *c == cfg.rail.known_state);
    let by_state = |weight: &[f64], share: f64, total: f64| -> Vec<f64> {
        let mut v = vec![0.0; b.codes.len()];
        for (x, code) in weight.iter().zip(&b.states) {
            v[b.codes.iter().position(|c| c == code).unwrap_or(0)] += x;
        }
        if let Some(k) = known {
            v[k] = 0.0;
        }
        let rest: f64 = v.iter().sum();
        v.iter()
            .enumerate()
            .map(|(k, x)| {
                total
                    * if Some(k) == known {
                        share
                    } else {
                        x / rest * (1.0 - share)
                    }
            })
            .collect()
    };
    let partners = |inbound: bool| -> BTreeMap<String, f64> {
        s.rail_partners
            .iter()
            .map(|p| (p.0.clone(), if inbound { p.1 } else { p.2 }))
            .filter(|p| p.1 > 0.0 && cfg.partners.value.contains_key(&p.0))
            .collect()
    };
    for (inbound, weight, share, total) in [
        (true, &to, cfg.rail.known_inbound, cfg.rail.inbound_total),
        (
            false,
            &from,
            cfg.rail.known_outbound,
            cfg.rail.outbound_total,
        ),
    ] {
        let states = by_state(weight, share, total);
        let decay = cfg.rail.border_decay_km;
        let m = b.border(&states, &partners(inbound), &rail_km, decay, weight);
        dropped += add(Layer::Rail, 0, &m);
    }
    let (_, home) = graph.pairs(Layer::Rail);
    let m = b.transit(&b.rail_transit(s, &mut fits));
    dropped += add(Layer::Rail, 0, &whole(m, &home));
    fits.dropped_kt = dropped;
    out.extend(b.water()?.into_iter().map(|(from, to, kt)| Flow {
        layer: Layer::Water,
        group: 0,
        from,
        to,
        kt,
    }));
    Ok((out, fits))
}

#[cfg(test)]
mod tests {
    use super::super::graph::tests::square;
    use super::*;

    const REGION: &str = include_str!("../../../../../regions/austria/transport.toml");

    #[test]
    fn the_fit_meets_both_sums() {
        let mut m = vec![1.0, 0.5, 0.2, 0.1, 1.0, 0.3];
        fit(&mut m, &[30.0, 70.0], &[2.0, 3.0, 5.0]);
        assert!((m[..3].iter().sum::<f64>() - 30.0).abs() < 1e-9);
        for (c, want) in [20.0, 30.0, 50.0].iter().enumerate() {
            assert!((m[c] + m[c + 3] - want).abs() < 1e-9);
        }
    }

    #[test]
    fn the_least_error_wins_and_the_first_of_equals() {
        let (b, e, _) = best(&[1.0, 3.0, 5.0], |b| ((b - 4.0_f64).abs(), ())).unwrap();
        assert_eq!((b, e), (3.0, 1.0));
        assert!(best(&[], |_| (0.0, ())).is_err());
    }

    #[test]
    fn small_flows_are_counted_as_dropped() {
        let m = Matrix {
            n: 2,
            v: vec![0.0, 3.0, 0.05, 0.0],
        };
        let (f, dropped) = flows_of(Layer::Road, 4, &m, 0.1);
        assert_eq!((f.len(), f[0].from, f[0].to, dropped), (1, 0, 1, 0.05));
    }

    #[test]
    fn tonne_kilometres_count_the_links_at_home() {
        let mut g = square(0.0, 1);
        let mut m = Matrix::zero(g.nodes.len());
        m.v[4] = 100.0; // From 0 to 4 over the links 0, 1 and 5 of 10 km each.
        assert!((at_home(&g, Layer::Road, &m) - 3.0).abs() < 1e-12);
        g.links[5].abroad = true;
        assert!((at_home(&g, Layer::Road, &m) - 2.0).abs() < 1e-12);
    }

    #[test]
    fn the_region_table_reads_and_shares_add_up() {
        let s = Settings::parse(REGION).unwrap();
        let mut regions: BTreeMap<&str, f64> = BTreeMap::new();
        for n in s.nodes.value.iter().filter(|n| !n.4.is_empty()) {
            assert!(n.3 > 0, "{} has freight and no state", n.0);
            *regions.entry(&n.4).or_default() += n.5;
        }
        assert!(regions.values().all(|x| (x - 1.0).abs() < 1e-9));
        for (country, nodes) in &s.partners.value {
            assert!(
                (nodes.values().sum::<f64>() - 1.0).abs() < 1e-9,
                "{country}"
            );
            assert!(nodes.keys().all(|n| s.abroad.contains_key(n)));
        }
        assert!((s.water.ports.values().sum::<f64>() - 1.0).abs() < 1e-9);
        assert_eq!(s.road_trade.inbound_states.len(), 9);
    }

    #[test]
    fn links_get_their_toll_access_and_protection() {
        let rules = super::super::rules::parse(super::super::rules::tests::TEXT).unwrap();
        let mut s = Settings::parse(REGION).unwrap();
        // A table with only these links: the lists of the region name others.
        s.bans.closed = vec![];
        s.bans.no_through = vec!["road:A-B".into()];
        s.extra_cost.value.clear();
        s.tolls.higher.clear();
        s.tolls.special = BTreeMap::from([("road:B-C".into(), [20.0, 10.0])]);
        s.protection.main_rail = vec!["rail:A-B".into()];
        s.protection.avalanche_motorways.clear();
        let head = "link,mode,from,to,km,hours,tunnel_km,top_m,climb_m,motorway_km,abroad\n";
        let table = format!(
            "{head}road:A-B,road,A,B,55,0.7,0,900,100,0,0\nroad:B-C,road,B,C,80,1.0,0,900,100,80,0\nrail:A-B,rail,A,B,50,1,0,900,100,0,0\nroad:C-MUC,road,C,MUC,100,1.3,0,0,0,0,1\n"
        );
        let out = Csv::parse("links", &s.links(&table, &rules).unwrap()).unwrap();
        let cell = |r: usize, c: &str| out.text(r, out.column(c).unwrap()).to_string();
        let number = |r: usize, c: &str| cell(r, c).parse::<f64>().unwrap();
        // 55 km off the motorway at 55 km/h.
        assert_eq!((number(0, "hours"), number(0, "toll_eur")), (1.0, 0.0));
        assert_eq!(
            (cell(0, "access"), cell(0, "protection_years")),
            ("no_transit".into(), "30".into())
        );
        assert!((number(1, "toll_eur") - (20.0 + 70.0 * 0.473)).abs() < 1e-3);
        assert_eq!(
            (number(1, "protection_years"), number(1, "avalanche")),
            (100.0, 0.0)
        );
        assert_eq!(
            (number(2, "protection_years"), number(2, "avalanche")),
            (100.0, 1.0)
        );
        assert!((number(3, "toll_eur") - 34.8).abs() < 1e-3);
        s.bans.closed = vec!["road:X-Y".into()];
        assert!(s.links(&table, &rules).unwrap_err().contains("road:X-Y"));
    }
}
