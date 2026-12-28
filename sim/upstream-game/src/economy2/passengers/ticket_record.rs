//! The recorded tickets of public transport as history: start, prices, counted holders and the expense, each with its source, up to a day
//! (`docs/research/klimaticket.md`, section 18.7). It is no part of the model: nothing here acts on the travel, belongs to the state of a
//! game or needs a coupling. The tables are those of `transport/passengers/` in the package (`pipeline/passenger_tables.py`).

use std::path::Path;

use super::super::csv::Csv;

/// Year, month and day.
pub type Day = (i32, u32, u32);

/// Area of the national ticket in the tables; the others are the codes of the states.
pub const NATIONAL: u32 = 0;

/// First day of a season of the tables (0 winter, from December of the year before, to 3 autumn).
fn begin(year: i32, season: u32) -> Day {
    match season {
        0 => (year - 1, 12, 1),
        s => (year, 3 * s, 1),
    }
}

/// A date of the tables, "2021-10-26", or "2021-10" where the source names no day: the first of the month.
fn day(text: &str) -> Result<Day, String> {
    let parts: Vec<u32> = text
        .split('-')
        .map(|p| p.parse().map_err(|_| format!("bad date {text:?}")))
        .collect::<Result<_, String>>()?;
    match parts[..] {
        [y, m @ 1..=12] => Ok((y as i32, m, 1)),
        [y, m @ 1..=12, d @ 1..=31] => Ok((y as i32, m, d)),
        _ => Err(format!("bad date {text:?}")),
    }
}

/// Where a figure comes from. `marks`: `estimated`, `press`, `mean`, `split`, `doubtful` (`marks` of `passenger_tables.py`).
#[derive(Clone, Debug, PartialEq)]
pub struct Origin {
    pub source: String,
    pub marks: Vec<String>,
}

/// The price in a year, from the season in which it was new.
#[derive(Clone, Debug, PartialEq)]
pub struct Price {
    pub year: i32,
    /// Since when it was sold, as in the table.
    pub since: String,
    /// EUR a year as sold, and in prices of 2020.
    pub nominal: f64,
    pub real: f64,
    pub origin: Origin,
    /// Not known before this day.
    from: Day,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Count {
    pub date: String,
    /// Thousand persons at the full and at the reduced price; a state counts all in the first place.
    pub holders: [f64; 2],
    pub origin: Origin,
    from: Day,
}

/// The national ticket in a year, million EUR: all of it, and what the holders and the federal budget paid.
#[derive(Clone, Debug, PartialEq)]
pub struct Expense {
    pub year: i32,
    pub all: f64,
    pub sales: f64,
    pub budget: f64,
    pub origin: Origin,
}

#[derive(Clone, Debug, PartialEq)]
struct Ticket {
    area: u32,
    prices: Vec<Price>,
    counts: Vec<Count>,
}

/// What is known of a ticket on a day; it has at least one price.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Known<'a> {
    pub area: u32,
    pub prices: &'a [Price],
    pub counts: &'a [Count],
    /// The record has no count after the last of `counts`.
    pub last_count: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TicketRecord {
    tickets: Vec<Ticket>,
    expense: Vec<Expense>,
    /// Last year with a price.
    pub prices_to: i32,
}

/// Texts and numbers of a table by the names of its columns.
struct Rows(Csv);

impl Rows {
    fn text(&self, row: usize, column: &str) -> Result<&str, String> {
        Ok(self.0.text(row, self.0.column(column)?))
    }

    fn number<T: std::str::FromStr>(&self, row: usize, column: &str) -> Result<T, String> {
        let t = self.text(row, column)?;
        t.trim()
            .parse()
            .map_err(|_| format!("{column} of row {}: {t:?}", row + 2))
    }

    fn origin(&self, row: usize) -> Result<Origin, String> {
        let source = self.text(row, "source")?.to_string();
        if source.is_empty() {
            return Err(format!("empty source in row {}", row + 2));
        }
        let estimated = self.text(row, "status")? == "estimated";
        let mut marks: Vec<String> = estimated.then(|| "estimated".into()).into_iter().collect();
        if self.0.column("mark").is_ok() {
            let more = self.text(row, "mark")?.split_whitespace();
            marks.extend(more.map(String::from));
        }
        Ok(Origin { source, marks })
    }

    fn price(&self, row: usize) -> Result<Price, String> {
        let year = self.number(row, "year")?;
        let since = self.text(row, "from")?.to_string();
        Ok(Price {
            year,
            from: day(&since)?.max(begin(year, self.number(row, "season")?)),
            since,
            nominal: self.number(row, "nominal")?,
            real: self.number(row, "price")?,
            origin: self.origin(row)?,
        })
    }
}

impl TicketRecord {
    /// Reads the tables of a package; `Ok(None)` for one without them (another region, or made before they had dates).
    pub fn load(package_dir: &Path) -> Result<Option<Self>, String> {
        let own = package_dir.join("transport/passengers");
        if !own.join("expense.csv").is_file() {
            return Ok(None);
        }
        Self::parse(|name| {
            std::fs::read_to_string(own.join(name)).map_err(|e| format!("{name}: {e}"))
        })
        .map(Some)
    }

