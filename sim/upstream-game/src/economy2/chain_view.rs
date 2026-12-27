//! Read-only views of the supply chains for a later window (`docs/modules/economy.md`, section 8b): the flows between the states
//! by group of products, the dependence on imports by product and group of partners, and the links of a firm of the synthetic
//! network. Nothing here changes a state or draws a random number; the network follows from the seed of the campaign.

use super::chains;
use super::{Model, Report, State};
use crate::market::listed::LinkLoss;

/// Imports of one product that industries use.
#[derive(Clone, Debug, PartialEq)]
pub struct ImportView {
    pub product: usize,
    /// Million EUR a year.
    pub meur: f64,
    /// Share of the imports in all inputs of this product, domestic and imported.
    pub imported: f64,
    /// An industry stops without it (a good above the critical share of cost in some industry).
    pub critical: bool,
    /// Share of every group of partners in the imports, in the order of [`Model::partner_groups`].
    pub groups: Vec<f64>,
}

/// A counterpart of a firm.
#[derive(Clone, Debug, PartialEq)]
pub struct LinkView {
    /// Node of the network; below the number of named firms it is the index of the named firm.
    pub node: usize,
    pub name: String,
    /// The name is generated: always for a synthetic firm. Every link is synthetic.
    pub generated: bool,
    /// `state * products + product` of the counterpart.
    pub cell: usize,
    /// Million EUR a year.
    pub meur: f64,
}

impl Model {
    /// Sections of the products, in the order of the table: the groups of [`Self::state_flows`].
    pub fn product_sections(&self) -> Vec<char> {
        let mut out: Vec<char> = Vec::new();
        for p in &self.tables.products {
            if let Some(c) = p.chars().next()
                && !out.contains(&c)
            {
                out.push(c);
            }
        }
        out
    }

    /// Deliveries between the states in the table, million EUR a year: `[from * states + to]`, inputs and final demand, for the
    /// products of a section or for all. The diagonal is what a state supplies to itself.
    pub fn state_flows(&self, section: Option<char>) -> Vec<f64> {
        let (n, m) = (self.n(), self.m());
        let b = &self.baseline;
        let need = chains::needs(b);
        let mut out = vec![0.0; m * m];
        for (i, p) in self.tables.products.iter().enumerate() {
            if section.is_some_and(|c| !p.starts_with(c)) {
                continue;
            }
            for r in 0..m {
                for s in 0..m {
                    out[r * m + s] += 52.0 * b.trade[(i * m + r) * m + s] * need[s * n + i];
                }
            }
        }
        out
    }

    /// Names of the groups of trade partners; empty in a package without the foreign tables.
    pub fn partner_groups(&self) -> &[String] {
        self.tables.foreign.as_ref().map_or(&[], |f| &f.groups)
    }

    /// Imports that industries use, by product, the largest first; empty in a package without the foreign tables.
    pub fn import_dependence(&self) -> Vec<ImportView> {
        let Some(f) = &self.tables.foreign else {
            return Vec::new();
        };
        let (n, k) = (self.n(), f.groups.len());
        let (_, output) = self.baseline.goods_and_output();
        let mut out: Vec<ImportView> = (0..n)
            .map(|i| {
                let abroad: f64 = (0..n)
                    .map(|j| 52.0 * f.imports[i * n + j] * output[j])
                    .sum();
                let home: f64 = (0..n)
                    .map(|j| 52.0 * self.tables.coefficients[i * n + j] * output[j])
                    .sum();
                ImportView {
                    product: i,
                    meur: abroad,
                    imported: abroad / (abroad + home).max(1e-12),
                    critical: self.baseline.import_is_critical(i),
                    groups: f.import_share[i * k..(i + 1) * k].to_vec(),
                }
            })
            .filter(|v| v.meur > 0.0)
            .collect();
        out.sort_by(|a, b| b.meur.total_cmp(&a.meur).then(a.product.cmp(&b.product)));
        out
    }

    /// Share of the exports of every product that goes to every group of partners, `[product * groups + group]`.
    pub fn export_shares(&self) -> &[f64] {
        self.tables
            .foreign
            .as_ref()
            .map_or(&[], |f| &f.export_share)
    }

