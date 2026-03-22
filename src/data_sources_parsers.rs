use super::models::{
    ArticleDetail, BusinessHeadline, CricketStatus, EconomyData, F1ClassificationEntry,
    F1ConstructorRow, F1ConstructorWeekendRow, F1Data, F1DriverWeekend, F1ParticipantDetail,
    F1ParticipantKind, F1QualifyingEntry, F1RaceDetail, F1RaceResult, F1SprintQualifyingEntry,
    F1StandingRow, F1UpcomingRace, FootballData, Headline, IsaRate, LeagueSnapshot, MarketSnapshot,
    MatchDetail, MatchSummary, MortgageDeal, SpaceData, StockCard, TeamDetail, TeamSeasonMatch,
    TeamTableRow,
};

pub(super) fn parse_markets(payload: &str) -> Result<Vec<MarketSnapshot>, String> {
    let mut market_cache = Vec::new();
    for raw_line in payload.lines() {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        let fields: Vec<&str> = line.split('|').collect();
        if fields.first().copied().unwrap_or_default() != "STOCK" || fields.len() < 12 {
            continue;
        }
        let series = fields[11]
            .split(',')
            .filter_map(|value| value.parse::<f64>().ok())
            .collect::<Vec<_>>();
        let card = StockCard {
            symbol: fields[2].to_string(),
            label: fields[3].to_string(),
            price: fields[4].parse().unwrap_or_default(),
            change_pct: fields[5].parse().unwrap_or_default(),
            period_label: fields[6].to_string(),
            start_label: fields[7].to_string(),
            end_label: fields[8].to_string(),
            low: fields[9].parse().unwrap_or_default(),
            high: fields[10].parse().unwrap_or_default(),
            series,
        };
        market_snapshot_mut(&mut market_cache, fields[1])
            .cards
            .push(card);
    }
    if market_cache.is_empty() {
        Err("no stock data returned".to_string())
    } else {
        Ok(market_cache)
    }
}

pub(super) fn parse_headlines_feed(payload: &str) -> Result<Vec<Headline>, String> {
    let mut headlines = Vec::new();
    for raw_line in payload.lines() {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        let fields: Vec<&str> = line.split('|').collect();
        if fields.first().copied().unwrap_or_default() == "HEADLINE" && fields.len() >= 5 {
            headlines.push(Headline {
                title: fields[1].to_string(),
                summary: fields[2].to_string(),
                published: fields[3].to_string(),
                link: fields[4].to_string(),
            });
        }
    }
    if headlines.is_empty() {
        Err("no headlines returned".to_string())
    } else {
        Ok(headlines)
    }
}

pub(super) fn parse_football_feed(payload: &str) -> Result<FootballData, String> {
    let mut leagues = Vec::new();
    let mut current_slug = "championship".to_string();
    let mut current_name = "Championship".to_string();
    let mut football_snapshot = None;

    for raw_line in payload.lines() {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        let fields: Vec<&str> = line.split('|').collect();
        match fields.first().copied().unwrap_or_default() {
            "LEAGUECURRENT" if fields.len() >= 3 => {
                current_slug = fields[1].to_string();
                current_name = fields[2].to_string();
            }
            "LEAGUE" if fields.len() >= 3 => {
                let league = league_snapshot_mut(&mut leagues, fields[1], fields[2]);
                league.name = fields[2].to_string();
            }
            "FOOTDATE" if fields.len() >= 3 => {
                league_snapshot_mut(&mut leagues, fields[1], fields[1]).snapshot =
                    fields[2].to_string();
            }
            "FOOTNEXT" if fields.len() >= 3 => {
                league_snapshot_mut(&mut leagues, fields[1], fields[1]).next_matchday =
                    (!fields[2].is_empty()).then(|| fields[2].to_string());
            }
            "TABLE" if fields.len() >= 11 => {
                league_snapshot_mut(&mut leagues, fields[1], fields[1])
                    .table
                    .push(TeamTableRow {
                        rank: fields[2].parse().unwrap_or_default(),
                        team: fields[3].to_string(),
                        played: fields[4].parse().unwrap_or_default(),
                        won: fields[5].parse().unwrap_or_default(),
                        drawn: fields[6].parse().unwrap_or_default(),
                        lost: fields[7].parse().unwrap_or_default(),
                        goal_diff: fields[8].parse().unwrap_or_default(),
                        points: fields[9].parse().unwrap_or_default(),
                        team_slug: fields[10].to_string(),
                    });
            }
            "MATCH" if fields.len() >= 5 => {
                let league = league_snapshot_mut(&mut leagues, fields[1], fields[1]);
                league.matches.push(MatchSummary {
                    status: fields[2].to_string(),
                    when: fields[3].to_string(),
                    summary: fields[4].to_string(),
                });
            }
            _ => {}
        }
    }

    if let Some(league) = leagues.iter().find(|league| league.slug == current_slug) {
        if !league.snapshot.is_empty() {
            football_snapshot = Some(league.snapshot.clone());
        }
    }

    if leagues.is_empty() {
        Err("no football data returned".to_string())
    } else {
        Ok(FootballData {
            leagues,
            football_league_slug: current_slug,
            football_league_name: current_name,
            football_snapshot,
        })
    }
}

