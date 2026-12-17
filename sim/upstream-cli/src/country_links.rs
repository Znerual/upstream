//! `upstream-cli country links <units_dir> --dem <grid_prefix> [--divide-m 25]`: the aquifer links of a
//! units folder (`links.csv`) from its labels, without the links across groundwater divides
//! (`upstream_sim::divides`, `docs/modules/groundwater.md`, section 1.1). `--divide-m inf` keeps every
//! link, as the `network` step writes them. The step needs the folder's `units.csv` and
//! `labels.bin` only, so it can be repeated without the network.

use upstream_sim::{divides, terrain};

use crate::{Options, RawGrid, field, read_csv};

pub(crate) fn run(units_dir: &str, options: &Options) -> Result<(), String> {
    let prefix = (options.0.get("dem")).ok_or("country links needs --dem")?;
    let divide_m: f64 = options.get("divide-m", 25.0)?;
    let raw = RawGrid::read(prefix)?;
    let dem = raw.f32_grid()?;
    let label: Vec<usize> = RawGrid::read(&format!("{units_dir}/labels"))?
        .bytes
        .as_chunks::<4>()
        .0
        .iter()
        .map(|b| u32::from_le_bytes(*b) as usize)
        .collect();
    if label.len() != dem.data.len() {
        return Err("the labels do not match the terrain grid".into());
    }
    let rows = read_csv(&format!("{units_dir}/units.csv"))?;
    let river: Vec<f64> =
        (rows.iter().map(|r| field(r, "outlet_elevation_m"))).collect::<Result<_, _>>()?;
    let down: Vec<f64> = (rows.iter().map(|r| field(r, "downstream"))).collect::<Result<_, _>>()?;
    let pass = divides::boundary_passes(&label, &dem.data, dem.cols, rows.len());
    let links = terrain::unit_links(&label, dem.rows, dem.cols, rows.len());
    let mut csv = String::from("a,b,width_m,distance_m\n");
    let mut open = 0;
    for l in &links {
        let connected = down[l.a] == l.b as f64 || down[l.b] == l.a as f64;
        if divides::is_divide(
            pass[&(l.a, l.b)],
            river[l.a],
            river[l.b],
            connected,
            divide_m,
        ) {
            continue;
        }
        open += 1;
        csv.push_str(&format!(
            "{},{},{:.1},{:.1}\n",
            l.a,
            l.b,
            l.shared_edges as f64 * raw.cell_size(),
            l.distance * raw.cell_size()
        ));
    }
    let path = format!("{units_dir}/links.csv");
    std::fs::write(&path, csv).map_err(|e| format!("{path}: {e}"))?;
    println!(
        "{path}: {open} of {} links open, the others cross a divide (pass more than {divide_m} m above both rivers)",
        links.len()
    );
    Ok(())
}