    /// Customers and main suppliers of a named firm in the network of the campaign, the largest first.
    pub fn firm_links(&self, s: &State, firm: usize) -> (Vec<LinkView>, Vec<LinkView>) {
        let net = self.network_of(s);
        if firm >= net.nodes.len() {
            return (Vec::new(), Vec::new());
        }
        let view = |list: Vec<(usize, f64)>| -> Vec<LinkView> {
            let mut out: Vec<LinkView> = list
                .into_iter()
                .map(|(node, meur)| {
                    let (name, generated) = self.node_name(&net, node);
                    LinkView {
                        node,
                        name,
                        generated,
                        cell: net.nodes[node].cell,
                        meur,
                    }
                })
                .collect();
            out.sort_by(|a, b| b.meur.total_cmp(&a.meur).then(a.node.cmp(&b.node)));
            out
        };
        (view(net.sales(firm)), view(net.purchases(firm)))
    }

    /// What the failures of counterparts cost the named firms in the season, for the share market: 100 times the logarithm of the
    /// output that is left to a customer of a failed firm. Empty without the firm network (`chains.enabled`) and in a season
    /// without a failed firm that is followed.
    pub fn link_losses(&self, r: Option<&Report>) -> Vec<LinkLoss> {
        let Some(l) = r.and_then(|r| r.losses.as_ref()) else {
            return Vec::new();
        };
        l.customers
            .iter()
            .filter(|(node, share)| *node < self.tables.firms.len() && *share > 0.0)
            .map(|(node, share)| LinkLoss {
                firm: *node,
                points: 100.0 * (1.0 - share.min(0.99)).ln(),
            })
            .collect()
    }

    /// A failed firm of the network that the named firm `firm` has a link with while it is closed: its node, and true for a
    /// supplier (false: a customer). For the cause of an insolvency in the news. `None` without the firm network
    /// (`chains.enabled`) or without such a counterpart; the largest link comes first.
    pub fn failed_counterpart(&self, s: &State, firm: usize) -> Option<(usize, bool)> {
        if s.chains.closed.is_empty() {
            return None;
        }
        let net = self.network_of(s);
        if firm >= net.nodes.len() {
            return None;
        }
        let closed = |node: &usize| s.chains.closed.iter().any(|c| c.0 == *node && c.0 != firm);
        let suppliers = net.purchases(firm).into_iter().map(|l| (l, true));
        let customers = net.sales(firm).into_iter().map(|l| (l, false));
        suppliers
            .chain(customers)
            .filter(|((node, _), _)| closed(node))
            .max_by(|a, b| a.0.1.total_cmp(&b.0.1).then(b.0.0.cmp(&a.0.0)))
            .map(|((node, _), supplier)| (node, supplier))
    }

    /// Share of the output of the firm `firm` that the closed part of its customer `customer` bought over a link; 0 without the
    /// link or with the customer open. For the cause of an insolvency in the news.
    pub fn lost_orders(&self, s: &State, firm: usize, customer: usize) -> f64 {
        let closed = s.chains.closed.iter().find(|c| c.0 == customer);
        let Some((_, closed)) = closed else {
            return 0.0;
        };
        let net = self.network_of(s);
        let Some(x) = net.nodes.get(firm) else {
            return 0.0;
        };
        let sold: f64 = net
            .sales(firm)
            .iter()
            .filter(|l| l.0 == customer)
            .map(|l| l.1)
            .sum();
        // The links hold million EUR a year, the table of the solver a week.
        let output = 52.0 * x.share * self.baseline.output[x.cell];
        if output > 0.0 {
            closed * sold / output
        } else {
            0.0
        }
    }

    /// The failed firms that the solver follows: `(node, closed share of the firm, output of the firm over that of the country)`.
    pub fn followed(&self, s: &State) -> Vec<(usize, f64, f64)> {
        if s.chains.closed.is_empty() {
            return Vec::new();
        }
        let net = self.network_of(s);
        let output = &self.baseline.output;
        let all: f64 = output.iter().sum();
        s.chains
            .closed
            .iter()
            .filter_map(|(node, closed)| {
                let x = net.nodes.get(*node)?;
                Some((*node, *closed, x.share * output[x.cell] / all))
            })
            .collect()
    }

    /// Share of the output of a season that the firm `firm` loses when the node `supplier` is closed for that season; 0 without a
    /// link between them.
    pub fn loss_without(&self, s: &State, firm: usize, supplier: usize) -> f64 {
        let net = self.network_of(s);
        if supplier >= net.nodes.len() {
            return 0.0;
        }
        let (_, customers) =
            chains::failure(&net, &self.baseline, &self.rules.shocks, supplier, 1.0, 1);
        customers.get(&firm).copied().unwrap_or(0.0)
    }
}