pub(super) fn parse_cricket_feed(payload: &str) -> Result<CricketStatus, String> {
    for raw_line in payload.lines() {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        let fields: Vec<&str> = line.split('|').collect();
        if fields.first().copied().unwrap_or_default() == "CRICKET" && fields.len() >= 4 {
            return Ok(CricketStatus {
                status: fields[1].to_string(),
                summary: fields[2].to_string(),
                detail: fields[3].to_string(),
            });
        }
    }
    Err("no cricket data returned".to_string())
}

pub(super) fn parse_space_feed(payload: &str) -> Result<SpaceData, String> {
    let mut data = SpaceData::default();
    data.headlines.clear();
    for raw_line in payload.lines() {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        let fields: Vec<&str> = line.split('|').collect();
        match fields.first().copied().unwrap_or_default() {
            "SPACEISS" if fields.len() >= 8 => {
                data.timestamp_gmt = fields[1].to_string();
                data.latitude = fields[2].parse().unwrap_or_default();
                data.longitude = fields[3].parse().unwrap_or_default();
                data.altitude_km = fields[4].parse().unwrap_or_default();
                data.velocity_kmh = fields[5].parse().unwrap_or_default();
                data.visibility = fields[6].to_string();
                data.footprint_km = fields[7].parse().unwrap_or_default();
            }
            "SPACEHEADLINE" if fields.len() >= 5 => {
                data.headlines.push(Headline {
                    title: fields[1].to_string(),
                    summary: fields[2].to_string(),
                    published: fields[3].to_string(),
                    link: fields[4].to_string(),
                });
            }
            _ => {}
        }
    }
    if data.timestamp_gmt == "Waiting for ISS telemetry" {
        Err("no space data returned".to_string())
    } else {
        if data.headlines.is_empty() {
            data.headlines.push(Headline {
                title: "No space headlines were returned".to_string(),
                summary: "Try refreshing shortly.".to_string(),
                published: String::new(),
                link: String::new(),
            });
        }
        Ok(data)
    }
}

