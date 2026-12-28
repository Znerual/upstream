//! Saved campaigns on the synthetic basin: a loaded campaign goes on bit for bit, and damaged
//! or foreign files are refused. The same comparison on exported packages, in a new process and
//! on both computing paths: `cargo run --release --bin save_check` (`docs/modules/save.md`).

use super::landscape_tests::{Fixture, campaign_with_package};
use super::tests::package;
use super::*;
use crate::save::{self, Origin};
use upstream_sim::snapshot::{Snapshot, debug_hash};

const ALL: [&str; 10] = [
    "landcover",
    "wetlands",
    "wetland-potential",
    "wetland-peat",
    "sediment",
    "waterbodies",
    "glaciers",
    "boundaries",
    "quality",
    "irrigation",
];

pub(super) fn pack(c: &Campaign, g: &Game) -> save::Packed {
    save::pack(
        c,
        g,
        &Origin::default(),
        "My save",
        "Test basin",
        "{\"a\":1}",
    )
    .unwrap()
}

/// A campaign with every landscape layer, orders under construction and an open plan.
fn played(fixture: &Fixture) -> (Campaign, Game) {
    let (mut c, mut g) = campaign_with_package(fixture, 1.5, package(8));
    let wells = Action::Wells {
        unit: 1,
        capacity_m3d: 900.0,
    };
    c.plan(&g, wells.clone()).unwrap();
    c.plan_policy("env_flow", 0.2, None).unwrap();
    for _ in 0..5 {
        c.advance(&mut g).unwrap();
    }
    c.plan(&g, wells).unwrap();
    c.plan_policy("tariff", 1.2, None).unwrap();
    c.plan_maintenance_level(0.8);
    (c, g)
}

fn fixed(c: &Campaign, g: &Game) -> Vec<(String, u64)> {
    let mut out = Vec::new();
    c.fixed("campaign", &mut out);
    g.fixed("game", &mut out);
    out
}

#[test]
fn a_loaded_campaign_goes_on_bit_for_bit() {
    let fixture = Fixture::new("save-continue", &ALL);
    let (mut c, mut g) = played(&fixture);
    let bytes = pack(&c, &g).encode().unwrap();
    let (header, saved) = save::decode(&bytes).unwrap();
    assert_eq!((header.units, header.seasons_played), (4, 5));
    assert_eq!(header.planned, 3);
    assert_eq!(header.label, "My save");
    assert_eq!(saved.frontend, "{\"a\":1}");

    let (mut c2, mut g2) = campaign_with_package(&fixture, 1.5, package(8));
    let fresh = fixed(&c2, &g2);
    saved.restore(&mut c2, &mut g2).unwrap();
    assert!(
        pack(&c2, &g2).state() == pack(&c, &g).state(),
        "the loaded state equals the saved one"
    );
    let changed = |c: &Campaign, g: &Game| -> Vec<String> {
        let now = fixed(c, g);
        assert_eq!(now.len(), fresh.len());
        let pairs = now.into_iter().zip(&fresh);
        pairs.filter(|(a, b)| a != *b).map(|(a, _)| a.0).collect()
    };
    // A field listed as static data that the game changes would be lost by a save.
    assert_eq!(changed(&c, &g), Vec::<String>::new());
    let bits = |r: &crate::game::SeasonReport| -> Vec<Vec<u64>> {
        let days = &r.daily_unit_outflow_m3s;
        days.iter()
            .map(|d| d.iter().map(|q| q.to_bits()).collect())
            .collect()
    };
    for season in 0..6 {
        let a = bits(&c.advance(&mut g).unwrap().report);
        let b = bits(&c2.advance(&mut g2).unwrap().report);
        if let Some(day) = (0..a.len()).find(|d| a[*d] != b[*d]) {
            panic!("outflow differs from season {season}, day {day}");
        }
    }
    assert!(pack(&c2, &g2).state() == pack(&c, &g).state());
    assert_eq!(debug_hash(&g2.facts), debug_hash(&g.facts));
    assert_eq!(changed(&c, &g), Vec::<String>::new());
}

/// Saves `c`, puts the state into a new campaign and returns it with the header.
fn reloaded(c: &Campaign, g: &Game) -> (save::SaveHeader, Campaign, Game) {
    let bytes = pack(c, g).encode().unwrap();
    let (header, saved) = save::decode(&bytes).unwrap();
    let (mut c2, mut g2) = super::tests::campaign();
    saved.restore(&mut c2, &mut g2).unwrap();
    (header, c2, g2)
}

