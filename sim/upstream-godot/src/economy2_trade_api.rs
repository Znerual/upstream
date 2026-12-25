//! Accessors of the tab "Trade" of the Economy window (`frontend/scripts/trade.gd`) on the supply chains of the economic model
//! (`chain_view.rs`, `trade_view.rs`): deliveries between the states and abroad, suppliers and buyers of an industry, the losses of the
//! season with the suppliers that failed, and the links of a firm. All of them only read; everything is empty when the game does not
//! run the model. The deliveries are those of the undisturbed year of the table, the losses those of the season.

use godot::prelude::*;

use upstream_game::economy2::chains::Network;
use upstream_game::economy2::trade_view::{Partner, Trade};
use upstream_game::economy2::{Model, State};

use crate::actions_api::UpstreamActions;

/// Rows of a list of suppliers or buyers; the rest is one sum.
const ROWS: usize = 12;

fn packed(v: impl Iterator<Item = f64>) -> PackedFloat64Array {
    PackedFloat64Array::from(v.collect::<Vec<f64>>().as_slice())
}

/// The largest rows of a list, the sum of the rest and the total, million EUR a year.
fn list(m: &Model, all: &[Trade]) -> VarDictionary {
    let n = m.tables.products.len();
    let mut rows: Array<VarDictionary> = Array::new();
    for t in all.iter().take(ROWS) {
        let mut x = VarDictionary::new();
        let (kind, product, place) = match t.partner {
            Partner::Cell(c) => ("cell", (c % n) as i64, (c / n) as i64),
            Partner::Abroad(i, g) => ("abroad", i as i64, g.map_or(-1, |g| g as i64)),
            Partner::Final(s) => ("final", -1, s as i64),
        };
        x.set("kind", kind);
        x.set("product", product);
        x.set("place", place);
        x.set("meur", t.meur);
        x.set("critical", t.critical);
        rows.push(&x);
    }
    let mut d = VarDictionary::new();
    d.set("rows", &rows);
    d.set("more", all.len().saturating_sub(ROWS) as i64);
    d.set("rest", all.iter().skip(ROWS).map(|t| t.meur).sum::<f64>());
    d.set("total", all.iter().map(|t| t.meur).sum::<f64>());
    d
}

/// A firm of the network: its name today, or with `failed` the one before its successor (a named firm that fails hands its place to a
/// generated one, so a real name never stands for what happened to a successor).
fn firm(m: &Model, s: &State, net: &Network, node: usize, failed: bool) -> VarDictionary {
    let (name, generated) = match net.nodes[node].named {
        Some(k) => m.firm_name(k, s.firms.generation[k].saturating_sub(u16::from(failed))),
        None => m.node_name(net, node),
    };
    let n = m.tables.products.len();
    let cell = net.nodes[node].cell;
    let mut x = VarDictionary::new();
    x.set("name", &GString::from(name.as_str()));
    x.set("fictional", generated);
    x.set("product", (cell % n) as i64);
    x.set("state", (cell / n) as i64);
    x
}

#[godot_api(secondary)]
impl UpstreamActions {
    /// Deliveries of the undisturbed year, million EUR a year. `sections`: letters of the groups of products; `flows`: by group of products, the
    /// first for all of them, `states` (`from * states + to`, the diagonal is what a state supplies to itself), `imports` (`group *
    /// states + state`, those that industries use) and `exports` (`state * groups + group`); `groups`: names of the groups of
    /// partners, empty in a package without the foreign tables. `centres`: middle of every state on the map, km east and south of
    /// its corner, empty when a state has no unit on it. `linked`: failures pass through the firm network (`chains.enabled`).
    #[func]
    fn economy_trade(&self) -> VarDictionary {
        let mut d = VarDictionary::new();
        let Some((c, m, _)) = self.economy2() else {
            return d;
        };
        let sections = m.product_sections();
        let letters: PackedStringArray = sections
            .iter()
            .map(|s| GString::from(s.to_string().as_str()))
            .collect();
        d.set("sections", &letters);
        let mut flows: Array<VarDictionary> = Array::new();
        for section in std::iter::once(None).chain(sections.into_iter().map(Some)) {
            let (imports, exports) = m.foreign_flows(section);
            let mut x = VarDictionary::new();
            x.set("states", &packed(m.state_flows(section).into_iter()));
            x.set("imports", &packed(imports.into_iter()));
            x.set("exports", &packed(exports.into_iter()));
            flows.push(&x);
        }
        d.set("flows", &flows);
        let groups: PackedStringArray = m.partner_groups().iter().map(GString::from).collect();
        d.set("groups", &groups);
        let mut sums = vec![(0.0, 0.0, 0usize); m.tables.states.len()];
        for (u, s) in m.unit_states(c.units()).into_iter().enumerate() {
            if let Some(s) = s {
                let (x, y) = c.centroid_km(u);
                sums[s] = (sums[s].0 + x, sums[s].1 + y, sums[s].2 + 1);
            }
        }
        let centres: PackedVector2Array = if sums.iter().all(|s| s.2 > 0) {
            sums.iter()
                .map(|(x, y, k)| Vector2::new((x / *k as f64) as f32, (y / *k as f64) as f32))
                .collect()
        } else {
            PackedVector2Array::new()
        };
        d.set("centres", &centres);
        d.set("linked", m.rules.chains.enabled.value);
        d
    }