pub(super) fn parse_economy_feed(payload: &str) -> Result<EconomyData, String> {
    let mut economy = EconomyData::default();
    let mut seen = false;
    for raw_line in payload.lines() {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        let fields: Vec<&str> = line.split('|').collect();
        match fields.first().copied().unwrap_or_default() {
            "ECON" if fields.len() >= 6 => {
                economy.inflation_release = fields[1].to_string();
                economy.inflation_period = fields[2].to_string();
                economy.cpi_annual = fields[3].to_string();
                economy.cpih_annual = fields[4].to_string();
                economy.summary = fields[5].to_string();
                seen = true;
            }
            "ISAEASY" if fields.len() >= 5 => economy.easy_access_isa.push(IsaRate {
                product: fields[2].to_string(),
                rate: fields[3].parse().unwrap_or_default(),
                link: fields[4].to_string(),
            }),
            "ISAFIXED" if fields.len() >= 5 => economy.fixed_isa.push(IsaRate {
                product: fields[2].to_string(),
                rate: fields[3].parse().unwrap_or_default(),
                link: fields[4].to_string(),
            }),
            "MORTGAGE" if fields.len() >= 6 => economy.mortgages.push(MortgageDeal {
                provider: fields[1].to_string(),
                term: fields[2].to_string(),
                rate: fields[3].parse().unwrap_or_default(),
                summary: fields[4].to_string(),
                link: fields[5].to_string(),
            }),
            "BIZ" if fields.len() >= 4 => economy.business_headlines.push(BusinessHeadline {
                title: fields[1].to_string(),
                published: fields[2].to_string(),
                link: fields[3].to_string(),
            }),
            _ => {}
        }
    }
    if seen {
        Ok(economy)
    } else {
        Err("no economy data returned".to_string())
    }
}

pub(super) fn parse_f1_feed(payload: &str) -> Result<F1Data, String> {
    let mut f1 = F1Data::default();
    for raw_line in payload.lines() {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        let fields: Vec<&str> = line.split('|').collect();
        match fields.first().copied().unwrap_or_default() {
            "F1ROUND" => {
                if let Some(value) = fields.get(1) {
                    f1.current_round = (*value).to_string();
                }
            }
            "F1DRIVER" if fields.len() >= 6 => f1.driver_standings.push(F1StandingRow {
                driver_id: fields[1].to_string(),
                position: fields[2].parse().unwrap_or_default(),
                name: fields[3].to_string(),
                team: fields[4].to_string(),
                points: fields[5].parse().unwrap_or_default(),
            }),
            "F1TEAM" if fields.len() >= 5 => f1.constructor_standings.push(F1ConstructorRow {
                constructor_id: fields[1].to_string(),
                position: fields[2].parse().unwrap_or_default(),
                name: fields[3].to_string(),
                points: fields[4].parse().unwrap_or_default(),
            }),
            "F1RESULT" if fields.len() >= 7 => f1.completed_races.push(F1RaceResult {
                round: fields[1].parse().unwrap_or_default(),
                race_name: fields[2].to_string(),
                podium: fields[6].to_string(),
            }),
            "F1NEXT" if fields.len() >= 5 => f1.upcoming_races.push(F1UpcomingRace {
                round: fields[1].parse().unwrap_or_default(),
                race_name: fields[2].to_string(),
                race_time_gmt: fields[3].to_string(),
            }),
            _ => {}
        }
    }
    if f1.driver_standings.is_empty() && f1.constructor_standings.is_empty() {
        Err("no f1 data returned".to_string())
    } else {
        Ok(f1)
    }
}

pub(super) fn parse_f1_race_detail(payload: &str) -> Result<F1RaceDetail, String> {
    let mut detail = F1RaceDetail::default();

    for raw_line in payload.lines() {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        let fields: Vec<&str> = line.split('|').collect();
        match fields.first().copied().unwrap_or_default() {
            "F1RACEINFO" if fields.len() >= 12 => {
                detail.round = fields[1].parse().unwrap_or_default();
                detail.race_name = fields[2].to_string();
                detail.circuit_name = fields[3].to_string();
                detail.locality = fields[4].to_string();
                detail.country = fields[5].to_string();
                detail.race_time_gmt = fields[6].to_string();
                detail.qualifying_time_gmt = fields[7].to_string();
                detail.sprint_qualifying_time_gmt = fields[8].to_string();
                detail.sprint_time_gmt = fields[9].to_string();
                detail.fastest_lap_driver = fields[10].to_string();
                detail.fastest_lap_time = fields[11].to_string();
            }
            "F1QUALI" if fields.len() >= 7 => detail.qualifying_results.push(F1QualifyingEntry {
                position: fields[1].parse().unwrap_or_default(),
                driver: fields[2].to_string(),
                constructor: fields[3].to_string(),
                q1: fields[4].to_string(),
                q2: fields[5].to_string(),
                q3: fields[6].to_string(),
            }),
            "F1SPRINTQUALI" if fields.len() >= 5 => {
                detail
                    .sprint_qualifying_results
                    .push(F1SprintQualifyingEntry {
                        position: fields[1].parse().unwrap_or_default(),
                        driver: fields[2].to_string(),
                        constructor: fields[3].to_string(),
                        grid: fields[4].to_string(),
                    })
            }
            "F1SPRINT" if fields.len() >= 8 => detail.sprint_results.push(F1ClassificationEntry {
                position: fields[1].parse().unwrap_or_default(),
                driver: fields[2].to_string(),
                constructor: fields[3].to_string(),
                grid: fields[4].to_string(),
                laps: fields[5].to_string(),
                finish: fields[6].to_string(),
                points: fields[7].to_string(),
            }),
            "F1RACERESULT" if fields.len() >= 8 => {
                detail.race_results.push(F1ClassificationEntry {
                    position: fields[1].parse().unwrap_or_default(),
                    driver: fields[2].to_string(),
                    constructor: fields[3].to_string(),
                    grid: fields[4].to_string(),
                    laps: fields[5].to_string(),
                    finish: fields[6].to_string(),
                    points: fields[7].to_string(),
                })
            }
            _ => {}
        }
    }

    if detail.race_name.is_empty() {
        Err("no F1 race detail returned".to_string())
    } else {
        Ok(detail)
    }
}

