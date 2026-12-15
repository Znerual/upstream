//! The reference ensemble of a preview ("without the action"), kept between previews.
//!
//! A preview compares two ensembles, with and without the action. Within a season the second one is
//! the same for every action the player looks at: the same state, weather and members. It is
//! half the time of a preview, so its bands are kept and only the ensemble with the action runs.
//!
//! What decides whether the kept bands still hold is the state itself: the SHA-256 of the whole
//! serialised basin (every field a save holds, `upstream_sim::snapshot`), the weather and the
//! configuration of the ensemble. A changed law, a finished project or a new season therefore
//! gives another key without any place in the code having to announce it.

use std::sync::{Arc, Weak};

use sha2::{Digest, Sha256};
use upstream_sim::basin::Basin;
use upstream_sim::observe::ensemble::{Band, Ensemble, EnsembleConfig, Target};
use upstream_sim::snapshot::Snapshot;

use crate::preview_weather::PreviewYears;

/// The targets of every reference ensemble: those of all previews, and the highest and lowest flow
/// of every unit, so that the bands serve an action in any unit.
pub fn targets(outlet: usize, units: usize) -> Vec<Target> {
    let mut t = vec![Target::Discharge(outlet), Target::Shortage];
    t.extend((0..units).map(Target::PeakDischarge));
    t.extend((0..units).map(Target::LowDischarge));
    t
}

/// What a reference ensemble was computed from.
#[derive(Clone, Debug)]
pub struct Key {
    state: [u8; 32],
    /// The years of the weather: kept weakly, so that the key holds no weather in memory, while the
    /// address stays reserved and cannot name other years.
    weather: Weak<PreviewYears>,
    config: String,
}

impl Key {
    /// `None` where the state cannot be serialised: the ensemble then simply runs again.
    pub fn new(basin: &Basin, weather: &Arc<PreviewYears>, cfg: &EnsembleConfig) -> Option<Self> {
        let mut out = std::io::BufWriter::with_capacity(1 << 16, Sha256::new());
        rmp_serde::encode::write(&mut out, &basin.capture()).ok()?;
        Some(Self {
            state: out.into_inner().ok()?.finalize().into(),
            weather: Arc::downgrade(weather),
            config: format!("{cfg:?}"),
        })
    }
}

impl PartialEq for Key {
    fn eq(&self, o: &Self) -> bool {
        self.state == o.state && self.config == o.config && self.weather.ptr_eq(&o.weather)
    }
}

/// The bands of the last reference ensemble.
#[derive(Clone, Debug, Default)]
pub struct PreviewBase {
    kept: Option<(Key, Vec<Vec<Band>>)>,
}

impl PreviewBase {
    pub fn get(&self, key: Option<&Key>) -> Option<Vec<Vec<Band>>> {
        let (k, bands) = self.kept.as_ref()?;
        (Some(k) == key).then(|| bands.clone())
    }

    pub fn keep(&mut self, key: Option<Key>, ensemble: &Ensemble) {
        self.kept = key.map(|k| (k, ensemble.bands.clone()));
    }
}
