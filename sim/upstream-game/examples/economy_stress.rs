//! Stress sweep of the economic parameters and links on the Austrian tables:
//! sector sensitivities, the migration response, the population/labour link and the public
//! water-capital link. The scripted check of `docs/modules/society.md` and the validation entry
//! 2026-12-21-12. Run: `cargo run --release -p upstream-game --example economy_stress`.

use std::path::Path;

use upstream_game::data::Config;
use upstream_game::economy::{
    self, EconomyState, potential_parts, step_population_link, step_water_capital,
};
use upstream_game::population_path::PopulationPath;
use upstream_game::state::CountryState;
use upstream_game::summary::SeasonSummary;
use upstream_sim::water_use::allocate::Sector;

fn at_year(st: &mut CountryState, year: i32) {
    st.season = ((year - st.start_year) as u32) * 4;
}

fn main() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let cfg = Config::load(&root.join("regions/common"), &root.join("regions/austria")).unwrap();
    let g = cfg.gdp.as_ref().expect("Austrian GDP series");
    let start = g.projection_start_year();
    println!(
        "GDP projection starts {start}; population link reference growth {:.3} %, elasticity {:.2}; water capital elasticity {:.2}, depreciation {:.3}/yr, initial {:.0} EUR/person",
        100.0 * cfg.rules.economy.reference_population_growth_annual,
        cfg.rules.economy.population_elasticity,
        cfg.rules.water_capital.elasticity,
        cfg.rules.water_capital.depreciation_annual,
        cfg.rules.water_capital.initial_eur_per_person,
    );

    // 1. Sector sensitivities: full shortage and half shortage.
    let mut full = SeasonSummary::calm(9.0e6);
    for &s in &Sector::ALL {
        full.delivered_m3[s as usize] = 0.0;
    }
    let base = economy::output_gap(&cfg, &full);
    println!("sector output gap, full shortage: {:.4}", base);
    for scale in [0.5, 1.0, 2.0] {
        let mut c = cfg.clone();
        c.rules.economy.sensitivity_household *= scale;
        c.rules.economy.sensitivity_livestock *= scale;
        c.rules.economy.sensitivity_industry *= scale;
        c.rules.economy.sensitivity_energy *= scale;
        c.rules.economy.sensitivity_agriculture *= scale;
        println!(
            "  sensitivity x{scale:.1}: full {:.4}, half {:.4}",
            economy::output_gap(&c, &full),
            0.5 * economy::output_gap(&c, &full)
        );
    }

    // 2. Migration response and the real migration scenario population.
    let m = &cfg
        .population
        .as_ref()
        .map(|p| p.settings.migration.clone())
        .unwrap_or_default();
    println!("migration factor (growth_dev rows, debt years columns 0/1/3/6):");
    for growth in [-0.05, -0.02, 0.0, 0.02, 0.05] {
        print!("  {growth:+.2}:");
        for debt in [0.0, 1.0, 3.0, 6.0] {
            print!(" {:.3}", m.factor(growth, debt));
        }
        println!();
    }
    let settings =
        std::fs::read_to_string(root.join("regions/austria/population_projection.toml")).unwrap();
    let table =
        std::fs::read_to_string(root.join("regions/austria/population_projection.csv")).unwrap();
    let parse = |scenario: &str| {
        let text = settings.replace("scenario = \"main\"", &format!("scenario = \"{scenario}\""));
        PopulationPath::parse(&text, &table).unwrap().unwrap()
    };
    let main_path = parse("main");
    let mig_path = parse("migration");
    for year in [2030, 2050, 2080] {
        println!(
            "  population {year}: main {:.0}, migration {:.0}",
            main_path.total_population_at(f64::from(year) + 0.5),
            mig_path.total_population_at(f64::from(year) + 0.5)
        );
    }
    for factor in [0.0, 0.6, 0.8, 1.0, 1.2, 1.5] {
        let pops = mig_path.dynamic_populations(2023, &[factor; 60]);
        let total = |year: i32| -> f64 { pops.values().map(|v| v[(year - 2023) as usize]).sum() };
        println!(
            "  migration factor {factor:.1}: 2050 {:.0}, 2080 {:.0}",
            total(2050),
            total(2080)
        );
    }

    // 3. Population/labour link on the GDP projection.
    for (name, path) in [("main", &main_path), ("migration", &mig_path)] {
        let mut st = CountryState::new(&cfg, 1);
        let base_pop = path.total_population_at(f64::from(start) - 0.5);
        at_year(&mut st, start);
        st.population = path.total_population_at(f64::from(start) + 0.5);
        st.economy.last_population_year = start - 1;
        st.economy.last_population = base_pop;
        step_population_link(&cfg, &mut st);
        for year in (start + 1)..=2080 {
            at_year(&mut st, year);
            st.population = path.total_population_at(f64::from(year) + 0.5);
            step_population_link(&cfg, &mut st);
        }
        let (potential, _) = potential_parts(&cfg, &st);
        let pop_start = path.total_population_at(f64::from(start) + 0.5);
        let head_start = g.at(f64::from(start) + 0.125) / pop_start;
        let head_end = potential / st.population;
        println!(
            "population link {name}: factor {:.4}, potential 2080 {:.0} (series {:.0}), GDP per head 2080/2028 {:.3}",
            st.economy.population_factor,
            potential,
            g.at(2080.125),
            head_end / head_start,
        );
    }

    // 4. Public water-capital link with no, moderate and high investment.
    let pop = main_path.total_population_at(2028.5);
    for annual_investment in [0.0, 500.0, 1000.0] {
        let mut st = CountryState::new(&cfg, 1);
        st.economy = EconomyState::default();
        let mut s = SeasonSummary::calm(pop);
        s.costs.supply_connected = pop;
        for year in start..=2080 {
            at_year(&mut st, year);
            st.population = main_path.total_population_at(f64::from(year) + 0.5);
            for season in 0..4 {
                st.season = ((year - st.start_year) as u32) * 4 + season;
                step_water_capital(&cfg, &mut st, &s, annual_investment / 4.0);
            }
        }
        println!(
            "public capital, investment {annual_investment:.0} MEUR/yr: stock 2080 {:.0} MEUR, factor {:.4}",
            st.economy.water_capital_meur, st.economy.public_capital_factor
        );
    }
}
