//! Play in opposition with real parties (`docs/modules/politics-voters.md`, section 20): who may give orders for the water administration,
//! the works that a government without the player orders, and the texts on both. The rules are in `upstream_game::politics::office`.
//! With one draw for the elections the player always administers, and nothing here acts.

use upstream_game::politics::office::{self, Change, Works};
use upstream_game::politics::{PLAYER, PoliticsTables, Role, text};
use upstream_game::state::SEASONS_PER_YEAR;
use upstream_game::turn::Event;

use super::news::{FrontPage, NewsStory, item_date};
use super::{Action, Campaign, Message, describe_event, policy_action_is_enforcement};
use crate::game::Game;
use crate::water::TreatmentLevel;

/// Why an order for the water administration is refused.
const NOT_IN_OFFICE: &str = "your party does not run the water administration: the government decides on works, money, research, treaties and enforcement";

/// Part of the cut by the trend that a government promises at a summit, as the steady strategy of `examples/modes_run.rs`.
const PLEDGE_CAUTION: f64 = 0.9;

/// People in a unit from which a government treats the water.
const LEAST_PEOPLE: f64 = 500.0;

/// Start of the id of a story on a change of office.
const NEWS: &str = "office:";
const FALLS: &str = "office-falls:";

/// Works of one kind in the window Politics.
#[derive(Clone, Debug, PartialEq)]
pub struct WorksView {
    pub name: String,
    pub count: u32,
    pub meur: f64,
    pub reason: String,
}

/// The order for an election campaign.
#[derive(Clone, Debug, PartialEq)]
pub struct CampaignView {
    pub capital: f64,
    /// Points of approval now and after an order.
    pub now: f64,
    pub after: f64,
    /// What the points after the order are worth at the last share of the party, percent of the votes.
    pub votes: f64,
    pub planned: bool,
    /// Why it cannot be ordered, else empty.
    pub refused: String,
}

/// Who runs the water administration, for the window Politics.
#[derive(Clone, Debug, PartialEq)]
pub struct OfficeView {
    /// The player runs it.
    pub player: bool,
    /// The party that holds it.
    pub holder: String,
    /// "autumn 1987".
    pub since: String,
    /// The handover in a sentence, empty at the start of a campaign.
    pub handover: String,
    /// Orders of the last year with orders, and when.
    pub works: Vec<WorksView>,
    pub when: String,
    /// Seasons that the player ran it, and all.
    pub seasons: (u32, u32),
    pub campaign: CampaignView,
    /// As junior partner the player's party would hold the portfolio.
    pub with_offer: bool,
}

/// How a block of parties would vote on a proposal.
#[derive(Clone, Debug, PartialEq)]
pub struct BlockView {
    pub name: String,
    pub seats: u32,
    pub chance: f64,
    pub governs: bool,
    /// The partner that blocks it, else empty.
    pub veto: String,
}

/// Why a government orders works of this kind.
fn reason(project: &str) -> &'static str {
    match project {
        "treatment_plant" => "drinking water without treatment is a danger to health",
        "well" | "reservoir" => "the supply failed there",
        "wastewater_plant" => "the water law asks for clean rivers",
        "buffer_strip" => "fields along the river lose soil and fertiliser",
        _ => "",
    }
}

/// Purpose and unit of an order of a government: it does not order for the same need twice while the first work is under construction.
fn need(a: &Action) -> Option<(&'static str, usize)> {
    Some(match a {
        Action::Wells { unit, .. } | Action::Reservoir { unit, .. } => ("supply", *unit),
        Action::Treatment { unit, .. }
        | Action::Wastewater { unit, .. }
        | Action::BufferStrip { unit, .. } => (a.project_id(), *unit),
        _ => return None,
    })
}

impl Campaign {
    /// Whether the player runs the water administration, with the open answer to an offer.
    pub fn in_office(&self) -> bool {
        self.state.elections.is_none() || office::administers(&self.cfg, &self.politics_scratch())
    }

