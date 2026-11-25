//! Hazards of the front end (`docs/modules/hazards.md`): whether the river-ice and
//! mass-movement triggers run, the damaging events of the campaign and the record of a unit.

use godot::prelude::*;

use crate::actions_api::UpstreamActions;

#[godot_api(secondary)]
impl UpstreamActions {
    /// `available`; `hits` of the campaign, newest first (array of dictionaries: `year`, `month`,
    /// `unit`, `kind` name, `magnitude` (ice cm, rain or snow mm), `repair` million EUR);
    /// `repair_total` million EUR; `protected` units.
    #[func]
    fn hazard_status(&self) -> VarDictionary {
        let mut d = VarDictionary::new();
        let Some(h) = self.campaign.as_ref().and_then(|c| c.hazards.as_ref()) else {
            d.set("available", false);
            return d;
        };
        d.set("available", true);
        let mut hits = VarArray::new();
        for x in h.hits.iter().rev().take(40) {
            let mut r = VarDictionary::new();
            r.set("year", x.year as i64);
            r.set("month", x.month as i64);
            r.set("unit", x.unit as i64);
            r.set("kind", x.kind.name());
            r.set("magnitude", x.magnitude);
            r.set("repair", x.repair_meur);
            hits.push(&r.to_variant());
        }
        d.set("hits", &hits);
        d.set(
            "repair_total",
            h.hits.iter().map(|x| x.repair_meur).sum::<f64>(),
        );
        let protected: PackedInt64Array = h
            .protected
            .iter()
            .enumerate()
            .filter(|(_, p)| **p)
            .map(|(u, _)| u as i64)
            .collect();
        d.set("protected", &protected);
        d
    }
}
