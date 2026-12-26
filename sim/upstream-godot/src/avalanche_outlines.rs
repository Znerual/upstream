//! Outlines of the warning regions for the map: `avalanche/region_lines.json` of a package, written by `pipeline/avalanche_region_lines.py`
//! (`docs/modules/avalanche.md`, section 3). Every line between two regions stands once, in display-grid cells as the national borders.

use std::path::Path;

/// File name in the folder of the avalanche tables.
pub const FILE: &str = "region_lines.json";

#[derive(serde::Deserialize)]
struct File {
    lines: Vec<Line>,
}

#[derive(serde::Deserialize)]
struct Line {
    regions: Vec<String>,
    points: Vec<[f32; 2]>,
}

/// One line and the regions beside it.
#[derive(Clone, Debug, PartialEq)]
pub struct Outline {
    /// Positions in the list of the regions. `None`: outside of all regions, or a region without release terrain, which has no danger level.
    pub regions: [Option<usize>; 2],
    /// The line is the outer edge of all regions.
    pub outer: bool,
    /// Points in display-grid cells: `[x east, z south]`.
    pub points: Vec<[f32; 2]>,
}

/// The outlines from the text of the file; `ids`: codes of the regions of the model.
pub fn parse(text: &str, ids: &[&str]) -> Result<Vec<Outline>, String> {
    let file: File = serde_json::from_str(text).map_err(|e| format!("{FILE}: {e}"))?;
    file.lines
        .into_iter()
        .map(|l| {
            if l.points.len() < 2 || !(1..=2).contains(&l.regions.len()) {
                return Err(format!(
                    "{FILE}: a line of {:?} with {} points",
                    l.regions,
                    l.points.len()
                ));
            }
            let place = |k: usize| {
                let id = l.regions.get(k)?;
                ids.iter().position(|i| i == id)
            };
            Ok(Outline {
                regions: [place(0), place(1)],
                outer: l.regions.len() == 1,
                points: l.points,
            })
        })
        .collect()
}

/// The outlines of a package; none in a package from before them. A file that cannot be read costs the lines only, not the danger levels.
pub fn load(folder: &Path, ids: &[&str]) -> Vec<Outline> {
    let path = folder.join(FILE);
    if !path.exists() {
        return Vec::new();
    }
    std::fs::read_to_string(&path)
        .map_err(|e| format!("{}: {e}", path.display()))
        .and_then(|text| parse(&text, ids))
        .unwrap_or_else(|e| {
            eprintln!("avalanche outlines: {e}");
            Vec::new()
        })
}

/// The areas inside the outlines on a raster.
#[derive(Debug, PartialEq)]
pub struct Areas {
    /// Region of every texel plus one, row by row; 0 outside of all regions with danger levels.
    pub texels: Vec<u8>,
    /// Middle of every region in display-grid cells, always inside the region; `None` without a texel.
    pub middles: Vec<Option<[f32; 2]>>,
}