    /// An order for the water administration needs it.
    pub(super) fn need_office(&self) -> Result<(), String> {
        if self.in_office() {
            Ok(())
        } else {
            Err(NOT_IN_OFFICE.into())
        }
    }

    /// The open orders for the water administration lapse.
    pub(super) fn drop_office_orders(&mut self) {
        self.plan_builds.clear();
        self.plan_research.clear();
        self.plan_diplomacy.clear();
        self.plan_removals.clear();
        self.plan_maintenance = None;
        self.plan_policies
            .retain(|a| !policy_action_is_enforcement(a));
    }

    /// The orders of a government without the player for the coming season: upkeep in full, a pledge at a summit, and once a year works and
    /// research. The laws are its programme (`politics::agenda`).
    pub(super) fn govern(&mut self, game: &mut Game) {
        if self.trial || self.in_office() {
            return;
        }
        self.drop_office_orders();
        let Some(r) = office::government_rules(&self.cfg) else {
            return;
        };
        if self.state.maintenance_level < 1.0 {
            self.plan_maintenance = Some(1.0);
        }
        if let Some(c) = game.climate.as_mut() {
            let cut = c.last_year().and_then(|y| {
                let mt = |y| c.record(y).map(|r| r.player_bau_mt);
                Some(PLEDGE_CAUTION * (1.0 - mt(y)? / mt(y - 5)?))
            });
            c.set_pledge(cut.filter(|c| *c > 0.0));
        }
        if !self.state.season.is_multiple_of(SEASONS_PER_YEAR) {
            return;
        }
        let limit = r.debt_limit * self.state.gdp_meur_year;
        let mut room = r.room * (limit - self.state.debt_meur);
        if room <= 0.0 {
            return;
        }
        let year = self.game_year(game);
        let mut known = self.research_list(game);
        known.retain(|n| {
            n.blocked.is_empty()
                && !n.owned
                && !n.in_progress
                && n.earliest_year + r.knowledge_lag <= year
                && n.cost_meur <= r.research * room
        });
        if let Some(n) = known
            .iter()
            .min_by(|a, b| a.cost_meur.total_cmp(&b.cost_meur))
            && self.queue_research(game, &n.id).is_ok()
        {
            room -= n.cost_meur;
        }
        let most = ((r.orders * self.units as f64) as usize).max(12);
        let mut done: Vec<Works> = Vec::new();
        let mut met = std::collections::BTreeSet::new();
        for (_, cost, a) in self.government_works(game, year, r.reliability) {
            if self.plan_builds.len() >= most {
                break;
            }
            let (project, need) = (a.project_id(), need(&a));
            if cost > room || met.contains(&need) || self.queue(game, a).is_err() {
                continue;
            }
            met.insert(need);
            room -= cost;
            match done.iter_mut().find(|w| w.project == project) {
                Some(w) => {
                    w.count += 1;
                    w.meur += cost;
                }
                None => done.push(Works {
                    season: self.state.season,
                    project: project.into(),
                    count: 1,
                    meur: cost,
                }),
            }
        }
        if let Some(s) = self.state.elections.as_mut() {
            s.office.works.extend(done);
        }
    }