    pub fn parse(read: impl Fn(&str) -> Result<String, String>) -> Result<Self, String> {
        let table = |name: &str, take: &mut dyn FnMut(&Rows, usize) -> Result<(), String>| {
            let rows = Rows(Csv::parse(name, &read(name)?)?);
            (0..rows.0.len())
                .try_for_each(|r| take(&rows, r))
                .map_err(|e| format!("{name}: {e}"))
        };
        let mut tickets: Vec<Ticket> = (0..=9)
            .map(|area| Ticket {
                area,
                prices: Vec::new(),
                counts: Vec::new(),
            })
            .collect();
        let of = |area: u32| match area {
            0..=9 => Ok(area as usize),
            _ => Err(format!("unknown area {area}")),
        };
        table("tickets.csv", &mut |t, r| {
            tickets[0].prices.push(t.price(r)?);
            Ok(())
        })?;
        table("state_tickets.csv", &mut |t, r| {
            tickets[of(t.number(r, "state")?)?].prices.push(t.price(r)?);
            Ok(())
        })?;
        table("holders.csv", &mut |t, r| {
            let counts = &mut tickets[of(t.number(r, "area")?)?].counts;
            let (date, k) = (t.text(r, "date")?, t.number(r, "holders_k")?);
            match t.number(r, "category")? {
                0 => counts.push(Count {
                    date: date.to_string(),
                    holders: [k, 0.0],
                    origin: t.origin(r)?,
                    from: day(date)?,
                }),
                1 => {
                    let same = counts.iter_mut().find(|c| c.date == date);
                    same.ok_or(format!("cannot add the reduced price of {date}"))?
                        .holders[1] = k;
                }
                c => return Err(format!("unknown category {c}")),
            }
            Ok(())
        })?;
        let mut expense = Vec::new();
        table("expense.csv", &mut |t, r| {
            expense.push(Expense {
                year: t.number(r, "year")?,
                all: t.number(r, "meur")?,
                sales: t.number(r, "sales_meur")?,
                budget: t.number(r, "budget_meur")?,
                origin: t.origin(r)?,
            });
            Ok(())
        })?;
        tickets.retain(|t| !t.prices.is_empty());
        for t in &tickets {
            let ordered = t.prices.windows(2).all(|w| w[0].from < w[1].from)
                && t.counts.windows(2).all(|w| w[0].from < w[1].from);
            if !ordered {
                return Err(format!("bad order of the dates of ticket {}", t.area));
            }
        }
        let years = tickets.iter().flat_map(|t| &t.prices).map(|p| p.year);
        Ok(Self {
            prices_to: years.max().ok_or("empty tables of the tickets")?,
            tickets,
            expense,
        })
    }

    /// The tickets that were on sale by `today`, the national one first, with nothing that happened later.
    pub fn known(&self, today: Day) -> Vec<Known<'_>> {
        let tickets = self.tickets.iter().map(|t| {
            let counts = t.counts.partition_point(|c| c.from <= today);
            Known {
                area: t.area,
                prices: &t.prices[..t.prices.partition_point(|p| p.from <= today)],
                counts: &t.counts[..counts],
                last_count: counts > 0 && counts == t.counts.len(),
            }
        });
        tickets.filter(|k| !k.prices.is_empty()).collect()
    }