/// Fills the outlines of `regions` regions on a display grid of `width` by `height` cells with `scale` texels a cell and side: a texel belongs
/// to the region that has an odd number of its lines to the west. `None` without outlines, or with more regions than a byte can name.
pub fn areas(
    lines: &[Outline],
    regions: usize,
    [width, height]: [usize; 2],
    scale: usize,
) -> Option<Areas> {
    if lines.is_empty() || regions >= usize::from(u8::MAX) {
        return None;
    }
    let (w, h, s) = (width * scale, height * scale, scale as f64);
    // Where the lines cross the middle of each row, by region.
    let mut crossings: Vec<Vec<(usize, f64)>> = vec![Vec::new(); h];
    for line in lines {
        for ends in line.points.windows(2) {
            let [a, b] = [ends[0], ends[1]].map(|p| p.map(|v| f64::from(v) * s));
            let (from, to) = (a[1].min(b[1]), a[1].max(b[1]));
            let [first, end] = [from, to].map(|y| (y - 0.5).ceil().max(0.0) as usize);
            for (row, found) in crossings.iter_mut().enumerate().take(end).skip(first) {
                let x = a[0] + (b[0] - a[0]) * (row as f64 + 0.5 - a[1]) / (b[1] - a[1]);
                found.extend(line.regions.iter().flatten().map(|r| (*r, x)));
            }
        }
    }
    let mut texels = vec![0; w * h];
    let mut sums = vec![[0.0; 3]; regions];
    for (row, found) in crossings.iter_mut().enumerate() {
        found.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
        for pair in found
            .chunk_by(|a, b| a.0 == b.0)
            .flat_map(|c| c.as_chunks::<2>().0)
        {
            let r = pair[0].0;
            let [from, to] = [pair[0].1, pair[1].1].map(|x| (x - 0.5).ceil().max(0.0) as usize);
            for x in from..to.min(w) {
                texels[row * w + x] = r as u8 + 1;
                let at = [x as f64 + 0.5, row as f64 + 0.5, 1.0];
                (0..3).for_each(|k| sums[r][k] += at[k]);
            }
        }
    }
    // The texel of a region that is nearest to its centre of area, which can lie outside of a bent region.
    let mut nearest = vec![(f64::INFINITY, None); regions];
    for (i, texel) in texels.iter().enumerate().filter(|t| *t.1 > 0) {
        let (r, at) = (
            usize::from(*texel) - 1,
            [(i % w) as f64 + 0.5, (i / w) as f64 + 0.5],
        );
        let [x, y, n] = sums[r];
        let far = (at[0] - x / n).powi(2) + (at[1] - y / n).powi(2);
        if far < nearest[r].0 {
            nearest[r] = (far, Some(at.map(|v| (v / s) as f32)));
        }
    }
    let middles = nearest.into_iter().map(|n| n.1).collect();
    Some(Areas { texels, middles })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_know_the_regions_beside_them() {
        let text = r#"{"format":1,"lines":[{"regions":["A","B"],"points":[[0,1.5],[2,1.5]]},
            {"regions":["B"],"points":[[2,1],[3,1],[3,0]]},{"regions":["B","flat"],"points":[[0,0],[1,1]]}]}"#;
        let lines = parse(text, &["A", "B"]).unwrap();
        let beside: Vec<_> = lines.iter().map(|l| (l.regions, l.outer)).collect();
        assert_eq!(
            beside,
            [
                ([Some(0), Some(1)], false),
                ([Some(1), None], true),
                ([Some(1), None], false)
            ]
        );
        assert_eq!(lines[0].points, [[0.0, 1.5], [2.0, 1.5]]);
        assert!(parse(r#"{"lines":[{"regions":["A"],"points":[[0,0]]}]}"#, &["A"]).is_err());
        assert!(load(Path::new("/nowhere"), &["A"]).is_empty());
    }

    #[test]
    fn a_texel_belongs_to_the_region_around_it() {
        // Region 0 is a frame open to the east, region 1 fills it, region 2 lies nowhere.
        let line = |regions, points: &[[f32; 2]]| Outline {
            regions,
            outer: false,
            points: points.to_vec(),
        };
        let lines = [
            line(
                [Some(0), Some(1)],
                &[[4.0, 1.0], [1.0, 1.0], [1.0, 3.0], [4.0, 3.0]],
            ),
            line(
                [Some(0), None],
                &[
                    [4.0, 3.0],
                    [4.0, 4.0],
                    [0.0, 4.0],
                    [0.0, 0.0],
                    [4.0, 0.0],
                    [4.0, 1.0],
                ],
            ),
            line([Some(1), None], &[[4.0, 1.0], [4.0, 3.0]]),
        ];
        let a = areas(&lines, 3, [5, 4], 1).unwrap();
        #[rustfmt::skip]
        assert_eq!(a.texels, [
            1, 1, 1, 1, 0,
            1, 2, 2, 2, 0,
            1, 2, 2, 2, 0,
            1, 1, 1, 1, 0,
        ]);
        assert_eq!(a.middles[1].map(|m| m[0]), Some(2.5));
        let [x, y] = a.middles[0].unwrap();
        assert_eq!(
            a.texels[y as usize * 5 + x as usize],
            1,
            "outside of its region"
        );
        assert_eq!(a.middles[2], None);
        let fine = areas(&lines, 3, [5, 4], 2).unwrap();
        assert_eq!(fine.texels.iter().filter(|t| **t == 2).count(), 24);
        assert!(areas(&[], 3, [5, 4], 1).is_none());
    }
}
