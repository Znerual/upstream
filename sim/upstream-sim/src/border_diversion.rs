//! Water a neighbour keeps at the border: a share of the flow of border reaches that it takes out
//! of the river before the border (a hostile cut or a broken treaty, the border-flow factor of the
//! society module).
//!
//! [`crate::boundary`] scales the rivers that enter the model from outside. Where the neighbour's
//! land is part of the model, its rivers form inside it; there the share is taken at the last reach
//! before the border:
//!
//! `request(d) = share Q_n(d - 1)`, with `Q_n` the outflow of the reach without the diversion
//!
//! (yesterday's outflow plus what was diverted yesterday). The request joins the withdrawals of the
//! reach, so the river step limits it to the water there, the mass goes with it, and the water
//! leaves the basin like any other use (`BasinDay::withdrawn_m3`).

/// Shares and memory of the diversion, one entry per reach.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct BorderDiversion {
    /// Share of the flow kept at each reach, 0 to 1.
    pub share: Vec<f64>,
    /// Yesterday's outflow without the diversion, m3 per day.
    natural_m3d: Vec<f64>,
}

impl BorderDiversion {
    /// A diversion at the reaches of `share` (0 elsewhere); `None` when nothing is kept.
    pub fn new(share: Vec<f64>) -> Option<Self> {
        share.iter().any(|s| *s > 0.0).then(|| Self {
            natural_m3d: vec![0.0; share.len()],
            share: share.into_iter().map(|s| s.clamp(0.0, 1.0)).collect(),
        })
    }

    /// Takes over the memory of the diversion of the season before, so that a share that goes on
    /// does not start again from nothing.
    pub fn continued_from(mut self, before: Option<&Self>) -> Self {
        if let Some(b) = before.filter(|b| b.natural_m3d.len() == self.natural_m3d.len()) {
            self.natural_m3d.clone_from(&b.natural_m3d);
        }
        self
    }

    /// Water asked from each reach today, m3.
    pub fn requests(&self) -> impl Iterator<Item = f64> {
        self.share.iter().zip(&self.natural_m3d).map(|(s, q)| s * q)
    }

    /// Closes the day: `outflow_m3s` of the reaches and the share of its request each reach gave.
    pub fn record(&mut self, outflow_m3s: &[f64], given: impl Fn(usize) -> f64) {
        for (i, (q, s)) in self.natural_m3d.iter_mut().zip(&self.share).enumerate() {
            let taken = if *s > 0.0 { *q * s * given(i) } else { 0.0 };
            *q = outflow_m3s[i] * 86_400.0 + taken;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_steady_river_loses_the_share_and_no_more() {
        let mut d = BorderDiversion::new(vec![0.0, 0.2]).unwrap();
        let natural = [5.0, 10.0];
        let mut out = natural;
        for _ in 0..5 {
            let r: Vec<f64> = d.requests().collect();
            out = [natural[0] - r[0] / 86_400.0, natural[1] - r[1] / 86_400.0];
            d.record(&out, |_| 1.0);
        }
        assert!((out[0] - 5.0).abs() < 1e-12 && (out[1] - 8.0).abs() < 1e-12);
        assert!(BorderDiversion::new(vec![0.0, 0.0]).is_none());
        // The share changes: the memory goes on.
        let next = BorderDiversion::new(vec![0.1, 0.1])
            .unwrap()
            .continued_from(Some(&d));
        assert!((next.requests().nth(1).unwrap() / 86_400.0 - 1.0).abs() < 1e-12);
    }
}
