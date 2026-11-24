//! Domain and units of a country model (`docs/modules/country.md`, stage 3).
//!
//! A country model covers the country's territory plus every foreign cell whose water reaches
//! the country, except what drains through a **cut point**: there the river leaves the model and
//! its water re-enters as a boundary inflow (`crate::boundary`). [`domain`] computes the cells of
//! the model from the flow directions, the country mask and the cut cells:
//!
//! - a country cell is always in the domain (also above a cut: its water is simulated up to the
//!   cut, where it leaves the model, because the observed inflow at the cut contains it);
//! - a foreign cell is in the domain when its flow path reaches a country cell and passes no cut
//!   cell (foreign water that ends in a cut is part of the cut's observed inflow already; keeping
//!   it would also pull in whole foreign basins through border rivers above a cut, such as the
//!   Czech Thaya and March above their confluence on the Austrian border);
//! - cut cells are never in the domain, so the units above a cut end there.
//!
//! [`snap_to_river`] places a cut on the river: the nearest cell within a radius whose upstream
//! area is at least a given size. It is used where the grid does not hold the river's whole
//! catchment, so the gauge's published area cannot be matched (the Danube at Passau, the Rhine
//! above Lake Constance); otherwise the area match of [`crate::terrain::snap_outlet`] is used.
//!
//! [`unit_shares`] gives every unit its share of country cells (1 = governed by the player), and
//! [`unit_owners`] the country that holds most of its cells (from an owner grid of country codes):
//! the player governs the units of its own country; foreign units are simulated (hydrology, demand)
//! but belong to the neighbour (`docs/modules/country.md`, 1.5).
//!
//! [`assign_donors`] regionalises the parameters: every unit takes the parameter set of one donor
//! (a calibrated catchment). Units inside a donor's own catchment take that donor; every other
//! unit the donor with the smallest distance
//!
//! d^2 = sum_k ((a_k(unit) - a_k(donor)) / s_k)^2 + (D / L)^2
//!
//! over the attributes `a_k` (for example mean elevation, karst share, mean annual precipitation,
//! aridity), standardised by their spread `s_k` over all units, plus the distance `D` between the
//! unit and the donor catchment's centre over a length scale `L` (proximity as a tie-break between
//! similar donors). Physical similarity and spatial proximity were the best regionalisation methods
//! for Austrian catchments (Parajka, Merz and Bloeschl 2005, Hydrology and Earth System Sciences 9,
//! 157-171) and for 913 French catchments (Oudin et al. 2008, Water Resources Research 44, W03413).

use crate::terrain::{Grid, downstream, upstream_first_order};

/// Cells of the country model; see the module documentation. `country[i]` marks country cells,
/// `cuts` are cell indices.
pub fn domain(dirs: &Grid<u8>, country: &[bool], cuts: &[usize]) -> Vec<bool> {
    assert_eq!(country.len(), dirs.data.len(), "country mask size");
    let n = dirs.data.len();
    let mut cut = vec![false; n];
    for &c in cuts {
        cut[c] = true;
    }
    // Downstream first: reaches[i], the path below i meets a country cell; passes[i], the path
    // below i meets a cut.
    let mut reaches = vec![false; n];
    let mut passes = vec![false; n];
    for i in upstream_first_order(dirs).into_iter().rev() {
        if let Some(j) = downstream(dirs, i) {
            reaches[i] = country[j] || reaches[j];
            passes[i] = cut[j] || passes[j];
        }
    }
    (0..n)
        .map(|i| {
            !cut[i]
                && dirs.data[i] != crate::terrain::NO_DATA
                && (country[i] || (reaches[i] && !passes[i]))
        })
        .collect()
}

/// The cell within `radius` cells of (`row`, `col`) with at least `min_cells` upstream cells that
/// lies nearest to the point; `None` if there is none.
pub fn snap_to_river(
    acc: &Grid<f64>,
    row: usize,
    col: usize,
    radius: usize,
    min_cells: f64,
) -> Option<usize> {
    let mut best: Option<(f64, usize)> = None;
    for r in row.saturating_sub(radius)..=(row + radius).min(acc.rows - 1) {
        for c in col.saturating_sub(radius)..=(col + radius).min(acc.cols - 1) {
            let i = acc.index(r, c);
            if acc.data[i] < min_cells {
                continue;
            }
            let d = (r as f64 - row as f64).hypot(c as f64 - col as f64);
            // Ties: the larger river.
            if best.is_none_or(|(bd, bi)| d < bd || (d == bd && acc.data[i] > acc.data[bi])) {
                best = Some((d, i));
            }
        }
    }
    best.map(|b| b.1)
}