    /// What a government could order: people served per million EUR, cost and order, the best first.
    fn government_works(&self, game: &Game, year: i32, safe: f64) -> Vec<(f64, f64, Action)> {
        let rows = self.demand_now(game);
        let treated = self.treatment_levels(&rows);
        let building = self.state.projects.iter().filter(|p| {
            use upstream_game::state::ProjectPhase::Building;
            matches!(p.phase, Building { .. })
        });
        let busy: std::collections::BTreeSet<(&str, usize)> = building
            .filter_map(|p| need(&self.meta.get(&p.uid)?.action))
            .collect();
        let rivers = office::river_weight(&self.cfg, &self.state);
        let level = if year < 1985 { "secondary" } else { "advanced" };
        let mut list: Vec<(f64, f64, Action)> = Vec::new();
        for (unit, row) in rows.iter().enumerate().take(self.units) {
            if !self.owners.is_own(unit) {
                continue;
            }
            let people = row.population;
            let mut wanted: Vec<(f64, Action)> = Vec::new();
            if treated[unit] == TreatmentLevel::None && people > LEAST_PEOPLE {
                let capacity_m3d = 1.5 * row.public_withdrawal().max(50.0);
                let train = "slow_sand_uv".into();
                wanted.push((
                    people,
                    Action::Treatment {
                        unit,
                        capacity_m3d,
                        train,
                    },
                ));
            }
            let last = self.last().and_then(|o| o.supply.unit(unit));
            let served = last.map_or(1.0, |s| s.reliability());
            if served < safe {
                let need = row.public_withdrawal().max(200.0);
                let value = 5.0 * people * (1.0 - served);
                let wells = Action::Wells {
                    unit,
                    capacity_m3d: need,
                };
                let reservoir = Action::Reservoir {
                    unit,
                    capacity_m3: need * 60.0,
                };
                wanted.extend([(value, wells), (value, reservoir)]);
            }
            let plant = Action::Wastewater {
                unit,
                level: level.into(),
                units: 0.0,
            };
            let strip = Action::BufferStrip { unit, units: 0.0 };
            wanted.extend([(rivers * (people + 200.0), plant), (rivers * 300.0, strip)]);
            for (value, a) in wanted {
                if need(&a).is_some_and(|n| busy.contains(&n)) {
                    continue;
                }
                if let Ok(q) = self.quote(game, &a)
                    && q.capex_meur > 0.0
                {
                    list.push((value / q.capex_meur, q.capex_meur, a));
                }
            }
        }
        list.sort_by(|a, b| b.0.total_cmp(&a.0));
        list
    }

    /// The message of an event of a season.
    pub(super) fn event_message(&self, e: &Event) -> Option<Message> {
        let real = self.state.elections.is_some();
        let text = if real { self.office_text(e) } else { None };
        text.map(|text| Message {
            kind: if matches!(e, Event::Motion { .. }) {
                "law".into()
            } else {
                "politics".into()
            },
            text,
        })
        .or_else(|| describe_event(e, &self.cfg))
        .or_else(|| self.politics_message(e))
    }

    fn holder_name(&self, t: &PoliticsTables, id: &str) -> String {
        if id == PLAYER {
            self.elections().map_or_else(String::new, |(v, s)| {
                use upstream_game::voters::coupling::name;
                name(v, s, s.party, self.quarter()).to_string()
            })
        } else {
            text::camp(t, id)
        }
    }

    /// The sentences that differ when the player's party can lose the water administration.
    pub(super) fn office_text(&self, e: &Event) -> Option<String> {
        let t = self.cfg.politics.as_ref()?;
        Some(match e {
            Event::Administration {
                player: true,
                debt_meur,
                building,
                ..
            } => format!(
                "Your party runs the water administration again. You take over {}. {}",
                money(*debt_meur),
                contracts(*building)
            ),
            Event::Administration {
                holder,
                debt_meur,
                building,
                ..
            } => format!(
                "{} takes over the water administration, with {}. {} You propose laws and campaign.",
                self.holder_name(t, holder),
                money(*debt_meur),
                contracts(*building)
            ),
            Event::GovernmentFalls { camps, .. } => format!(
                "The government of {} falls over the state of the water supply. The country votes within a year.",
                text::camps(t, camps)
            ),
            Event::Election {
                won: false,
                approval,
                probability,
                from_opposition: false,
            } => format!(
                "Election lost (approval {approval:.0}, chance {:.0} percent): your party does not form the government.",
                100.0 * probability
            ),
            Event::Election {
                won: true,
                approval,
                probability,
                from_opposition: true,
            } => format!(
                "Election won (approval {approval:.0}, chance {:.0} percent): your party forms the government.",
                100.0 * probability
            ),
            Event::Government {
                role: Role::Junior,
                camps,
                own,
                all,
                ..
            } if !office::administers(&self.cfg, &self.state) => format!(
                "You join the government of {} as junior partner: {own} of {all} seats. Your party does not hold the water portfolio: you propose laws, and your partners listen to you.",
                text::camps(t, camps)
            ),
            Event::Motion {
                id,
                adopted,
                probability,
                delay_seasons,
                repeal,
            } => {
                let law = self.cfg.policy(id).map_or(id.as_str(), |p| &p.name);
                let chance = 100.0 * probability;
                match (adopted, repeal) {
                    (false, false) => format!(
                        "Parliament votes down your proposal \"{law}\" (chance {chance:.0} percent)."
                    ),
                    (false, true) => format!(
                        "Parliament votes down your proposal to repeal \"{law}\" (chance {chance:.0} percent)."
                    ),
                    (true, true) => format!(
                        "Parliament adopts your proposal to repeal \"{law}\" (chance {chance:.0} percent)."
                    ),
                    (true, false) => format!(
                        "Parliament adopts your proposal \"{law}\" as a compromise (chance {chance:.0} percent). Seasons until it is in force: {delay_seasons}."
                    ),
                }
            }
            _ => return None,
        })
    }