pub(super) fn parse_f1_participant_detail(payload: &str) -> Result<F1ParticipantDetail, String> {
    let mut detail = F1ParticipantDetail::default();

    for raw_line in payload.lines() {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        let fields: Vec<&str> = line.split('|').collect();
        match fields.first().copied().unwrap_or_default() {
            "F1PINFO" if fields.len() >= 6 => {
                detail.kind = if fields[1] == "constructor" {
                    F1ParticipantKind::Constructor
                } else {
                    F1ParticipantKind::Driver
                };
                detail.id = fields[2].to_string();
                detail.name = fields[3].to_string();
                detail.subtitle = fields[4].to_string();
                detail.points = fields[5].parse().unwrap_or_default();
            }
            "F1PDRIVER" if fields.len() >= 8 => detail.driver_weekends.push(F1DriverWeekend {
                round: fields[1].parse().unwrap_or_default(),
                race_name: fields[2].to_string(),
                qualifying: fields[3].to_string(),
                sprint: fields[4].to_string(),
                grid: fields[5].to_string(),
                finish: fields[6].to_string(),
                points: fields[7].parse().unwrap_or_default(),
            }),
            "F1PCON" if fields.len() >= 9 => {
                detail.constructor_weekends.push(F1ConstructorWeekendRow {
                    round: fields[1].parse().unwrap_or_default(),
                    race_name: fields[2].to_string(),
                    driver: fields[3].to_string(),
                    qualifying: fields[4].to_string(),
                    sprint: fields[5].to_string(),
                    grid: fields[6].to_string(),
                    finish: fields[7].to_string(),
                    points: fields[8].parse().unwrap_or_default(),
                })
            }
            _ => {}
        }
    }

    if detail.id.is_empty() {
        Err("no F1 participant detail returned".to_string())
    } else {
        Ok(detail)
    }
}

fn league_snapshot_mut<'a>(
    leagues: &'a mut Vec<LeagueSnapshot>,
    slug: &str,
    name: &str,
) -> &'a mut LeagueSnapshot {
    if let Some(index) = leagues.iter().position(|league| league.slug == slug) {
        return &mut leagues[index];
    }
    leagues.push(LeagueSnapshot {
        slug: slug.to_string(),
        name: name.to_string(),
        snapshot: String::new(),
        next_matchday: None,
        table: Vec::new(),
        matches: Vec::new(),
    });
    leagues.last_mut().expect("league inserted")
}

fn market_snapshot_mut<'a>(
    snapshots: &'a mut Vec<MarketSnapshot>,
    range_code: &str,
) -> &'a mut MarketSnapshot {
    if let Some(index) = snapshots
        .iter()
        .position(|snapshot| snapshot.range_code == range_code)
    {
        return &mut snapshots[index];
    }
    snapshots.push(MarketSnapshot {
        range_code: range_code.to_string(),
        cards: Vec::new(),
    });
    snapshots.last_mut().expect("market snapshot inserted")
}