#[test]
fn a_run_keeps_its_mode_its_end_and_its_free_play() {
    use upstream_game::modes::{Mode, Phase, RunSetup, RunState, SandboxLevers};
    let (mut c, mut g) = super::tests::campaign();
    c.set_run_state(RunState::new(RunSetup {
        end_year: 2000,
        ..RunSetup::default()
    }));
    c.state.next_election_season = 10_000;
    c.advance(&mut g).unwrap();
    let (header, mut c, mut g) = reloaded(&c, &g);
    assert_eq!((header.run.end_year, header.over), (2000, false));
    assert_eq!(c.run().state.samples.len(), 1, "the score history is saved");
    for _ in 0..2 {
        c.advance(&mut g).unwrap();
    }
    let (header, mut c, mut g) = reloaded(&c, &g);
    assert!(header.over, "Continue skips a finished run");
    assert_eq!(c.run().state.phase, Phase::Ended);
    assert!(c.run().state.end.is_some());
    assert!(c.advance(&mut g).is_err(), "a loaded end stays an end");
    c.continue_free_play(&mut g).unwrap();
    let (header, mut c, mut g) = reloaded(&c, &g);
    assert!(!header.over);
    c.advance(&mut g).unwrap();
    assert_eq!(c.run().state.phase, Phase::FreePlay);

    let levers = SandboxLevers {
        demand_factor: 1.5,
        free_money: true,
        ..SandboxLevers::default()
    };
    let (mut c, mut g) = super::tests::campaign();
    c.set_run_state(RunState::new(RunSetup {
        mode: Mode::Sandbox,
        ..RunSetup::default()
    }));
    assert!(c.set_levers(&mut g, &levers));
    c.advance(&mut g).unwrap();
    let (header, mut c2, mut g2) = reloaded(&c, &g);
    assert_eq!(header.run_name, "Sandbox, no score");
    assert_eq!(c2.run().state.setup.levers, levers);
    c.advance(&mut g).unwrap();
    c2.advance(&mut g2).unwrap();
    assert!(pack(&c2, &g2).state() == pack(&c, &g).state());
}

#[test]
fn damaged_files_are_refused() {
    let fixture = Fixture::new("save-damaged", &["landcover"]);
    let (c, g) = played(&fixture);
    let bytes = pack(&c, &g).encode().unwrap();
    assert!(save::decode(&bytes).is_ok());
    for n in [0, 7, 15, 40, bytes.len() / 2, bytes.len() - 1] {
        assert!(save::decode(&bytes[..n]).is_err(), "cut to {n} bytes");
    }
    for at in (0..bytes.len()).step_by(bytes.len() / 60) {
        let mut b = bytes.clone();
        b[at] ^= 0x10;
        assert!(save::decode(&b).is_err(), "byte {at} changed");
    }
    let mut newer = bytes.clone();
    newer[8] = 99;
    let e = save::decode(&newer).err().unwrap();
    assert!(e.contains("format 99"), "{e}");
    let e = save::decode(b"a text file that is long enough")
        .err()
        .unwrap();
    assert!(e.contains("not a save"), "{e}");
}

