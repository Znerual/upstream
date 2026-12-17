//! What river restoration and land given back to the river change in the surveyed pressures of a reach
//! (`docs/modules/river-restoration.md`).
//!
//! A restoration work widens the bed, takes out bank protection and lets the river shift again (open
//! country) or structures the bed inside the old profile (towns). It acts on the terms of the combined
//! pressure index that describe bank and bed: the straightened reaches, the built banks and bed and,
//! in part, the built-up corridor, whose weight holds the town itself as well as its banks. Reaches
//! above a weir and piped reaches stay as they are. The biology answers less than the morphology and
//! later ([`RestorationParams::response_share`], [`RestorationParams::response_years`]).

use super::Survey;

/// Parameters of the response (`[restoration]` of `regions/common/landscape.toml`, sources there).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RestorationParams {
    /// Share of the altered free-flowing river that can be restored at all.
    pub max_share: f64,
    /// Part of the pressure of a built-up corridor that its banks and bed carry, 0 to 1.
    pub town_bank_share: f64,
    /// Share of the pressure removed that the status follows, 0 to 1.
    pub response_share: f64,
    /// Years until the animals and plants have followed.
    pub response_years: f64,
    /// Width of the corridor the survey looks at, both sides together, m.
    pub corridor_width_m: f64,
}

impl RestorationParams {
    /// Share of the response reached `seasons` seasons after the end of the works: a straight line to
    /// [`RestorationParams::response_years`].
    pub fn grown(&self, seasons: u32) -> f64 {
        if self.response_years <= 0.0 {
            return 1.0;
        }
        (f64::from(seasons) / 4.0 / self.response_years).min(1.0)
    }
}

fn share(a: f64, b: f64) -> f64 {
    if b > 0.0 {
        (a / b).clamp(0.0, 1.0)
    } else {
        0.0
    }
}

impl Survey {
    /// Share of the river with a straightened bed, built banks (classes 3 and 4 of the regional
    /// survey) or a built-up corridor. The three are added, as if they never lay on the same reach: an
    /// upper bound, so a work is priced for each of them.
    fn altered_share(&self) -> f64 {
        (share(self.straight_km, self.sinuosity_km)
            + share(self.morph_km[2] + self.morph_km[3], self.river_km)
            + self.town_share())
        .min(1.0)
    }

    /// Built-up share of the corridor.
    pub fn town_share(&self) -> f64 {
        share(self.urban_km, self.corridor_km)
    }

    /// Length of river with altered banks or bed, km.
    pub fn altered_km(&self) -> f64 {
        self.river_km * self.altered_share()
    }

    /// Part of a restored kilometre that lies in a town.
    pub fn town_part(&self) -> f64 {
        share(self.town_share(), self.altered_share())
    }

    /// Length that can be restored, km: the altered river outside the impounded reaches, times the
    /// share with room for it.
    pub fn restorable_km(&self, p: &RestorationParams) -> f64 {
        let flowing = 1.0 - share(self.impounded_km, self.river_km);
        p.max_share * flowing * self.altered_km()
    }

    /// Takes `km` of restored river (already scaled by its age and condition) out of the pressures
    /// on bank and bed.
    pub fn restore_river(&mut self, km: f64, p: &RestorationParams) {
        let cut = p.response_share * share(km.min(self.restorable_km(p)), self.altered_km());
        self.straight_km *= 1.0 - cut;
        for k in 2..4 {
            let moved = cut * self.morph_km[k];
            self.morph_km[k] -= moved;
            self.morph_km[1] += moved;
        }
        self.urban_km *= 1.0 - cut * p.town_bank_share;
    }

    /// Gives `hectares` of the corridor back to the river (reconnected floodplain, room for a wider
    /// bed) and `strip_share` of the width to strips of trees and grass: that share of the fields of
    /// the corridor is no longer farmed.
    pub fn return_land(&mut self, hectares: f64, strip_share: f64, p: &RestorationParams) {
        let corridor_ha = self.corridor_km * p.corridor_width_m / 10.0;
        let land = (share(hectares, corridor_ha) + strip_share.clamp(0.0, 1.0)).min(1.0);
        self.arable_km *= 1.0 - p.response_share * land;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn params() -> RestorationParams {
        RestorationParams {
            max_share: 0.8,
            town_bank_share: 0.3,
            response_share: 0.5,
            response_years: 6.0,
            corridor_width_m: 200.0,
        }
    }

    fn river() -> Survey {
        Survey {
            river_km: 10.0,
            fish_km: 10.0,
            impounded_km: 2.0,
            sinuosity_km: 8.0,
            straight_km: 2.0,
            corridor_km: 10.0,
            urban_km: 2.0,
            arable_km: 5.0,
            morph_km: [3.0, 1.0, 1.0, 1.0, 1.0],
            ..Survey::default()
        }
    }

    #[test]
    fn only_the_altered_free_flowing_river_can_be_restored() {
        let (s, p) = (river(), params());
        // A quarter straight, a fifth built, a fifth in town.
        assert!((s.altered_km() - 6.5).abs() < 1e-12);
        assert!((s.restorable_km(&p) - 0.8 * 0.8 * 6.5).abs() < 1e-12);
        assert!((s.town_part() - 0.2 / 0.65).abs() < 1e-12);
        assert_eq!(Survey::default().restorable_km(&p), 0.0);
    }

    #[test]
    fn a_restoration_lowers_the_bank_terms_by_the_response_and_leaves_pipes_and_weirs() {
        let (mut s, p) = (river(), params());
        s.restore_river(3.25, &p);
        // Half of the altered river, half of the response.
        assert!((s.straight_km - 1.5).abs() < 1e-12);
        assert!((s.morph_km[2] - 0.75).abs() < 1e-12 && (s.morph_km[1] - 1.5).abs() < 1e-12);
        assert!((s.morph_km.iter().sum::<f64>() - 7.0).abs() < 1e-12);
        assert_eq!(s.morph_km[4], 1.0);
        assert!((s.urban_km - 2.0 * (1.0 - 0.25 * 0.3)).abs() < 1e-12);
        assert_eq!((s.impounded_km, s.arable_km), (2.0, 5.0));
        // More than the limit gives the limit; nothing turns negative.
        let (mut a, mut b) = (river(), river());
        a.restore_river(1e9, &p);
        b.restore_river(river().restorable_km(&p), &p);
        assert_eq!(a, b);
        assert!(a.straight_km > 0.0 && a.urban_km > 0.0);
        let mut none = Survey::default();
        none.restore_river(5.0, &p);
        assert_eq!(none, Survey::default());
    }

    #[test]
    fn land_given_back_is_no_longer_farmed() {
        let (mut s, p) = (river(), params());
        s.return_land(50.0, 0.1, &p); // a quarter of the 200 ha and a tenth of the width
        assert!((s.arable_km - 5.0 * (1.0 - 0.5 * 0.35)).abs() < 1e-12);
        s.return_land(1e9, 1.0, &p);
        assert!(s.arable_km > 0.0);
    }

    #[test]
    fn the_response_grows_to_its_full_size_over_the_years() {
        let p = params();
        assert_eq!(p.grown(0), 0.0);
        assert_eq!(p.grown(12), 0.5);
        assert_eq!(p.grown(24), 1.0);
        assert_eq!(p.grown(400), 1.0);
    }
}