pub(super) fn parse_team_detail(payload: &str) -> Result<TeamDetail, String> {
    let mut team = String::new();
    let mut form = String::from("No recent form available");
    let mut season_matches = Vec::new();

    for raw_line in payload.lines() {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }

        let fields: Vec<&str> = line.split('|').collect();
        match fields.first().copied().unwrap_or_default() {
            "TEAM" => {
                if fields.len() >= 3 {
                    team = fields[1].to_string();
                    form = fields[2].to_string();
                }
            }
            "GAME" => {
                if fields.len() >= 10 {
                    season_matches.push(TeamSeasonMatch {
                        when: fields[1].to_string(),
                        summary: fields[2].to_string(),
                        result: fields[3].to_string(),
                        status: fields[4].to_string(),
                        competition: fields[5].to_string(),
                        is_non_league: fields[6] == "1",
                        match_path: fields[7].to_string(),
                        attendance: fields[8].to_string(),
                        scorers: fields[9].to_string(),
                    });
                }
            }
            _ => {}
        }
    }

    if team.is_empty() {
        return Err("team detail response was incomplete".to_string());
    }

    Ok(TeamDetail {
        team,
        form,
        season_matches,
    })
}

pub(super) fn parse_match_detail(payload: &str) -> Result<MatchDetail, String> {
    let mut detail = MatchDetail::default();

    for raw_line in payload.lines() {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }

        let fields: Vec<&str> = line.split('|').collect();
        match fields.first().copied().unwrap_or_default() {
            "MINFO" if fields.len() >= 8 => {
                detail.title = fields[1].to_string();
                detail.date_label = fields[2].to_string();
                detail.competition = fields[3].to_string();
                detail.kickoff = fields[4].to_string();
                detail.venue = fields[5].to_string();
                detail.attendance = fields[6].to_string();
                detail.referee = fields[7].to_string();
            }
            "MSCORER" if fields.len() >= 2 => detail.scorers.push(fields[1].to_string()),
            "MBOOK" if fields.len() >= 2 => detail.bookings.push(fields[1].to_string()),
            "MSEND" if fields.len() >= 2 => detail.dismissals.push(fields[1].to_string()),
            "MNOTE" if fields.len() >= 2 => detail.notes.push(fields[1].to_string()),
            "MLINEUP" if fields.len() >= 5 => match fields[1] {
                "home" => {
                    detail.home_team = fields[2].to_string();
                    detail.home_manager = fields[3].to_string();
                    if !fields[4].is_empty() {
                        detail.home_starters.push(fields[4].to_string());
                    }
                }
                "away" => {
                    detail.away_team = fields[2].to_string();
                    detail.away_manager = fields[3].to_string();
                    if !fields[4].is_empty() {
                        detail.away_starters.push(fields[4].to_string());
                    }
                }
                _ => {}
            },
            "MSUB" if fields.len() >= 5 => match fields[1] {
                "home" => {
                    detail.home_team = fields[2].to_string();
                    detail.home_manager = fields[3].to_string();
                    if !fields[4].is_empty() {
                        detail.home_substitutes.push(fields[4].to_string());
                    }
                }
                "away" => {
                    detail.away_team = fields[2].to_string();
                    detail.away_manager = fields[3].to_string();
                    if !fields[4].is_empty() {
                        detail.away_substitutes.push(fields[4].to_string());
                    }
                }
                _ => {}
            },
            _ => {}
        }
    }

    if detail.title == "Loading match detail" {
        Err("match detail response was incomplete".to_string())
    } else {
        Ok(detail)
    }
}

