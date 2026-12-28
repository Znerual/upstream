//! Daily water of every unit over a country run (`country run --unit-days-out DIR`), for the diagnosis of
//! flood peaks (`docs/research/flood-peaks.md`): what fell and melted, what the land gave to the river, and
//! what left the unit's reach. Little-endian `f32`, one row of all units per day: `rain.f32`, `melt.f32`
//! (snow and ice) and `runoff.f32` (into the reach, before its local store), mm over the unit, and
//! `outflow.f32`, m3/s.

use std::fs::File;
use std::io::{BufWriter, Write};

use upstream_sim::basin::BasinDay;

pub(crate) struct UnitDays {
    files: [BufWriter<File>; 4],
    area_km2: Vec<f64>,
}

impl UnitDays {
    pub(crate) fn new(dir: &str, area_km2: Vec<f64>) -> Result<Self, String> {
        std::fs::create_dir_all(dir).map_err(|e| format!("{dir}: {e}"))?;
        let open = |name: &str| {
            let path = format!("{dir}/{name}.f32");
            File::create(&path)
                .map(BufWriter::new)
                .map_err(|e| format!("{path}: {e}"))
        };
        Ok(Self {
            files: [
                open("rain")?,
                open("melt")?,
                open("runoff")?,
                open("outflow")?,
            ],
            area_km2,
        })
    }

    /// Adds one day of a basin that keeps the water ledger of its units (`Basin::record_units`).
    pub(crate) fn day(&mut self, d: &BasinDay) -> Result<(), String> {
        for (u, area) in self.area_km2.iter().enumerate() {
            let w = &d.units[u];
            // The ledger is in m3; 1 mm over 1 km2 is 1000 m3.
            let mm = 1.0 / (area * 1000.0);
            let row = [
                w.rain * mm,
                (w.snow_melt + w.ice_melt) * mm,
                d.unit_runoff_mm[u],
                d.outflow[u],
            ];
            for (file, value) in self.files.iter_mut().zip(row) {
                file.write_all(&(value as f32).to_le_bytes())
                    .map_err(|e| e.to_string())?;
            }
        }
        Ok(())
    }

    pub(crate) fn finish(mut self) -> Result<(), String> {
        self.files
            .iter_mut()
            .try_for_each(|f| f.flush().map_err(|e| e.to_string()))
    }
}