/// Share of every unit's cells that lie in the country, 0 to 1.
pub fn unit_shares(label: &[usize], country: &[bool], units: usize) -> Vec<f64> {
    let mut inside = vec![(0usize, 0usize); units];
    for (&l, &c) in label.iter().zip(country) {
        if l < units {
            inside[l].1 += 1;
            if c {
                inside[l].0 += 1;
            }
        }
    }
    inside
        .into_iter()
        .map(|(a, b)| a as f64 / b.max(1) as f64)
        .collect()
}

/// Owner code of every unit: the code held by most of its cells (`owner[i]` per cell, 0 = no
/// country). Ties go to the smaller code; a unit whose cells all have code 0 gets 0.
pub fn unit_owners(label: &[usize], owner: &[u8], units: usize) -> Vec<u8> {
    assert_eq!(label.len(), owner.len(), "owner grid size");
    let mut counts = vec![[0usize; 256]; units];
    for (&l, &o) in label.iter().zip(owner) {
        if l < units {
            counts[l][o as usize] += 1;
        }
    }
    counts
        .iter()
        .map(|c| {
            // Cells without a country (code 0) count only when no country holds any cell.
            let best = (1..256).max_by(|&a, &b| c[a].cmp(&c[b]).then(b.cmp(&a)));
            match best {
                Some(k) if c[k] > 0 => k as u8,
                _ => 0,
            }
        })
        .collect()
}

/// A donor of parameters: its attributes, the centre of its catchment (same units as the unit
/// centres) and the units of its own catchment.
#[derive(Clone, Debug, PartialEq)]
pub struct Donor {
    pub attributes: Vec<f64>,
    pub centre: (f64, f64),
    pub units: Vec<usize>,
}

/// Standard deviation of every attribute over the units (1 where the spread is zero).
pub fn attribute_spread(unit_attributes: &[Vec<f64>]) -> Vec<f64> {
    let n = unit_attributes.len().max(1) as f64;
    let k = unit_attributes.first().map_or(0, Vec::len);
    (0..k)
        .map(|j| {
            let mean = unit_attributes.iter().map(|a| a[j]).sum::<f64>() / n;
            let var = unit_attributes
                .iter()
                .map(|a| (a[j] - mean).powi(2))
                .sum::<f64>()
                / n;
            if var > 0.0 { var.sqrt() } else { 1.0 }
        })
        .collect()
}