    /// What the government ordered in the season that ends now.
    pub(super) fn government_message(&self) -> Option<Message> {
        let (_, s) = self.elections()?;
        let now = self.state.season.checked_sub(1)?;
        let works: Vec<&Works> = s.office.works.iter().filter(|w| w.season == now).collect();
        if works.is_empty() {
            return None;
        }
        let count: u32 = works.iter().map(|w| w.count).sum();
        let meur: f64 = works.iter().map(|w| w.meur).sum();
        let holder = self.holder_name(
            self.cfg.politics.as_ref()?,
            &s.office.changes.last()?.holder,
        );
        Some(Message {
            kind: "politics".into(),
            text: format!(
                "The government ({holder}) orders its water works of the year: {count} for {meur:.1} million EUR. The window Politics lists them."
            ),
        })
    }

    /// Who runs the water administration; `None` when one draw decides the elections.
    pub fn office_view(&self) -> Option<OfficeView> {
        let (v, s) = self.elections()?;
        let t = self.cfg.politics.as_ref()?;
        let last = s.office.changes.last()?;
        let latest = s.office.works.iter().map(|w| w.season).max();
        let latest = latest.filter(|_| !last.player);
        let works = s.office.works.iter().filter(|w| Some(w.season) == latest);
        let planned = self
            .politics_orders()
            .contains(&upstream_game::politics::PoliticsAction::ElectionCampaign);
        let share = s.nation()[s.party];
        let after = office::campaign_after(&self.cfg, &self.state);
        let water = v.coupling.as_ref().map_or(0.0, |t| {
            upstream_game::voters::coupling::water(t, 50.0 + after)
        });
        let played = self.state.season;
        let own = (0..played).filter(|x| office::administered(&self.state, *x));
        Some(OfficeView {
            player: last.player,
            holder: self.holder_name(t, &last.holder),
            since: self.season_label(last.from),
            handover: if s.office.changes.len() > 1 {
                handover(last)
            } else {
                String::new()
            },
            works: works
                .map(|w| WorksView {
                    name: self
                        .cfg
                        .project(&w.project)
                        .map_or_else(|| w.project.clone(), |p| p.name.clone()),
                    count: w.count,
                    meur: w.meur,
                    reason: reason(&w.project).into(),
                })
                .collect(),
            when: latest.map_or_else(String::new, |x| self.season_label(x)),
            seasons: (own.count() as u32, played),
            with_offer: {
                let mut st = self.state.clone();
                st.politics.role = Role::Junior;
                office::administers(&self.cfg, &st)
            },
            campaign: CampaignView {
                capital: office::campaign_capital(&self.cfg),
                now: s.office.campaign,
                after,
                votes: 100.0 * share * (1.0 - share) * water,
                planned,
                refused: office::check_campaign(&self.cfg, &self.state)
                    .err()
                    .filter(|_| !planned)
                    .unwrap_or_default(),
            },
        })
    }

