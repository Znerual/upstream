//! The tickets without the travel, with the tables of the region.

use super::holders::Basis;
use super::holders_only::{HoldersOnly, Input, Report, State};
use super::rules;
use super::tests::RULES;

const TABLES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../regions/austria");

fn model() -> HoldersOnly {
    let rules = rules::parse(RULES).unwrap();
    assert!(rules.holders.enabled && !rules.tickets.enabled);
    HoldersOnly::load(TABLES.as_ref(), &rules).unwrap().unwrap()
}

type Prices<'a> = &'a dyn Fn(i32, u32) -> Option<f64>;

/// Seasons from the winter of 2020 on; `state`: price in every state, `None` for that of the record.
fn play(
    m: &HoldersOnly,
    s: &mut State,
    n: std::ops::Range<i32>,
    nation: Prices,
    state: Option<f64>,
) -> Vec<Report> {
    n.map(|n| {
        let (year, season) = (2020 + n / 4, n as u32 % 4);
        let areas = &m.states.as_ref().unwrap().areas;
        let of = |code: u32| {
            let a = areas.iter().find(|a| a.state == code).unwrap();
            a.recorded(year, season).map(|p| state.unwrap_or(p))
        };
        m.season(
            s,
            &Input {
                year,
                season,
                nation: 9.2e6,
                people: &|_| 1.0,
                ticket: nation(year, season),
                state_ticket: &of,
            },
        )
    })
    .collect()
}

#[test]
fn the_record_stands_and_a_price_of_the_player_moves_it() {
    let m = model();
    let record = |y, s| m.tickets.recorded(y, s);
    let kept = play(&m, &mut State::default(), 0..40, &record, None);
    // The winter of 2022 is the first season of the national ticket.
    assert!(kept[7].tickets.is_none() && kept[8].tickets.is_some());
    let at = |r: &[Report], n: usize| r[n].tickets.clone().unwrap();
    assert_eq!(at(&kept, 12).basis, Basis::Record);
    assert_eq!(kept[0].state_tickets.len(), 9);
    let t = at(&kept, 16);
    assert!(t.revenue > 0.0 && t.sales > 0.0);
    assert!(
        t.km == [0.0; 2]
            && t.lost_fares == 0.0
            && t.compensation == 0.0
            && t.rail_gained == [0.0; 2]
    );
    let own = |factor: f64| {
        let price = |y: i32, s: u32| {
            m.tickets
                .recorded(y, s)
                .map(|p| if y < 2024 { p } else { p * factor })
        };
        at(&play(&m, &mut State::default(), 0..40, &price, None), 39)
    };
    let (cheap, dear, same) = (own(0.7), own(1.3), at(&kept, 39));
    let ratio = |t: &super::tickets::TicketReport| t.holders[0] / same.holders[0];
    // The two spreads of the tested rule: a cut brings more people than a rise of the same size loses.
    assert!((1.5..3.5).contains(&ratio(&cheap)), "{}", ratio(&cheap));
    assert!((0.75..0.95).contains(&ratio(&dear)), "{}", ratio(&dear));
    assert_eq!(cheap.basis, Basis::Response);
    assert!(cheap.beyond_evidence && !dear.beyond_evidence);
    // A cheap ticket of a state.
    let cheap = play(&m, &mut State::default(), 0..40, &record, Some(250.0));
    for (a, b) in cheap[39].state_tickets.iter().zip(&kept[39].state_tickets) {
        assert!(a.holders > b.holders && a.beyond_evidence, "{}", a.state);
    }
}

#[test]
fn a_repeal_empties_the_ticket_and_a_save_goes_on() {
    let m = model();
    let gone = |y: i32, s: u32| m.tickets.recorded(y, s).filter(|_| y < 2025);
    let mut a = State::default();
    let r = play(&m, &mut a, 0..22, &gone, None);
    assert!(
        r[21]
            .tickets
            .as_ref()
            .is_some_and(|t| t.price.is_none() && t.holders[0] > 0.0)
    );
    let mut b: State = rmp_serde::from_slice(&rmp_serde::to_vec_named(&a).unwrap()).unwrap();
    assert_eq!(
        play(&m, &mut a, 22..30, &gone, None),
        play(&m, &mut b, 22..30, &gone, None)
    );
    assert_eq!(a, b);
    assert!(play(&m, &mut a, 30..31, &gone, None)[0].tickets.is_none());
}

#[test]
fn a_package_without_the_record_has_no_tickets() {
    let rules = rules::parse(RULES).unwrap();
    assert!(
        HoldersOnly::load("/nowhere".as_ref(), &rules)
            .unwrap()
            .is_none()
    );
}
