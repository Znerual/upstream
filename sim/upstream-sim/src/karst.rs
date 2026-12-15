//! Two-store karst aquifer: fast conduits and slow fissured matrix.
//!
//! Recharge into a karst system splits into a fast part that reaches the conduit network
//! and a slow part stored in the fissured matrix, which drains into the conduits; the
//! spring discharges what leaves the conduits. This is the structure of reservoir models
//! of karst springs such as KarstMod (Jourde et al. 2015, Environmental Earth Sciences 74,
//! 7853-7864; Mazzilli et al. 2019, Environmental Modelling and Software 122, 103927) and
//! the matrix/conduit split of VarKarst (Hartmann et al. 2013, Water Resources Research
//! 49, 2026-2041), reduced to linear reservoirs. Spring recessions of such systems are the
//! sum of a fast and a slow exponential (Maillet-type components, Fiorillo 2014, Water
//! Resources Management 28, 1781-1805).
//!
//! Both stores are linear reservoirs solved exactly over a day with constant inflow, so
//! they never become negative. Units: mm over the karst area, days.

/// Parameters of a karst system.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct KarstParams {
    /// Share of recharge entering the conduits directly, 0 to 1.
    pub conduit_fraction: f64,
    /// Storage coefficient of the conduit store, days.
    pub conduit_k_days: f64,
    /// Storage coefficient of the matrix store (drainage into the conduits), days.
    pub matrix_k_days: f64,
}

impl Default for KarstParams {
    fn default() -> Self {
        Self {
            conduit_fraction: 0.3,
            conduit_k_days: 3.0,
            matrix_k_days: 80.0,
        }
    }
}

/// Calibration bounds of the karst parameters, in the order of [`KarstParams::to_vec`].
pub const KARST_BOUNDS: [(&str, f64, f64); 3] = [
    ("conduit_fraction", 0.0, 1.0),
    ("conduit_k_days", 0.5, 30.0),
    ("matrix_k_days", 10.0, 1000.0),
];

impl KarstParams {
    pub fn to_vec(&self) -> Vec<f64> {
        vec![
            self.conduit_fraction,
            self.conduit_k_days,
            self.matrix_k_days,
        ]
    }

    pub fn from_vec(v: &[f64]) -> Self {
        assert_eq!(
            v.len(),
            KARST_BOUNDS.len(),
            "wrong number of karst parameters"
        );
        Self {
            conduit_fraction: v[0],
            conduit_k_days: v[1],
            matrix_k_days: v[2],
        }
    }
}

/// Water stored in a karst system, mm.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct KarstState {
    pub conduit: f64,
    pub matrix: f64,
}

impl KarstState {
    pub fn total(&self) -> f64 {
        self.conduit + self.matrix
    }
}

/// Outflow volume of a linear reservoir with storage `s0`, constant inflow volume `input`
/// over one day and storage coefficient `k` days; returns (outflow, new storage).
fn linear_reservoir_day(s0: f64, input: f64, k: f64) -> (f64, f64) {
    let k = k.max(1e-6);
    let decay = (-1.0 / k).exp();
    let s1 = s0 * decay + input * k * (1.0 - decay);
    let out = (s0 + input - s1).max(0.0);
    (out, s0 + input - out)
}

/// Advances one day with `recharge_mm` and returns the spring discharge in mm.
pub fn step(params: &KarstParams, state: &mut KarstState, recharge_mm: f64) -> f64 {
    let recharge = recharge_mm.max(0.0);
    let fast = recharge * params.conduit_fraction.clamp(0.0, 1.0);
    let (to_conduit, matrix) =
        linear_reservoir_day(state.matrix, recharge - fast, params.matrix_k_days);
    let (spring, conduit) =
        linear_reservoir_day(state.conduit, fast + to_conduit, params.conduit_k_days);
    state.matrix = matrix;
    state.conduit = conduit;
    spring
}