#[test]
fn a_save_is_written_whole_and_its_header_read_alone() {
    let fixture = Fixture::new("save-file", &["landcover"]);
    let (c, g) = played(&fixture);
    let dir = std::env::temp_dir().join(format!("upstream-save-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let path = dir.join("saves").join("slot.upsave");
    let packed = pack(&c, &g);
    let bytes = packed.write(&path).unwrap();
    assert_eq!(bytes, std::fs::metadata(&path).unwrap().len());
    assert_eq!(save::read_header(&path).unwrap(), packed.header);
    assert_eq!(packed.write(&path).unwrap(), bytes, "overwrites");
    let names: Vec<_> = std::fs::read_dir(dir.join("saves")).unwrap().collect();
    assert_eq!(names.len(), 1, "no temporary file stays");
    let whole = std::fs::read(&path).unwrap();
    std::fs::write(&path, &whole[..whole.len() - 5]).unwrap();
    assert!(save::read_header(&path).is_err(), "a cut file");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_save_of_another_structure_is_refused() {
    let fixture = Fixture::new("save-structure", &ALL);
    let (c, g) = played(&fixture);
    let bytes = pack(&c, &g).encode().unwrap();
    let restore = |c: &mut Campaign, g: &mut Game| {
        let (_, saved) = save::decode(&bytes).unwrap();
        saved.restore(c, g).unwrap_err()
    };
    // Fewer layers.
    let other = Fixture::new("save-structure-less", &["landcover"]);
    let (mut c2, mut g2) = campaign_with_package(&other, 1.5, package(8));
    let e = restore(&mut c2, &mut g2);
    assert!(e.contains("does not fit this package"), "{e}");
    // A longer weather record than when the save was made.
    let (mut c2, mut g2) = campaign_with_package(&fixture, 1.5, package(9));
    let e = restore(&mut c2, &mut g2);
    assert!(e.contains("weather record"), "{e}");
    // Other links between the units.
    let mut p = package(8);
    p.links.pop();
    let (mut c2, mut g2) = campaign_with_package(&fixture, 1.5, p);
    let e = restore(&mut c2, &mut g2);
    assert!(e.contains("other links"), "{e}");
}

#[test]
fn the_check_names_the_package_and_what_has_changed() {
    let fixture = Fixture::new("save-check", &["landcover"]);
    let (c, g) = played(&fixture);
    let regions = super::tests::regions();
    let dir = fixture.path();
    let origin = Origin::new(dir, &regions, "austria", 11);
    let header = save::pack(&c, &g, &origin, "x", "Test basin", "")
        .unwrap()
        .header;
    assert_eq!(
        save::check(&header, dir, &regions).unwrap(),
        Vec::<String>::new()
    );
    // The manifest only says who exported the package.
    std::fs::write(dir.join("manifest.json"), "{}").unwrap();
    assert!(save::check(&header, dir, &regions).unwrap().is_empty());
    std::fs::write(dir.join("units.csv"), "changed").unwrap();
    let warnings = save::check(&header, dir, &regions).unwrap();
    assert_eq!(warnings.len(), 1);
    assert!(warnings[0].contains("exported again"), "{warnings:?}");
    let e = save::check(&header, &dir.with_file_name("other-basin"), &regions).unwrap_err();
    assert!(e.contains("Test basin"), "{e}");
    let mut gpu = header.clone();
    gpu.compute = "gpu".into();
    assert!(save::path_warning(&gpu).is_some());
    assert!(save::path_warning(&header).is_none());
}

/// Tables of the economic model with two states and three products, as a package holds them.
pub(super) fn economy_package(name: &str) -> std::path::PathBuf {
    use upstream_game::economy2::cycle::{EQUATIONS, NAMES, SHOCKS};
    let dir = std::env::temp_dir().join(format!("upstream-economy-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("economy")).unwrap();
    let write = |file: &str, head: &str, rows: Vec<String>| {
        let text = format!("{head}\n{}\n", rows.join("\n"));
        std::fs::write(dir.join("economy").join(file), text).unwrap();
    };
    let products = ["A01", "C10-12", "F"];
    write(
        "states.csv",
        "code,name",
        vec!["3,East".into(), "4,Mid".into()],
    );
    let (mut cells, mut trade) = (Vec::new(), Vec::new());
    for s in [3, 4] {
        for p in products {
            cells.push(format!("{s},{p},100,60,1000,30,10,10,20,0"));
            for to in [3, 4] {
                let share = if s == to { 0.7 } else { 0.3 };
                trade.push(format!("{p},{s},{to},{share}"));
            }
        }
    }
    write(
        "cells.csv",
        "state,product,output_meur,value_added_meur,persons,consumption,investment,government,exports,other",
        cells,
    );
    write("trade.csv", "product,from,to,share", trade);
    write(
        "coefficients.csv",
        "supplier,buyer,coefficient",
        vec!["A01,C10-12,0.3".into(), "C10-12,F,0.1".into()],
    );
    let mut terms: Vec<String> = Vec::new();
    for (y, regressors) in &EQUATIONS {
        for (x, lag) in *regressors {
            let v = if x == y { 0.5 } else { 0.1 };
            terms.push(format!("{},{},{lag},{v}", NAMES[*y], NAMES[*x]));
        }
    }
    for c in ["consumption", "investment", "government", "exports"] {
        terms.push(format!("gdp,{c},0,0.25"));
    }
    write("cycle.csv", "equation,regressor,lag,coefficient", terms);
    let quarters = || (2000..2026).flat_map(|y| (1..=4).map(move |q| (y, q)));
    let row = |(y, q): (i32, i32), n: usize| {
        let wave: Vec<String> = (0..n)
            .map(|k| format!("{:.4}", (f64::from(4 * y + q) + k as f64).cos()))
            .collect();
        format!("{y}Q{q},{}", wave.join(","))
    };
    write(
        "residuals.csv",
        &format!("quarter,{}", NAMES[..SHOCKS].join(",")),
        quarters().map(|q| row(q, SHOCKS)).collect(),
    );
    let mean = format!("mean{}", ",0.4".repeat(NAMES.len()));
    write(
        "record.csv",
        &format!("quarter,{}", NAMES.join(",")),
        std::iter::once(mean)
            .chain(quarters().map(|q| row(q, NAMES.len())))
            .collect(),
    );
    write(
        "trend.csv",
        "year,potential_growth,population_growth",
        vec!["2025,0.8,0.2".into(), "2100,0.8,0.0".into()],
    );
    let ratios = [
        "equity,15,35,58",
        "cash,1,7,20",
        "operating_result,2,6,15",
        "bank_debt,0,18,41",
        "turnover,0.6,1.3,2.1",
        "material,30,45,58",
    ];
    let sections = ["C", "F"].iter();
    write(
        "firm_ratios.csv",
        "section,ratio,lower,median,upper",
        sections
            .flat_map(|s| ratios.iter().map(move |r| format!("{s},{r}")))
            .collect(),
    );
    write(
        "firms.csv",
        "id,name,product,state,share,basis,flag,revenue_meur,year,parent,source",
        vec!["T1,Test Foods,C10-12,3,0.2,revenue,,10,2024,,test".into()],
    );
    write(
        "world_companies.csv",
        "name,country,product,revenue_meur,year",
        vec!["Test Corp,US,C10-12,1000,2024".into()],
    );
    write(
        "unit_states.csv",
        "unit,state,persons,workplaces",
        (0..4)
            .map(|u| format!("{u},{},100,50", 3 + u / 2))
            .collect(),
    );
    dir
}

/// The test campaign with the tables of `package`, as `Campaign::load_run` attaches them.
fn with_economy(package: &std::path::Path) -> (Campaign, Game) {
    on_economy(super::tests::campaign(), package)
}

/// The same for another test campaign.
pub(super) fn on_economy(
    (mut c, g): (Campaign, Game),
    package: &std::path::Path,
) -> (Campaign, Game) {
    let e = c.cfg.economy2.as_mut().unwrap();
    // The small tables have no retail trade: farming pays for what the households buy.
    let rules = e.transport.as_mut().unwrap();
    rules.effect.households.value = "A01".into();
    e.attach(package).expect("the tables load");
    c.run.state.setup.economy = c.economy_model();
    (c, g)
}

/// A new campaign runs the economic model, its save says so, and the loaded campaign goes on bit for bit.
#[test]
fn a_new_campaign_keeps_the_economic_model_in_its_save() {
    let package = economy_package("new");
    let (mut c, mut g) = with_economy(&package);
    assert!(c.economy_model().is_on() && c.economy_note().is_empty());
    // Also before the first season, when the model has no state yet.
    let (header, saved) = save::decode(&pack(&c, &g).encode().unwrap()).unwrap();
    assert!(header.run.economy.is_on() && saved.economy_model(&header.run).is_on());
    for _ in 0..3 {
        c.advance(&mut g).unwrap();
    }
    assert!(c.state().economy2.is_some());
    let (header, saved) = save::decode(&pack(&c, &g).encode().unwrap()).unwrap();
    assert!(saved.economy_model(&header.run).is_on());
    // A save made with the model before the setup named it.
    let older = upstream_game::modes::RunSetup::before_the_modes();
    assert!(!older.economy.is_on() && saved.economy_model(&older).is_on());
    let (mut c2, mut g2) = with_economy(&package);
    saved.restore(&mut c2, &mut g2).unwrap();
    for _ in 0..3 {
        c.advance(&mut g).unwrap();
        c2.advance(&mut g2).unwrap();
    }
    assert!(pack(&c2, &g2).state() == pack(&c, &g).state());
    std::fs::remove_dir_all(&package).unwrap();
}

/// The tables of `economy_package` with a road between the two states that runs along the rivers of units 0 and 1.
pub(super) fn transport_package(name: &str) -> std::path::PathBuf {
    let package = economy_package(name);
    let links = package.join("transport");
    std::fs::create_dir_all(&links).unwrap();
    for (file, text) in [
        (
            "nodes.csv",
            "node,lon,lat,state,country,name\nA,14,48,3,AT,Atown\nB,15,48,4,AT,Btown\n",
        ),
        (
            "links.csv",
            "link,mode,from,to,km,hours,toll_eur,climb_m,extra_eur_t,abroad,access,protection_years,avalanche\n\
             road:A-B,road,A,B,100,1.25,0,0,0,0,all,1.01,0\nroad:A-B:slow,road,A,B,200,4,0,0,0,0,all,1000,0\n",
        ),
        (
            "link_units.csv",
            "link,unit,km,open_km,wet10,wet20,wet50,wet100,wet200,wet500\n\
             road:A-B,0,20,20,20,20,20,20,20,20\nroad:A-B,1,20,20,20,20,20,20,20,20\n",
        ),
        (
            "flows.csv",
            "layer,group,from,to,kt\nroad,4,A,B,900\nroad,4,B,A,900\n",
        ),
    ] {
        std::fs::write(links.join(file), text).unwrap();
    }
    package
}

/// The campaign on `transport_package`: every flow of the calm test country is a large flood.
pub(super) fn with_transport(package: &std::path::Path) -> (Campaign, Game) {
    let (mut c, g) = with_economy(package);
    c.flood_stats = vec![
        Some(upstream_game::summary::FloodFrequency {
            loc: 1e-9,
            scale: 1e-9,
            shape: 0.0
        });
        c.units()
    ];
    (c, g)
}

/// A river that floods the road between the two states: the season hands the flood over, the road closes, and a save in
/// the middle of it goes on bit for bit. The page and the line of the report wait for the years of the simulation.
#[test]
fn a_flood_closes_a_road_and_the_save_goes_on() {
    let package = transport_package("transport");
    let play = || with_transport(&package);
    let (mut c, mut g) = play();
    let mut closed = 0;
    for _ in 0..12 {
        c.advance(&mut g).unwrap();
        let report = c.last().unwrap().turn.economy2.as_ref().unwrap();
        let transport = report.transport.as_ref();
        closed += transport.map_or(0, |t| t.closed.len());
        assert!(
            c.last()
                .unwrap()
                .messages
                .iter()
                .all(|m| m.kind != "transport")
        );
        if closed > 0 {
            break;
        }
    }
    assert!(closed > 0, "no flood closed the road");
    closed_road_in_the_newspaper(&c, &g, &package);
    let (_, saved) = save::decode(&pack(&c, &g).encode().unwrap()).unwrap();
    let (mut c2, mut g2) = play();
    saved.restore(&mut c2, &mut g2).unwrap();
    for _ in 0..3 {
        c.advance(&mut g).unwrap();
        c2.advance(&mut g2).unwrap();
    }
    assert!(pack(&c2, &g2).state() == pack(&c, &g).state());
    std::fs::remove_dir_all(&package).unwrap();
}

/// Passenger travel on the same road and a railway beside it: the closed road costs its travellers time, a save goes on bit for bit, and
/// without its switch or its tables neither the season nor the save knows it.
#[test]
fn travellers_on_a_closed_road_and_the_save_goes_on() {
    use upstream_game::economy2::passengers;
    let package = transport_package("passengers");
    let play = |on: bool| {
        let (mut c, g) = with_transport(&package);
        let e = c.cfg.economy2.as_mut().unwrap();
        // The switch as it ships.
        assert!(e.passengers.is_none());
        if on {
            let text = include_str!("../../../../regions/common/passengers.toml");
            e.passengers = Some(passengers::rules::parse(text).unwrap());
            e.attach(&package).unwrap();
        }
        (c, g)
    };
    let travel = |c: &Campaign| {
        let r = c.last().unwrap().turn.economy2.clone().unwrap();
        r.passengers
    };
    // The switch without the tables.
    let (mut c, mut g) = play(true);
    c.advance(&mut g).unwrap();
    assert!(travel(&c).is_none());
    let without = pack(&c, &g).state().to_vec();
    let own = package.join("transport/passengers");
    std::fs::create_dir_all(&own).unwrap();
    for (file, text) in [
        (
            "links.csv",
            "link,mode,from,to,km,hours,own,heavy,kind,capacity,abroad,tunnel_km,main\n\
             road:A-B,road,A,B,100,1.25,20000,2000,count,80000,0,0,1\nroad:A-B:slow,road,A,B,200,4,900,50,rule,24000,0,0,0\n",
        ),
        (
            "pairs.csv",
            "market,from,to,car,rail,transit,car_km,rail_km,transit_km\nwork,A,B,900,0,100,100,0,100\nlong,A,B,500,0,50,100,0,100\n",
        ),
        (
            "openings.csv",
            "link,from,to,km,hours,trains,capacity,tunnel_km,year,season,opens,source\nrail:A-B,A,B,90,0.9,30,145,5,1990,0,yes,test\n",
        ),
        (
            "history.csv",
            "year,fuel,fare,trains\n2000,1,1,1\n2024,1,1,1\n",
        ),
    ] {
        std::fs::write(own.join(file), text).unwrap();
    }
    // The tables without the switch.
    let (mut c, mut g) = play(false);
    c.advance(&mut g).unwrap();
    assert!(travel(&c).is_none() && pack(&c, &g).state() == without);

    let (mut c, mut g) = play(true);
    let mut hours = 0.0;
    for _ in 0..12 {
        c.advance(&mut g).unwrap();
        let r = travel(&c).unwrap();
        assert!(r.km[0] > 0.0 && r.productivity == 1.0);
        hours += r.closure_hours;
        assert!(r.cost_meur.is_finite());
        if hours > 0.0 {
            break;
        }
    }
    assert!(hours > 0.0, "no closure reached the travellers");
    travel_in_the_report_and_the_newspaper(&c, &g);
    let (_, saved) = save::decode(&pack(&c, &g).encode().unwrap()).unwrap();
    let (mut c2, mut g2) = play(true);
    saved.restore(&mut c2, &mut g2).unwrap();
    for _ in 0..3 {
        c.advance(&mut g).unwrap();
        c2.advance(&mut g2).unwrap();
    }
    assert!(pack(&c2, &g2).state() == pack(&c, &g).state());
    std::fs::remove_dir_all(&package).unwrap();
}

/// The tickets as they ship, without the travel: a save from before them gets their laws, no ticket can be passed before its record, and a save
/// goes on bit for bit.
#[test]
fn the_tickets_join_an_older_save_and_wait_for_their_record() {
    use upstream_game::economy2::passengers;
    let package = transport_package("tickets");
    let own = package.join("transport/passengers");
    std::fs::create_dir_all(&own).unwrap();
    let region = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../regions/austria/passengers"
    );
    for file in [
        "tickets.csv",
        "state_tickets.csv",
        "state_passes.csv",
        "holders.csv",
        "history.csv",
    ] {
        std::fs::copy(std::path::Path::new(region).join(file), own.join(file)).unwrap();
    }
    let play = || {
        let (mut c, g) = with_transport(&package);
        let e = c.cfg.economy2.as_mut().unwrap();
        let text = include_str!("../../../../regions/common/passengers.toml");
        e.holders = Some(passengers::rules::parse(text).unwrap());
        e.attach(&package).unwrap();
        c.cfg.offer_tickets();
        (c, g)
    };
    let (mut c, mut g) = play();
    assert!(
        c.cfg.policy("national_ticket").is_some() && c.state().policy("national_ticket").is_none()
    );
    c.advance(&mut g).unwrap();
    assert!(c.state().year() < 2012, "{}", c.state().year());
    assert!(c.state().policy("national_ticket").is_some());
    let r = c.last().unwrap().turn.economy2.clone().unwrap();
    assert!(r.passengers.is_none() && r.holders.unwrap().tickets.is_none());
    let error = c.plan_policy("national_ticket", 400.0, None).unwrap_err();
    assert!(error.contains("nobody has counted"), "{error}");
    let (_, saved) = save::decode(&pack(&c, &g).encode().unwrap()).unwrap();
    let (mut c2, mut g2) = play();
    saved.restore(&mut c2, &mut g2).unwrap();
    for _ in 0..3 {
        c.advance(&mut g).unwrap();
        c2.advance(&mut g2).unwrap();
    }
    assert!(pack(&c2, &g2).state() == pack(&c, &g).state());
    std::fs::remove_dir_all(&package).unwrap();
}

/// A large loss of time has a line in the season report, and a new line of the plans its story in the season it opens.
fn travel_in_the_report_and_the_newspaper(c: &Campaign, g: &Game) {
    use crate::calendar::Date;
    let o = c.last().unwrap();
    let mut report = o.turn.economy2.clone().unwrap();
    let r = report.passengers.as_mut().unwrap();
    assert!(!r.trouble.is_empty());
    (r.closure_hours, r.slow_hours, r.fault_hours) = (0.4, 2.0, 0.1);
    assert!(c.travel_message(Some(&report)).is_none(), "a usual winter");
    report.passengers.as_mut().unwrap().slow_hours = 4.0;
    let text = c.travel_message(Some(&report)).unwrap().text;
    assert!(text.contains("4.5 million hours") && text.contains("slow lines"));
    let date = |year, month| Date {
        year,
        month,
        day: 1,
    };
    assert!(c.opening_news(Some(&report), date(1990, 3)).is_empty());
    let ids = c.opening_news(Some(&report), date(1989, 12));
    assert_eq!(ids, ["opening:A-B"]);
    report.passengers = None;
    assert!(c.travel_message(Some(&report)).is_none());
    assert!(c.opening_news(Some(&report), date(1989, 12)).is_empty());
    let page = super::news::FrontPage {
        year: 1990,
        season: crate::calendar::Season::Winter,
        ids,
    };
    let story = c.opening_story("opening:A-B", &page, true).unwrap();
    assert!(story.story.contains("90 km") && story.story.contains("54 minutes"));
    assert_eq!(
        (story.date.as_str(), story.link.as_str()),
        ("1989-12-14", "travel:rail:A-B")
    );
    assert_eq!(c.news_headline("opening:A-B").unwrap(), story.headline);
    assert!(c.news_headline("opening:none").is_none() && c.news_story(g, "opening:A-B").is_none());
}

/// The newspaper tells of the season just played when its closures cost much, and only in the years of the simulation.
fn closed_road_in_the_newspaper(c: &Campaign, g: &Game, package: &std::path::Path) {
    let o = c.last().unwrap();
    let mut report = o.turn.economy2.clone().unwrap();
    // The output of a season of 2028, which the threshold was set with.
    let output = 105_000.0;
    let news = |c: &Campaign, r: &upstream_game::economy2::Report| c.closure_news(Some(r), output);
    assert!(news(c, &report).is_empty(), "a year of the record");
    report.active = true;
    let mut losses = upstream_game::economy2::Losses::default();
    let mut cost = |r: &mut upstream_game::economy2::Report, meur| {
        losses.rest[upstream_game::economy2::shock::TRANSPORT] = meur;
        r.losses = Some(losses.clone());
    };
    cost(&mut report, 4.9);
    assert!(news(c, &report).is_empty(), "a small closure");
    cost(&mut report, 9.0);
    assert!(
        c.closure_news(Some(&report), 2.0 * output).is_empty(),
        "small in a larger economy"
    );
    cost(&mut report, 17.2);
    let ids = news(c, &report);
    assert_eq!(ids.len(), 1, "a large closure: {ids:?}");
    // Snow that blocked a line for hours is neither told nor counted.
    let closed = &mut report.transport.as_mut().unwrap().closed;
    let mut brief = closed[0].clone();
    (brief.cause, brief.days) = (
        upstream_game::economy2::transport::closures::Cause::Snow,
        0.3,
    );
    closed.insert(0, brief);
    assert_eq!(news(c, &report), ids);
    report.transport.as_mut().unwrap().closed.remove(0);
    let id = ids[0].clone();
    let page = super::news::FrontPage {
        year: o.report.start.season_year(),
        season: o.report.start.season(),
        ids: vec![id.clone()],
    };
    let story = c.closure_story(&id, &page, true).unwrap();
    assert!(story.headline.starts_with("Road closed between "));
    assert!(story.story.contains("about 17 million EUR") && story.deck.contains("flood"));
    assert!(story.link.starts_with("transport:road:"), "{}", story.link);
    assert_eq!(c.closure_headline(&id).unwrap(), story.headline);
    assert_eq!(c.closure_story(&id, &page, false).unwrap().link, "");
    // A page of the archive finds it by its id.
    let mut c2 = with_transport(package).0;
    c2.news.push(page);
    c2.last = c.last.clone();
    assert_eq!(c2.news_story(g, &id).unwrap().headline, story.headline);
    // The season after: told again only when it costs twice as much, and once more when the line is open again.
    let mut told = |c: &Campaign, days: f64, meur: f64| {
        let line = &mut report.transport.as_mut().unwrap().closed[0];
        (line.from, line.days) = (-20.0, days);
        cost(&mut report, meur);
        let ids = news(c, &report);
        assert!(ids.len() < 2, "{ids:?}");
        ids.first()
            .map(|id| c.closure_story(id, &c2.news[0], true).unwrap())
    };
    assert!(told(&c2, 200.0, 30.0).is_none());
    let on = told(&c2, 200.0, 34.4).unwrap();
    assert!(on.headline.starts_with("Road still closed") && on.story.contains("about 34 million"));
    let end = told(&c2, 40.0, 1.0).unwrap();
    assert!(end.headline.starts_with("Road open again") && end.story.contains("about 18 million"));
    // A line that no story told of closes in the newspaper with its first costly season.
    assert!(told(c, 40.0, 1.0).is_none());
    assert!(
        told(c, 40.0, 9.0)
            .unwrap()
            .headline
            .starts_with("Road closed")
    );
}

/// A save of a game without the model has no entry of it, as before the model was the default, and goes on without it.
#[test]
fn a_save_without_the_economic_model_goes_on_without_it() {
    use upstream_game::modes::RunSetup;
    let (mut c, mut g) = super::tests::campaign();
    c.advance(&mut g).unwrap();
    let setup = serde_json::to_value(&c.run().state.setup).unwrap();
    assert!(setup.get("economy").is_none(), "{setup}");
    let read: RunSetup = serde_json::from_value(setup).unwrap();
    assert!(!read.economy.is_on(), "a save without the entry");
    let (header, saved) = save::decode(&pack(&c, &g).encode().unwrap()).unwrap();
    assert!(!saved.economy_model(&header.run).is_on());
    // The header of a save from before the modes has no run at all.
    #[derive(serde::Serialize)]
    struct Old {
        label: &'static str,
    }
    let bytes = rmp_serde::to_vec_named(&Old { label: "old" }).unwrap();
    let old: save::SaveHeader = rmp_serde::from_slice(&bytes).unwrap();
    assert!(!old.run.economy.is_on());
    // A new run asks for the model without being told to.
    assert!(RunSetup::default().economy.is_on());
}

/// A map without the tables plays without the model and says why.
#[test]
fn a_map_without_the_tables_plays_without_the_model() {
    let (mut c, mut g) = super::tests::campaign();
    let nowhere = std::env::temp_dir().join("upstream-no-such-package");
    let e = c.cfg.economy2.as_mut().unwrap();
    let missing = e.attach(&nowhere).unwrap();
    c.economy_missing = missing;
    assert!(!c.economy_model().is_on());
    assert!(c.economy_note().contains("no tables"));
    c.advance(&mut g).unwrap();
    assert!(c.state().economy2.is_none());
    let regions = super::tests::regions();
    let offer = super::run::economy_offer(&regions, "austria", &nowhere).unwrap();
    assert_eq!(offer, (true, c.economy_note()));
}

/// Saves made with the economic model on hold six causes of a loss before "missing imports" and "failed firms", and eight before
/// "transport interrupted". Both are read with nothing lost by the later causes; more causes than today are refused (`save::load`
/// turns the error into "made by another version of the game").
#[test]
fn losses_with_the_fewer_causes_of_older_saves_are_read() {
    use upstream_game::economy2::Losses;
    // An array is written as a list of its values.
    #[derive(serde::Serialize)]
    struct Old {
        direct_meur: f64,
        total_meur: f64,
        cells: Vec<(usize, Vec<f64>)>,
        rest: Vec<f64>,
        links: Vec<(usize, usize, f64)>,
        rest_links: f64,
    }
    fn old(causes: usize, cells: usize) -> Vec<u8> {
        let payload = Old {
            direct_meur: 40.0,
            total_meur: 52.0,
            cells: (0..cells).map(|c| (c, vec![1.0; causes])).collect(),
            rest: vec![0.5; causes],
            links: vec![(1, 3, 13.0)],
            rest_links: 0.0,
        };
        rmp_serde::to_vec_named(&payload).expect("payload")
    }
    for cells in [0, 3] {
        let six: Losses = rmp_serde::from_slice(&old(6, cells)).expect("six causes");
        let lost: f64 = six.causes().iter().sum();
        assert!((lost - 6.0 * (cells as f64 + 0.5)).abs() < 1e-9 && six.causes()[6..] == [0.0; 3]);
        let more = upstream_game::economy2::shock::CAUSES + 1;
        let error = rmp_serde::from_slice::<Losses>(&old(more, cells)).expect_err("ten causes");
        assert!(error.to_string().contains("length"), "{error}");
    }
    // The layout of today without the fields that came later is read, with nothing in them.
    let now: Losses = rmp_serde::from_slice(&old(8, 3)).expect("eight causes");
    assert!(now.firms.is_empty() && now.customers.is_empty() && now.cells.len() == 3);
    assert!(now.imports.is_empty());
}
