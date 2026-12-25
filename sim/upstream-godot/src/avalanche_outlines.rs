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
}