/// Donor index of every unit (see the module documentation); `length_scale` is `L`.
pub fn assign_donors(
    unit_attributes: &[Vec<f64>],
    unit_centres: &[(f64, f64)],
    donors: &[Donor],
    length_scale: f64,
) -> Vec<usize> {
    assert!(!donors.is_empty(), "no donor");
    let spread = attribute_spread(unit_attributes);
    let mut own = vec![None; unit_attributes.len()];
    for (d, donor) in donors.iter().enumerate() {
        for &u in &donor.units {
            own[u] = Some(d);
        }
    }
    unit_attributes
        .iter()
        .zip(unit_centres)
        .zip(own)
        .map(|((a, &(x, y)), own)| {
            own.unwrap_or_else(|| {
                let distance = |donor: &Donor| {
                    let similarity: f64 = a
                        .iter()
                        .zip(&donor.attributes)
                        .zip(&spread)
                        .map(|((u, d), s)| ((u - d) / s).powi(2))
                        .sum();
                    let proximity = ((x - donor.centre.0).hypot(y - donor.centre.1)
                        / length_scale.max(1e-9))
                    .powi(2);
                    similarity + proximity
                };
                (0..donors.len())
                    .min_by(|&i, &j| distance(&donors[i]).total_cmp(&distance(&donors[j])))
                    .expect("at least one donor")
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::terrain::{accumulation, fill_depressions, flow_directions};

    /// A valley draining south along the middle column; rows 0 to 3 are "abroad" upstream, rows
    /// 4 to 8 are the country, and a side valley in the west (columns 0 to 2) drains out of the
    /// grid to the west without touching the country.
    fn grid() -> (Grid<u8>, Vec<bool>) {
        let (rows, cols) = (9usize, 9usize);
        let mid = 5usize;
        let data = (0..rows * cols)
            .map(|i| {
                let (r, c) = (i / cols, i % cols);
                if c <= 2 {
                    // The west strip tilts west, away from the valley.
                    100.0 + 5.0 * c as f64 + (rows - r) as f64 * 0.1
                } else {
                    10.0 * (c as f64 - mid as f64).abs() + (rows - r) as f64
                }
            })
            .collect();
        let dem = Grid::new(rows, cols, data);
        let dirs = flow_directions(&fill_depressions(&dem));
        let country = (0..rows * cols)
            .map(|i| i / cols >= 4 && i % cols > 2)
            .collect();
        (dirs, country)
    }

    #[test]
    fn foreign_headwaters_join_and_other_rivers_stay_out() {
        let (dirs, country) = grid();
        let d = domain(&dirs, &country, &[]);
        let cols = dirs.cols;
        // The foreign valley above the country drains into it: in the domain.
        assert!(d[cols + 5], "foreign headwater cell");
        // The west strip drains off the grid without reaching the country: out.
        assert!(!d[4 * cols], "west strip cell");
        // Every country cell is in.
        assert!(country.iter().zip(&d).all(|(c, d)| !c || *d));
    }

    #[test]
    fn a_cut_removes_the_foreign_cells_above_it_but_keeps_country_cells() {
        let (dirs, country) = grid();
        let cols = dirs.cols;
        let acc = accumulation(&dirs);
        // Cut the valley at row 3 (abroad, just above the border).
        let cut = snap_to_river(&acc, 3, 5, 1, 4.0).unwrap();
        let d = domain(&dirs, &country, &[cut]);
        assert!(!d[cut]);
        assert!(!d[cols + 5], "foreign cell above the cut");
        // Cut inside the country: the country cells above it stay in the domain.
        let inner = snap_to_river(&acc, 6, 5, 0, 1.0).unwrap();
        let d = domain(&dirs, &country, &[inner]);
        assert!(!d[inner]);
        assert!(d[5 * cols + 5], "country cell above an inner cut");
        // The foreign headwater reaches the country, but its water ends in the cut: out.
        assert!(!d[cols + 5], "foreign cell draining through an inner cut");
    }

    #[test]
    fn snapping_takes_the_nearest_large_river() {
        let (dirs, _) = grid();
        let acc = accumulation(&dirs);
        let i = snap_to_river(&acc, 8, 3, 3, 20.0).unwrap();
        assert!(acc.data[i] >= 20.0);
        assert_eq!(acc.row_col(i).1, 5, "the valley floor");
        assert!(snap_to_river(&acc, 0, 0, 1, 1e9).is_none());
    }

    #[test]
    fn donors_by_similarity_then_proximity() {
        // Attributes: elevation; two donors, a low one in the west and a high one in the east.
        let donors = vec![
            Donor {
                attributes: vec![300.0],
                centre: (0.0, 0.0),
                units: vec![0],
            },
            Donor {
                attributes: vec![2000.0],
                centre: (100.0, 0.0),
                units: vec![1],
            },
        ];
        let attributes = vec![
            vec![300.0],
            vec![2000.0],
            vec![1900.0],
            vec![350.0],
            vec![1150.0],
            vec![1150.0],
        ];
        let centres = vec![
            (0.0, 0.0),
            (100.0, 0.0),
            (5.0, 0.0),
            (95.0, 0.0),
            (10.0, 0.0),
            (90.0, 0.0),
        ];
        let d = assign_donors(&attributes, &centres, &donors, 50.0);
        assert_eq!(&d[..2], &[0, 1], "own catchments");
        assert_eq!(&d[2..4], &[1, 0], "similarity wins over proximity");
        assert_eq!(&d[4..], &[0, 1], "equal similarity: the nearer donor");
    }

    #[test]
    fn owners_take_the_majority_and_ignore_cells_without_a_country() {
        let label = vec![0, 0, 0, 1, 1, 1, 2, 2, usize::MAX];
        let owner = vec![1, 2, 2, 0, 0, 3, 0, 0, 3];
        assert_eq!(unit_owners(&label, &owner, 3), vec![2, 3, 0]);
        // A tie goes to the smaller code.
        assert_eq!(unit_owners(&[0, 0], &[4, 2], 1), vec![2]);
    }

    #[test]
    fn shares_count_country_cells_per_unit() {
        let label = vec![0, 0, 1, 1, usize::MAX];
        let country = vec![true, false, true, true, true];
        assert_eq!(unit_shares(&label, &country, 2), vec![0.5, 1.0]);
    }
}