    /// The expense of the years that are over.
    pub fn expense(&self, today: Day) -> impl Iterator<Item = &Expense> {
        self.expense.iter().filter(move |e| e.year < today.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record() -> TicketRecord {
        TicketRecord::parse(|name| {
            Ok(match name {
                "tickets.csv" => {
                    include_str!("../../../../../regions/austria/passengers/tickets.csv")
                }
                "state_tickets.csv" => {
                    include_str!("../../../../../regions/austria/passengers/state_tickets.csv")
                }
                "holders.csv" => {
                    include_str!("../../../../../regions/austria/passengers/holders.csv")
                }
                _ => include_str!("../../../../../regions/austria/passengers/expense.csv"),
            }
            .to_string())
        })
        .unwrap()
    }

    fn of<'a>(list: &[Known<'a>], area: u32) -> Known<'a> {
        *list.iter().find(|k| k.area == area).unwrap()
    }

    #[test]
    fn nothing_from_after_the_day_is_known() {
        let r = record();
        for year in 2010..2032 {
            for season in 0..4 {
                let today = begin(year, season);
                let written = |text: &str| day(text).unwrap();
                for k in r.known(today) {
                    assert!(k.prices.iter().all(|p| written(&p.since) <= today));
                    assert!(k.prices.iter().all(|p| p.year <= year));
                    assert!(k.counts.iter().all(|c| written(&c.date) <= today));
                }
                assert!(r.expense(today).all(|e| (e.year, 12, 31) < today));
            }
        }
    }

    #[test]
    fn the_tickets_begin_on_their_dates() {
        let r = record();
        assert!(r.known(begin(2012, 1)).is_empty());
        // Autumn 2021 begins before the national ticket, the winter after it.
        let areas = |year, season| -> Vec<u32> {
            let list = r.known(begin(year, season));
            list.iter().map(|k| k.area).collect()
        };
        assert_eq!(areas(2012, 2), [9]);
        assert_eq!(areas(2021, 3), [9]);
        assert_eq!(areas(2022, 0), [0, 1, 3, 4, 8, 9]);
        assert_eq!(areas(2022, 1), [0, 1, 2, 3, 4, 5, 6, 7, 8, 9]);
        // The price of 1 January 2025 is not known in December 2024.
        let price = |year, season| of(&r.known(begin(year, season)), NATIONAL).prices.to_vec();
        assert_eq!(price(2025, 0).last().unwrap().nominal, 1095.0);
        assert_eq!(price(2025, 1).last().unwrap().nominal, 1179.3);
    }

    #[test]
    fn the_last_count_and_the_expense() {
        let r = record();
        let early = r.known(begin(2022, 0));
        let national = of(&early, NATIONAL);
        assert_eq!(national.counts.len(), 2);
        assert_eq!(national.counts[1].holders, [69.996, 59.116]);
        assert!(!national.last_count);
        // Before the first count there is none, which is not the end of the record.
        let tyrol = of(&r.known(begin(2023, 0)), 7);
        assert!(tyrol.counts.is_empty() && !tyrol.last_count);
        let late = r.known(begin(2040, 0));
        assert!(late.len() == 10 && late.iter().all(|k| k.last_count));
        assert_eq!(of(&late, 6).counts.last().unwrap().date, "2025-12-31");
        assert_eq!(r.expense(begin(2025, 0)).count(), 0);
        let cost: Vec<_> = r.expense(begin(2025, 1)).collect();
        assert_eq!((cost.len(), cost[0].year, cost[0].all), (1, 2024, 426.0));
        assert_eq!(r.prices_to, 2026);
    }

    #[test]
    fn every_figure_has_a_source_and_doubts_are_marked() {
        let r = record();
        let all = r.known(begin(2040, 0));
        let origins = all.iter().flat_map(|k| {
            let prices = k.prices.iter().map(|p| &p.origin);
            prices.chain(k.counts.iter().map(|c| &c.origin))
        });
        let known = ["estimated", "press", "mean", "split", "doubtful"];
        for o in origins {
            assert!(!o.source.is_empty());
            assert!(o.marks.iter().all(|m| known.contains(&m.as_str())), "{o:?}");
            let press = ["press", "ORF", "APA"].iter().any(|w| o.source.contains(w));
            let official = o.source.contains("Court of Audit");
            assert_eq!(
                press && !official,
                o.marks.iter().any(|m| m == "press"),
                "{o:?}"
            );
        }
        let has = |c: &Count, mark: &str| c.origin.marks.iter().any(|m| m == mark);
        let styria = of(&all, 6).counts;
        assert!(styria[..2].iter().all(|c| has(c, "doubtful")));
        assert!(!has(&styria[2], "doubtful"));
        assert!(
            of(&all, 1)
                .counts
                .iter()
                .chain(of(&all, 3).counts)
                .all(|c| has(c, "split"))
        );
    }

    #[test]
    fn tables_that_do_not_fit_are_refused() {
        let read = |holders: &str| {
            let holders = holders.to_string();
            TicketRecord::parse(move |name| {
                Ok(match name {
                    "tickets.csv" => "year,season,from,price,nominal,status,source\n2022,0,2021-10-26,1,1,published,a".into(),
                    "state_tickets.csv" => "state,year,season,from,price,nominal,status,source".into(),
                    "holders.csv" => holders.clone(),
                    _ => "year,meur,sales_meur,budget_meur,status,source".into(),
                })
            })
        };
        let head = "area,category,date,holders_k,status,source\n";
        assert!(read(&format!("{head}0,0,2021-12-31,5,measured,a")).is_ok());
        assert!(read(&format!("{head}0,0,2021-12-31,5,measured,")).is_err());
        assert!(read(&format!("{head}0,0,2021-13-31,5,measured,a")).is_err());
        assert!(read(&format!("{head}0,1,2021-12-31,5,measured,a")).is_err());
        assert!(read(&format!("{head}12,0,2021-12-31,5,measured,a")).is_err());
    }
}