    /// `suppliers` and `buyers` of the industry `product` (index into `industries` of `economy_places`) of a state (-1: of all states), the
    /// largest first: `rows` with `kind` ("cell": an industry of a state, "abroad", "final": households, investors and the public
    /// sector of a state), `product`, `place` (state, or group of partners; -1: abroad without a split), `meur` a year, `critical` (the industry
    /// stops without it); `more` and `rest`: number and sum of the rows that are not named; `total`.
    #[func]
    fn economy_links(&self, state: i64, product: i64) -> VarDictionary {
        let mut d = VarDictionary::new();
        let Some((_, m, _)) = self.economy2() else {
            return d;
        };
        let state = usize::try_from(state).ok();
        let Ok(product) = usize::try_from(product) else {
            return d;
        };
        if product >= m.tables.products.len() || state.is_some_and(|s| s >= m.tables.states.len()) {
            return d;
        }
        d.set("suppliers", &list(m, &m.suppliers_of(state, product)));
        d.set("buyers", &list(m, &m.buyers_of(state, product)));
        d
    }

    /// The losses of the season along the supply chains: `cells`, the industries that lost output by falling loss, with `cell` (`state * industries +
    /// industry`), `loss` in million EUR, `causes` as in `economy_season`; `links`: `cell`, `supplier` (a cell) and `meur` lost by its
    /// missing deliveries; `imports`: `cell`, the `product` that did not come from abroad and `meur`; `firms`: `cell`, the failed firm (`name`, `fictional`, `product`, `state`) and `meur`; `closed`: failed firms
    /// that are followed, with the `share` of them that is still closed. The last two are empty without the firm network.
    #[func]
    fn economy_chain_losses(&self) -> VarDictionary {
        let mut d = VarDictionary::new();
        let Some((c, m, r)) = self.economy2() else {
            return d;
        };
        let Some(s) = c.state().economy2.as_deref() else {
            return d;
        };
        let mut cells: Array<VarDictionary> = Array::new();
        let mut links: Array<VarDictionary> = Array::new();
        let mut firms: Array<VarDictionary> = Array::new();
        let mut imports: Array<VarDictionary> = Array::new();
        if let Some(l) = &r.losses {
            for (cell, parts) in &l.cells {
                let sum: f64 = parts.iter().sum();
                if sum > 0.0 {
                    let mut x = VarDictionary::new();
                    x.set("cell", *cell as i64);
                    x.set("loss", sum);
                    x.set("causes", &packed(parts.iter().copied()));
                    cells.push(&x);
                }
            }
            for (cell, supplier, meur) in &l.links {
                let mut x = VarDictionary::new();
                x.set("cell", *cell as i64);
                x.set("supplier", *supplier as i64);
                x.set("meur", *meur);
                links.push(&x);
            }
            for (cell, product, meur) in &l.imports {
                let mut x = VarDictionary::new();
                x.set("cell", *cell as i64);
                x.set("product", *product as i64);
                x.set("meur", *meur);
                imports.push(&x);
            }
            let net = m.network_of(s);
            for (cell, node, meur) in &l.firms {
                let mut x = firm(m, s, &net, *node, true);
                x.set("cell", *cell as i64);
                x.set("meur", *meur);
                firms.push(&x);
            }
        }
        d.set("cells", &cells);
        d.set("links", &links);
        d.set("firms", &firms);
        d.set("imports", &imports);
        let mut closed: Array<VarDictionary> = Array::new();
        if m.rules.chains.enabled.value {
            let net = m.network_of(s);
            for (node, share) in &s.chains.closed {
                let mut x = firm(m, s, &net, *node, true);
                x.set("share", *share);
                closed.push(&x);
            }
        }
        d.set("closed", &closed);
        d
    }

    /// `customers` and `suppliers` of a named firm (index into `firms` of `economy_firms`) in the synthetic firm network, the largest first:
    /// `name`, `fictional`, `product`, `state` and `meur` a year. Empty unless failures pass through the network (`chains.enabled`):
    /// links that act on nothing are not shown.
    #[func]
    fn economy_firm_links(&self, index: i64) -> VarDictionary {
        let mut d = VarDictionary::new();
        let Some((c, m, _)) = self.economy2() else {
            return d;
        };
        let (Some(s), Ok(index)) = (c.state().economy2.as_deref(), usize::try_from(index)) else {
            return d;
        };
        if !m.rules.chains.enabled.value || index >= m.tables.firms.len() {
            return d;
        }
        let net = m.network_of(s);
        let (customers, suppliers) = m.firm_links(s, index);
        for (key, links) in [("customers", customers), ("suppliers", suppliers)] {
            let mut rows: Array<VarDictionary> = Array::new();
            for l in links {
                let mut x = firm(m, s, &net, l.node, false);
                x.set("meur", l.meur);
                rows.push(&x);
            }
            d.set(key, &rows);
        }
        d
    }
}
