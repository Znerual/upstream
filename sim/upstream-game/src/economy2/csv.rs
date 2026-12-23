//! Reading of the comma-separated tables of the package (`economy/`): a header line, quoted cells allowed.

/// A table with named columns.
#[derive(Clone, Debug)]
pub struct Csv {
    name: String,
    header: Vec<String>,
    rows: Vec<Vec<String>>,
}

fn cells(line: &str) -> Vec<String> {
    let (mut out, mut cell, mut quoted) = (Vec::new(), String::new(), false);
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' if quoted && chars.peek() == Some(&'"') => {
                cell.push('"');
                chars.next();
            }
            '"' => quoted = !quoted,
            ',' if !quoted => out.push(std::mem::take(&mut cell)),
            _ => cell.push(c),
        }
    }
    out.push(cell);
    out
}

/// A cell of an output table, quoted when it has to be.
pub fn quote(text: &str) -> String {
    if text.contains([',', '"']) {
        format!("\"{}\"", text.replace('"', "\"\""))
    } else {
        text.to_string()
    }
}

impl Csv {
    pub fn parse(name: &str, text: &str) -> Result<Self, String> {
        let mut lines = text.lines().filter(|l| !l.trim().is_empty());
        let header = cells(lines.next().ok_or(format!("{name}: empty"))?);
        let rows: Vec<Vec<String>> = lines.map(cells).collect();
        if let Some(i) = rows.iter().position(|r| r.len() != header.len()) {
            return Err(format!("{name} row {}: {} cells", i + 2, rows[i].len()));
        }
        Ok(Self {
            name: name.into(),
            header,
            rows,
        })
    }

    pub fn len(&self) -> usize {
        self.rows.len()
    }

    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }

    pub fn header(&self) -> &[String] {
        &self.header
    }

    pub fn column(&self, name: &str) -> Result<usize, String> {
        self.header
            .iter()
            .position(|h| h == name)
            .ok_or(format!("{}: no column {name}", self.name))
    }

    pub fn text(&self, row: usize, column: usize) -> &str {
        &self.rows[row][column]
    }

    /// Number of a cell; an empty cell is `None`.
    pub fn maybe(&self, row: usize, column: usize) -> Result<Option<f64>, String> {
        let t = self.rows[row][column].trim();
        if t.is_empty() {
            return Ok(None);
        }
        t.parse::<f64>()
            .ok()
            .filter(|x| x.is_finite())
            .map(Some)
            .ok_or(format!("{} row {}: bad number {t:?}", self.name, row + 2))
    }

    pub fn number(&self, row: usize, column: usize) -> Result<f64, String> {
        self.maybe(row, column)?
            .ok_or(format!("{} row {}: empty cell", self.name, row + 2))
    }

    /// All numbers of a column.
    pub fn numbers(&self, name: &str) -> Result<Vec<f64>, String> {
        let c = self.column(name)?;
        (0..self.len()).map(|r| self.number(r, c)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_quoted_cells_and_refuses_bad_rows() {
        let t = Csv::parse("t", "a,b\n\"x, \"\"y\"\"\",2.5\nz,\n").unwrap();
        assert_eq!(t.text(0, 0), "x, \"y\"");
        assert_eq!(quote(t.text(0, 0)), "\"x, \"\"y\"\"\"");
        assert_eq!(t.number(0, 1).unwrap(), 2.5);
        assert_eq!(t.maybe(1, 1).unwrap(), None);
        assert!(t.number(1, 1).is_err() && t.numbers("c").is_err());
        assert!(Csv::parse("t", "a,b\n1\n").is_err());
    }
}
