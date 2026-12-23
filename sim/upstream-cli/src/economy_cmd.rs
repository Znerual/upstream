//! `upstream-cli economy build <inputs> <out> --region <regions/x> --common <regions/common> --year <Y> --units <csv>`: the tables of the
//! economic model for the folder `economy/` of a package (`docs/modules/economy.md`): the national table of `Y` split over the
//! states, the equations of the business cycle and their residuals. `inputs` is written by `pipeline/economy_tables.py`, the table of the units by state (`--units`) by its option `--units`.

use std::path::Path;

use upstream_game::economy2::rules;
use upstream_game::economy2::split::SplitSettings;
use upstream_game::economy2::tables;

use crate::Options;

fn required<'a>(o: &'a Options, name: &str) -> Result<&'a str, String> {
    o.0.get(name)
        .map(String::as_str)
        .ok_or(format!("economy build needs --{name}"))
}

pub fn run(step: &str, rest: &[String]) -> Result<(), String> {
    let ("build", Some((inputs, rest))) = (step, rest.split_first()) else {
        return Err(
            "economy build <inputs> <out> --region DIR --common DIR --year Y --units CSV".into(),
        );
    };
    let (out, options) = rest.split_first().ok_or("economy build needs <out>")?;
    let o = Options::parse(options)?;
    let text = |dir: &str| {
        let p = Path::new(dir).join("economy2.toml");
        std::fs::read_to_string(&p).map_err(|e| format!("{}: {e}", p.display()))
    };
    let (rules, _) = rules::parse(
        &text(required(&o, "common")?)?,
        &text(required(&o, "region")?)?,
    )?
    .ok_or("economy2.toml is empty")?;
    let year: i32 = required(&o, "year")?
        .parse()
        .map_err(|_| "--year is no number")?;
    let settings: SplitSettings = rules.split.settings();
    let b = tables::build(Path::new(inputs), year, &settings, &rules)?;
    tables::write(&b, Path::new(inputs), Path::new(out))?;
    let units = required(&o, "units")?;
    std::fs::copy(units, Path::new(out).join("unit_states.csv"))
        .map_err(|e| format!("{units}: {e}"))?;
    println!(
        "{} products, {} states, value added {:.0} MEUR, largest imbalance {:.3} MEUR; {} quarters to {}",
        b.national.n(),
        b.states.len(),
        b.cells.value_added.iter().sum::<f64>(),
        b.national.imbalance(),
        b.record.last() - b.record.first + 1,
        upstream_game::economy2::cycle::quarter_name(b.record.last())
    );
    // Reads the result once, so that a bad table fails here and not in the game.
    tables::Tables::load(Path::new(out)).map(|_| ())
}