pub(super) fn parse_article_detail(payload: &str) -> Result<ArticleDetail, String> {
    let mut detail = ArticleDetail {
        title: String::new(),
        summary: String::new(),
        published: String::new(),
        byline: String::new(),
        link: String::new(),
        paragraphs: Vec::new(),
    };

    for raw_line in payload.lines() {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }

        let fields: Vec<&str> = line.split('|').collect();
        match fields.first().copied().unwrap_or_default() {
            "ARTICLE" => {
                if fields.len() >= 6 {
                    detail.title = fields[1].to_string();
                    detail.summary = fields[2].to_string();
                    detail.published = fields[3].to_string();
                    detail.byline = fields[4].to_string();
                    detail.link = fields[5].to_string();
                }
            }
            "PARA" => {
                if let Some(paragraph) = fields.get(1) {
                    detail.paragraphs.push((*paragraph).to_string());
                }
            }
            _ => {}
        }
    }

    if detail.title.is_empty() {
        return Err("article detail response was incomplete".to_string());
    }

    Ok(detail)
}

pub(super) fn parse_space_telemetry(payload: &str) -> Result<SpaceData, String> {
    let mut data = SpaceData::default();
    data.headlines.clear();
    data.track_points.clear();
    let mut orbit_points = Vec::new();

    for raw_line in payload.lines() {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        let fields: Vec<&str> = line.split('|').collect();
        match fields.first().copied().unwrap_or_default() {
            "SPACEISS" if fields.len() >= 8 => {
                data.timestamp_gmt = fields[1].to_string();
                data.latitude = fields[2].parse().unwrap_or_default();
                data.longitude = fields[3].parse().unwrap_or_default();
                data.altitude_km = fields[4].parse().unwrap_or_default();
                data.velocity_kmh = fields[5].parse().unwrap_or_default();
                data.visibility = fields[6].to_string();
                data.footprint_km = fields[7].parse().unwrap_or_default();
            }
            "SPACEPOINT" if fields.len() >= 4 => {
                let timestamp = fields[1].parse().unwrap_or_default();
                let lon = fields[2].parse().unwrap_or_default();
                let lat = fields[3].parse().unwrap_or_default();
                orbit_points.push((timestamp, lon, lat));
            }
            "SPACEPOINT" if fields.len() >= 3 => {
                let sequence = orbit_points.len() as i64;
                let lon = fields[1].parse().unwrap_or_default();
                let lat = fields[2].parse().unwrap_or_default();
                orbit_points.push((sequence, lon, lat));
            }
            _ => {}
        }
    }

    orbit_points.sort_by_key(|point| point.0);
    data.track_points = orbit_points
        .into_iter()
        .map(|(_, lon, lat)| (lon, lat))
        .collect();

    if data.timestamp_gmt == "Waiting for ISS telemetry" {
        Err("iss telemetry response was incomplete".to_string())
    } else {
        Ok(data)
    }
}

