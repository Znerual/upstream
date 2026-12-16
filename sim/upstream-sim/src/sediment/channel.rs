//! Supply of loose material to the channels.
//!
//! The channel erosion of the transport step takes a share of the unused transport capacity, as if the
//! bed and banks held any amount of fine material (SWAT 2009 theoretical documentation, section
//! 7:2.2.1). Mountain channels are mostly limited by supply instead: banks, side slopes and tributary
//! fans hand them a certain amount of fines a year, floods carry it off, and the next flood finds an
//! armoured bed until the store has filled again (Hassan, Church, Lisle, Brardinoni, Benda and Grant
//! 2005, Journal of the American Water Resources Association 41, 853-876, on the sediment stores of
//! small forested mountain catchments; Church and Slaymaker 1989, Nature 337, 452-454, on yields set by the stores of the
//! valleys). The supply grows with the stream length and the rock ([`UnitFactors::lithology_factor`]).

use super::UnitFactors;

/// Yearly supply of fines to the streams and the size of their store.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ChannelSupply {
    /// Supply per km of stream at lithology factor 1, t per km and year; 0: unlimited.
    pub t_per_km_year: f64,
    /// Size of the store, years of supply.
    pub stock_years: f64,
}

impl Default for ChannelSupply {
    fn default() -> Self {
        Self {
            t_per_km_year: 0.0,
            stock_years: 2.0,
        }
    }
}

impl ChannelSupply {
    fn limited(&self) -> bool {
        self.t_per_km_year > 0.0
    }

    /// Supply of a unit, t per year.
    pub fn yearly_t(&self, unit: &UnitFactors) -> f64 {
        self.t_per_km_year * unit.stream_km * unit.lithology_factor
    }

    /// A day's supply into the stores, up to their size; they start full.
    pub fn refill(&self, stock_t: &mut Vec<f64>, yearly_t: &[f64]) {
        let full = |s: f64| s * self.stock_years.max(0.0);
        if stock_t.len() != yearly_t.len() {
            *stock_t = yearly_t.iter().map(|s| full(*s)).collect();
        }
        for (stock, s) in stock_t.iter_mut().zip(yearly_t) {
            *stock = (*stock + s / 365.25).min(full(*s));
        }
    }

    /// Takes the `wanted` tonnes from a store, as far as they are there.
    pub fn take(&self, stock_t: &mut f64, wanted: f64) -> f64 {
        if !self.limited() {
            return wanted;
        }
        let taken = wanted.min(*stock_t).max(0.0);
        *stock_t -= taken;
        taken
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_flood_empties_the_store_and_the_years_fill_it() {
        let s = ChannelSupply {
            t_per_km_year: 100.0,
            ..ChannelSupply::default()
        };
        let unit = UnitFactors {
            lithology_factor: 1.5,
            stream_km: 10.0,
            ..UnitFactors::default()
        };
        let yearly = [s.yearly_t(&unit)];
        assert!((yearly[0] - 1500.0).abs() < 1e-9);
        let mut stock = Vec::new();
        s.refill(&mut stock, &yearly);
        assert_eq!(stock, vec![3000.0]);
        assert_eq!(s.take(&mut stock[0], 5000.0), 3000.0);
        assert_eq!(s.take(&mut stock[0], 5000.0), 0.0);
        for _ in 0..365 {
            s.refill(&mut stock, &yearly);
        }
        assert!((stock[0] - 1500.0 * 365.0 / 365.25).abs() < 1e-6);
        assert_eq!(s.take(&mut stock[0], 100.0), 100.0);
    }

    #[test]
    fn without_a_supply_the_channel_is_unlimited() {
        let free = ChannelSupply::default();
        assert_eq!(free.take(&mut 0.0, 7.0), 7.0);
    }
}
