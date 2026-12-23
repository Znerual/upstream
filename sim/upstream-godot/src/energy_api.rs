//! Energy of the front end (`frontend/scripts/energy.gd`): the electricity mix of the last
//! seasons (`upstream_game::energy`), the national hydropower of the simulation (`hydro.rs`) and
//! the energy laws in force, for the Energy window, the season report and the charts.

use godot::prelude::*;

use crate::actions_api::UpstreamActions;
use crate::power_parks::ParkKind;

fn packed(v: impl Iterator<Item = f64>) -> PackedFloat64Array {
    PackedFloat64Array::from(v.collect::<Vec<f64>>().as_slice())
}

#[godot_api(secondary)]
impl UpstreamActions {
    /// The energy system: `available`; `mix` of the last season (`year`, `season`, GWh of
    /// `demand`, `hydro`, `hydro_ref`, `wind_solar`, `biomass`, `thermal`, `net_imports`,
    /// `pumped`, Mt of `power` and `power_base`, `import_mt`, `carbon_price` EUR/t, `price_index`,
    /// `import_share`, `renewable_share`, `coal_share`, `gas_share`); `hydro` of the last season
    /// (`national`, `reference`, `package`, `small`, `rest`, `player`, GWh, `river_stress`,
    /// `loss_share`, `peak_shift`); `history` of the seasons played as arrays (`t`: year plus
    /// season / 4, GWh per source, `power_mt`, `power_base_mt`, `hydro_ref`); `multiplier` and
    /// `nonpower_cut` the climate layer applies; `parks_available` and the capacity (MW) and last
    /// season's generation (GWh) of the player's parks (`park_wind_mw`, `park_solar_gwh`, ...); `programme_gwh_year` of the renewables programme.
    #[func]
    fn energy_status(&self) -> VarDictionary {
        let mut d = VarDictionary::new();
        let Some(c) = self.campaign.as_ref() else {
            d.set("available", false);
            return d;
        };
        let st = c.state();
        d.set("available", c.config().energy.is_some());
        if let Some(m) = st.energy.last() {
            let mut x = VarDictionary::new();
            x.set("year", m.year as i64);
            x.set("season", m.season_in_year as i64);
            x.set("demand", m.demand_gwh);
            x.set("hydro", m.hydro_gwh);
            x.set("hydro_ref", m.hydro_ref_gwh);
            x.set("wind_solar", m.wind_solar_gwh);
            x.set("biomass", m.biomass_gwh);
            x.set("thermal", m.thermal_gwh);
            x.set("net_imports", m.net_imports_gwh);
            x.set("pumped", m.pumped_gwh);
            x.set("power", m.power_mt);
            x.set("power_base", m.power_base_mt);
            x.set("import_mt", m.import_mt);
            x.set("carbon_price", m.carbon_price);
            x.set("price_index", m.price_index);
            x.set("import_share", m.import_share);
            x.set("renewable_share", m.renewable_share);
            x.set("coal_share", m.fuels.hard_coal + m.fuels.lignite);
            x.set("gas_share", m.fuels.gas);
            d.set("mix", &x);
        }
        if let Some(h) = c.hydro.as_ref().and_then(|h| h.last.as_ref()) {
            let mut x = VarDictionary::new();
            x.set("national", h.national_gwh);
            x.set("reference", h.national_ref_gwh);
            x.set("package", h.package_gwh);
            x.set("small", h.small_gwh);
            x.set("rest", h.rest_gwh);
            x.set("player", h.player_gwh);
            x.set("river_stress", h.river_stress);
            x.set("loss_share", h.loss_share);
            x.set("peak_shift", h.peak_shift_gwh);
            d.set("hydro", &x);
        }
        // Wind and solar parks: whether the game offers them, and what runs.
        d.set("parks_available", c.parks_available());
        // Large outages: whether the game has them, and with them the works against their effect on the water.
        d.set("outages_available", c.outages().is_some());
        let mw = |kind| -> f64 {
            c.parks()
                .iter()
                .filter(|p| p.kind == kind)
                .map(|p| p.mw)
                .sum()
        };
        d.set("park_wind_mw", mw(ParkKind::Wind));
        d.set("park_solar_mw", mw(ParkKind::Solar));
        if let Some(h) = st.energy.last().and_then(|m| m.hourly.as_ref()) {
            d.set("park_wind_gwh", h.park_wind_gwh);
            d.set("park_solar_gwh", h.park_pv_gwh);
        }
        let hist = c.energy_history();
        let mut h = VarDictionary::new();
        h.set(
            "t",
            &packed(
                hist.iter()
                    .map(|m| f64::from(m.year) + m.season_in_year as f64 / 4.0),
            ),
        );
        h.set("hydro", &packed(hist.iter().map(|m| m.hydro_gwh)));
        h.set("hydro_ref", &packed(hist.iter().map(|m| m.hydro_ref_gwh)));
        h.set("wind_solar", &packed(hist.iter().map(|m| m.wind_solar_gwh)));
        h.set("biomass", &packed(hist.iter().map(|m| m.biomass_gwh)));
        h.set("thermal", &packed(hist.iter().map(|m| m.thermal_gwh)));
        h.set(
            "net_imports",
            &packed(hist.iter().map(|m| m.net_imports_gwh)),
        );
        h.set("demand", &packed(hist.iter().map(|m| m.demand_gwh)));
        h.set("power_mt", &packed(hist.iter().map(|m| m.power_mt)));
        h.set(
            "power_base_mt",
            &packed(hist.iter().map(|m| m.power_base_mt)),
        );
        d.set("history", &h);
        let em = c.inputs().energy_emissions;
        d.set("nonpower_cut", em.nonpower_cut);
        d.set("delta_power_mt", em.delta_power_mt);
        d.set("programme_gwh_year", st.energy.programme_gwh_year);
        d
    }
}