pub(super) fn parse_iss_orbit(payload: &str) -> Result<Vec<(f64, f64)>, String> {
    let mut track_points = Vec::new();

    for raw_line in payload.lines() {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        let fields: Vec<&str> = line.split('|').collect();
        if fields.first().copied().unwrap_or_default() == "SPACEPOINT" && fields.len() >= 4 {
            let timestamp = fields[1].parse().unwrap_or_default();
            let lon = fields[2].parse().unwrap_or_default();
            let lat = fields[3].parse().unwrap_or_default();
            track_points.push((timestamp, lon, lat));
        } else if fields.first().copied().unwrap_or_default() == "SPACEPOINT" && fields.len() >= 3 {
            let sequence = track_points.len() as i64;
            let lon = fields[1].parse().unwrap_or_default();
            let lat = fields[2].parse().unwrap_or_default();
            track_points.push((sequence, lon, lat));
        }
    }

    if track_points.is_empty() {
        Err("iss orbit response was incomplete".to_string())
    } else {
        track_points.sort_by_key(|point| point.0);
        Ok(track_points
            .into_iter()
            .map(|(_, lon, lat)| (lon, lat))
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::{
        parse_f1_feed, parse_iss_orbit, parse_match_detail, parse_space_telemetry,
        parse_team_detail,
    };

    #[test]
    fn parses_f1_feed_with_results_and_upcoming() {
        let payload = "\
F1ROUND|2\n\
F1DRIVER|norris|1|Lando Norris|McLaren|44\n\
F1TEAM|mclaren|1|McLaren|44\n\
F1RESULT|1|Australian Grand Prix|2026-03-08 04:00 GMT|Lando Norris|McLaren|Norris P1 / Russell P2 / Leclerc P3\n\
F1NEXT|3|Japanese Grand Prix|2026-03-29 05:00 GMT|2026-03-28 06:00 GMT\n";

        let f1 = parse_f1_feed(payload).expect("f1 parsed");
        assert_eq!(f1.current_round, "2");
        assert_eq!(f1.driver_standings.len(), 1);
        assert_eq!(f1.constructor_standings.len(), 1);
        assert_eq!(
            f1.completed_races[0].podium,
            "Norris P1 / Russell P2 / Leclerc P3"
        );
        assert_eq!(f1.upcoming_races[0].race_name, "Japanese Grand Prix");
    }

    #[test]
    fn parses_team_detail_with_non_league_flag() {
        let payload = "\
TEAM|Coventry City|W W D\n\
GAME|12 Aug|Coventry City 2-1 Luton Town|W|FT|Championship|0|match/1|30123|Simms 2\n\
GAME|15 Aug|Bristol Rovers 0-1 Coventry City|W|FT|EFL Cup|1|match/2|22011|Wright\n";

        let detail = parse_team_detail(payload).expect("team detail parsed");
        assert_eq!(detail.team, "Coventry City");
        assert_eq!(detail.season_matches.len(), 2);
        assert_eq!(
            detail.season_matches[1].summary,
            "Bristol Rovers 0-1 Coventry City"
        );
        assert_eq!(detail.season_matches[1].result, "W");
        assert!(!detail.season_matches[0].is_non_league);
        assert!(detail.season_matches[1].is_non_league);
    }

    #[test]
    fn parses_match_detail_lineups() {
        let payload = "\
MINFO|Coventry City 2-1 Luton Town|12 Aug 2026|Championship|19:45|CBS Arena|30123|A Ref\n\
MSCORER|Simms 12\n\
MLINEUP|home|Coventry City|Frank Lampard|Ben Wilson\n\
MLINEUP|away|Luton Town|Rob Edwards|Thomas Kaminski\n\
MSUB|home|Coventry City|Frank Lampard|Ellis Simms\n";

        let detail = parse_match_detail(payload).expect("match detail parsed");
        assert_eq!(detail.title, "Coventry City 2-1 Luton Town");
        assert_eq!(detail.home_starters, vec!["Ben Wilson"]);
        assert_eq!(detail.away_starters, vec!["Thomas Kaminski"]);
        assert_eq!(detail.home_substitutes, vec!["Ellis Simms"]);
    }

    #[test]
    fn parses_space_telemetry_track_points() {
        let payload = "\
SPACEISS|2026-03-21 10:00 GMT|51.5|-0.1|420.0|27600.0|daylight|4500.0\n\
SPACEPOINT|-0.1|51.5\n\
SPACEPOINT|1.0|52.0\n";

        let data = parse_space_telemetry(payload).expect("iss telemetry parsed");
        assert_eq!(data.track_points.len(), 2);
        assert_eq!(data.track_points[0], (-0.1, 51.5));
    }

    #[test]
    fn parses_iss_orbit_points_only() {
        let payload = "\
SPACEPOINT|-0.1|51.5\n\
SPACEPOINT|1.0|52.0\n";

        let points = parse_iss_orbit(payload).expect("iss orbit parsed");
        assert_eq!(points.len(), 2);
        assert_eq!(points[1], (1.0, 52.0));
    }

    #[test]
    fn parses_iss_orbit_points_sorted_by_timestamp() {
        let payload = "\
SPACEPOINT|200|1.0|52.0\n\
SPACEPOINT|100|-0.1|51.5\n";

        let points = parse_iss_orbit(payload).expect("iss orbit parsed");
        assert_eq!(points.len(), 2);
        assert_eq!(points[0], (-0.1, 51.5));
        assert_eq!(points[1], (1.0, 52.0));
    }
}