    /// How the parties would vote on a proposal; empty when the player passes the law itself or without real parties.
    pub fn block_views(&self, vote: &office::Vote) -> Vec<BlockView> {
        let Some(t) = self.cfg.politics.as_ref() else {
            return Vec::new();
        };
        vote.blocks
            .iter()
            .map(|b| BlockView {
                name: text::camps(t, &b.camps),
                seats: b.seats,
                chance: b.chance,
                governs: b.governs,
                veto: b
                    .veto
                    .as_ref()
                    .map_or_else(String::new, |c| text::camp(t, c)),
            })
            .collect()
    }

    /// Ids of the stories on a change of office.
    pub(super) fn office_news(&self, events: &[Event]) -> Vec<String> {
        let one = |e: &Event| match e {
            Event::Administration {
                player,
                holder,
                debt_meur,
                building,
                ..
            } => Some(format!(
                "{NEWS}{}:{holder}:{debt_meur:.1}:{building}:{}",
                u8::from(*player),
                self.quarter()
            )),
            Event::GovernmentFalls { camps, .. } => {
                Some(format!("{FALLS}{}:{}", camps.join("+"), self.quarter()))
            }
            _ => None,
        };
        events.iter().filter_map(one).collect()
    }

    /// Headline, deck and story of a change of office.
    fn office_words(&self, id: &str) -> Option<[String; 3]> {
        use upstream_game::voters::coupling::name;
        use upstream_game::voters::model::CAMPS;
        let (v, s) = self.elections()?;
        let named = |id: &str, at: i32| {
            let list = CAMPS.iter().position(|c| *c == id).unwrap_or(s.party);
            name(v, s, list, at).to_string()
        };
        if let Some(rest) = id.strip_prefix(FALLS) {
            let (camps, at) = rest.split_once(':')?;
            let at = at.parse().ok()?;
            let all: Vec<String> = camps.split('+').map(|c| named(c, at)).collect();
            let camps = text::list(self.cfg.politics.as_ref()?, &all);
            return Some([
                format!("The government of {camps} falls"),
                "The state of the water supply has cost it its majority".into(),
                "Parliament has voted to end its term. The country votes within a year, and until then the government stays in office.".into(),
            ]);
        }
        let mut parts = id.strip_prefix(NEWS)?.split(':');
        let mut next = || parts.next();
        let player = next()? == "1";
        let holder = next()?;
        let debt: f64 = next()?.parse().ok()?;
        let building: u32 = next()?.parse().ok()?;
        let party = named(holder, next()?.parse().ok()?);
        Some([
            format!("{party} takes over the water administration"),
            if player {
                "Your party is back in office"
            } else {
                "The new government sets the course for rivers and pipes"
            }
            .into(),
            format!(
                "The new administration takes over {}. {}",
                money(debt),
                contracts(building)
            ),
        ])
    }

    pub(super) fn office_headline(&self, id: &str) -> Option<String> {
        self.office_words(id).map(|[headline, ..]| headline)
    }

    pub(super) fn office_story(&self, id: &str, page: &FrontPage) -> Option<NewsStory> {
        let [headline, deck, story] = self.office_words(id)?;
        Some(NewsStory {
            id: id.into(),
            label: "Politics".into(),
            headline,
            deck,
            story,
            date: item_date(page.year, page.season, 85),
            weight: 2,
            effects: vec![
                "Who runs the water administration decides on works, money, research, treaties and enforcement.".into(),
            ],
            source: "events of this campaign, simulated".into(),
            link: "window:politics".into(),
        })
    }
}

/// "a debt of 12 million EUR" or "a reserve of 12 million EUR".
fn money(debt_meur: f64) -> String {
    if debt_meur > 0.05 {
        format!("a debt of {debt_meur:.0} million EUR")
    } else {
        format!("a reserve of {:.0} million EUR", -debt_meur)
    }
}

/// What happens to the works under construction at a change of office.
fn contracts(building: u32) -> String {
    if building == 0 {
        "No works are under construction.".into()
    } else {
        format!("Works under construction: {building}. The contracts stand, and the works go on.")
    }
}

fn handover(c: &Change) -> String {
    format!(
        "Handed over: {}. {}",
        money(c.debt_meur),
        contracts(c.building)
    )
}