/// Karst share per lithology class, read from a region's table (CSV `class,karst_share`).
///
/// The table belongs to the region's data, not to the code: every geological map uses its
/// own class names. Classes missing from the table count as non-karst.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct KarstShareTable(std::collections::BTreeMap<String, f64>);

impl KarstShareTable {
    /// Parses `class,karst_share` lines; a header line and `#` comments are skipped.
    /// Class names may contain commas when quoted with double quotes.
    pub fn parse(text: &str) -> Result<Self, String> {
        let mut map = std::collections::BTreeMap::new();
        let mut first = true;
        for (n, line) in text.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let (class, share) = line
                .rsplit_once(',')
                .ok_or(format!("line {}: expected class,share", n + 1))?;
            let class = class.trim().trim_matches('"').to_string();
            let is_first = std::mem::replace(&mut first, false);
            match share.trim().parse::<f64>() {
                Ok(v) if (0.0..=1.0).contains(&v) => {
                    map.insert(class, v);
                }
                Ok(v) => return Err(format!("line {}: share {v} outside 0..1", n + 1)),
                Err(_) if is_first => {} // header line
                Err(e) => return Err(format!("line {}: {e}", n + 1)),
            }
        }
        Ok(Self(map))
    }

    /// Karst share of a class, 0 if unknown.
    pub fn share(&self, class: &str) -> f64 {
        self.0.get(class.trim()).copied().unwrap_or(0.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn water_balance_closes() {
        let params = KarstParams::default();
        let mut state = KarstState::default();
        let (mut input, mut output) = (0.0, 0.0);
        for day in 0..3000 {
            let r = if day % 9 < 2 { 15.0 } else { 0.0 };
            input += r;
            output += step(&params, &mut state, r);
            assert!(state.conduit >= 0.0 && state.matrix >= 0.0);
        }
        assert!((input - output - state.total()).abs() < 1e-9);
    }

    /// With no recharge the spring recession approaches the slow (matrix) exponential:
    /// late-time ratio of successive days equals exp(-1 / matrix_k).
    #[test]
    fn late_recession_follows_the_matrix_time_constant() {
        let params = KarstParams {
            conduit_fraction: 0.4,
            conduit_k_days: 2.0,
            matrix_k_days: 60.0,
        };
        let mut state = KarstState {
            conduit: 5.0,
            matrix: 200.0,
        };
        let mut q = Vec::new();
        for _ in 0..400 {
            q.push(step(&params, &mut state, 0.0));
        }
        let ratio = q[399] / q[398];
        assert!(
            (ratio - (-1.0f64 / 60.0).exp()).abs() < 1e-4,
            "ratio {ratio}"
        );
    }

    #[test]
    fn conduits_make_the_spring_respond_faster() {
        let peak_day = |fraction: f64| {
            let params = KarstParams {
                conduit_fraction: fraction,
                ..KarstParams::default()
            };
            let mut state = KarstState::default();
            let q: Vec<f64> = (0..60)
                .map(|d| step(&params, &mut state, if d == 0 { 50.0 } else { 0.0 }))
                .collect();
            (q[0], q.iter().cloned().fold(0.0, f64::max))
        };
        let (first_fast, _) = peak_day(0.8);
        let (first_slow, _) = peak_day(0.05);
        assert!(first_fast > 5.0 * first_slow);
    }

    #[test]
    fn share_table_parses_quoted_classes_and_rejects_bad_shares() {
        let table = KarstShareTable::parse(
            "# comment\nclass,karst_share\ncarbonatic rock,1.0\n\"limestone, pelitic rock\",0.5\n",
        )
        .unwrap();
        assert_eq!(table.share("carbonatic rock"), 1.0);
        assert_eq!(table.share("limestone, pelitic rock"), 0.5);
        assert_eq!(table.share("paragneiss"), 0.0);
        assert!(KarstShareTable::parse("x,1.5\n").is_err());
    }
}
