use std::path::PathBuf;
use std::process::Command;

#[derive(Clone, Debug)]
pub struct StockCard {
    pub symbol: String,
    pub label: String,
    pub price: f64,
    pub change_pct: f64,
    pub period_label: String,
    pub start_label: String,
    pub end_label: String,
    pub low: f64,
    pub high: f64,
    pub series: Vec<f64>,
}

impl StockCard {
    pub fn change_label(&self) -> String {
        format!("{:+.2}%", self.change_pct)
    }
}

#[derive(Clone, Debug)]
pub struct Headline {
    pub title: String,
    pub summary: String,
    pub published: String,
    pub link: String,
}

#[derive(Clone, Debug)]
pub struct ArticleDetail {
    pub title: String,
    pub summary: String,
    pub published: String,
    pub byline: String,
    pub link: String,
    pub paragraphs: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct TeamTableRow {
    pub rank: u32,
    pub team: String,
    pub played: u32,
    pub won: u32,
    pub drawn: u32,
    pub lost: u32,
    pub goal_diff: i32,
    pub points: i32,
    pub team_slug: String,
}

#[derive(Clone, Debug)]
pub struct MatchSummary {
    pub when: String,
    pub status: String,
    pub summary: String,
    pub result: String,
    pub competition: String,
    pub is_non_league: bool,
}

#[derive(Clone, Debug)]
pub struct CricketStatus {
    pub status: String,
    pub summary: String,
    pub detail: String,
}

impl Default for CricketStatus {
    fn default() -> Self {
        Self {
            status: "Checking live cricket...".to_string(),
            summary: "Waiting for England match data".to_string(),
            detail: "The dashboard will fill this panel when the first refresh completes."
                .to_string(),
        }
    }
}

#[derive(Clone, Debug)]
pub struct F1StandingRow {
    pub position: u32,
    pub name: String,
    pub team: String,
    pub points: u32,
}

#[derive(Clone, Debug)]
pub struct F1ConstructorRow {
    pub position: u32,
    pub name: String,
    pub points: u32,
}

#[derive(Clone, Debug)]
pub struct F1RaceResult {
    pub round: u32,
    pub race_name: String,
    pub date_gmt: String,
    pub winner: String,
    pub constructor: String,
    pub podium: String,
}

#[derive(Clone, Debug)]
pub struct F1UpcomingRace {
    pub round: u32,
    pub race_name: String,
    pub race_time_gmt: String,
    pub qualifying_time_gmt: String,
}

#[derive(Clone, Debug)]
pub struct F1Data {
    pub current_round: String,
    pub driver_standings: Vec<F1StandingRow>,
    pub constructor_standings: Vec<F1ConstructorRow>,
    pub completed_races: Vec<F1RaceResult>,
    pub upcoming_races: Vec<F1UpcomingRace>,
}

impl Default for F1Data {
    fn default() -> Self {
        Self {
            current_round: "loading".to_string(),
            driver_standings: Vec::new(),
            constructor_standings: Vec::new(),
            completed_races: Vec::new(),
            upcoming_races: Vec::new(),
        }
    }
}

#[derive(Clone, Debug)]
pub struct SpaceData {
    pub timestamp_gmt: String,
    pub latitude: f64,
    pub longitude: f64,
    pub altitude_km: f64,
    pub velocity_kmh: f64,
    pub visibility: String,
    pub footprint_km: f64,
    pub headlines: Vec<Headline>,
}

impl Default for SpaceData {
    fn default() -> Self {
        Self {
            timestamp_gmt: "Waiting for ISS telemetry".to_string(),
            latitude: 0.0,
            longitude: 0.0,
            altitude_km: 0.0,
            velocity_kmh: 0.0,
            visibility: "unknown".to_string(),
            footprint_km: 0.0,
            headlines: vec![Headline {
                title: "Loading live space headlines".to_string(),
                summary: "The first refresh will populate this pane.".to_string(),
                published: String::new(),
                link: String::new(),
            }],
        }
    }
}

#[derive(Clone, Debug)]
pub struct IsaRate {
    pub product: String,
    pub rate: f64,
    pub link: String,
}

#[derive(Clone, Debug)]
pub struct BusinessHeadline {
    pub title: String,
    pub published: String,
    pub link: String,
}

#[derive(Clone, Debug)]
pub struct MortgageDeal {
    pub provider: String,
    pub term: String,
    pub rate: f64,
    pub summary: String,
    pub link: String,
}

#[derive(Clone, Debug)]
pub struct EconomyData {
    pub inflation_release: String,
    pub inflation_period: String,
    pub cpi_annual: String,
    pub cpih_annual: String,
    pub summary: String,
    pub easy_access_isa: Vec<IsaRate>,
    pub fixed_isa: Vec<IsaRate>,
    pub mortgages: Vec<MortgageDeal>,
    pub business_headlines: Vec<BusinessHeadline>,
}

impl Default for EconomyData {
    fn default() -> Self {
        Self {
            inflation_release: "Checking ONS inflation".to_string(),
            inflation_period: String::new(),
            cpi_annual: "--".to_string(),
            cpih_annual: "--".to_string(),
            summary: "Loading UK economy snapshot...".to_string(),
            easy_access_isa: Vec::new(),
            fixed_isa: Vec::new(),
            mortgages: Vec::new(),
            business_headlines: Vec::new(),
        }
    }
}

#[derive(Clone, Debug)]
pub struct DashboardData {
    pub stocks: Vec<StockCard>,
    pub headlines: Vec<Headline>,
    pub table: Vec<TeamTableRow>,
    pub matches: Vec<MatchSummary>,
    pub cricket: CricketStatus,
    pub f1: F1Data,
    pub space: SpaceData,
    pub economy: EconomyData,
    pub football_league_slug: String,
    pub football_league_name: String,
    pub updated_at: Option<String>,
    pub football_snapshot: Option<String>,
}

impl DashboardData {
    pub fn loading() -> Self {
        Self {
            stocks: vec![
                StockCard {
                    symbol: "META".to_string(),
                    label: "Loading market data".to_string(),
                    price: 0.0,
                    change_pct: 0.0,
                    period_label: "1W".to_string(),
                    start_label: String::new(),
                    end_label: String::new(),
                    low: 0.0,
                    high: 0.0,
                    series: vec![0.0, 1.0, 2.0, 3.0, 4.0, 3.0, 2.0, 1.0],
                },
                StockCard {
                    symbol: "VWRP".to_string(),
                    label: "Loading market data".to_string(),
                    price: 0.0,
                    change_pct: 0.0,
                    period_label: "1W".to_string(),
                    start_label: String::new(),
                    end_label: String::new(),
                    low: 0.0,
                    high: 0.0,
                    series: vec![1.0, 2.0, 3.0, 4.0, 3.0, 2.0, 1.0, 0.0],
                },
                StockCard {
                    symbol: "HSBC AW".to_string(),
                    label: "Loading market data".to_string(),
                    price: 0.0,
                    change_pct: 0.0,
                    period_label: "1W".to_string(),
                    start_label: String::new(),
                    end_label: String::new(),
                    low: 0.0,
                    high: 0.0,
                    series: vec![0.0, 0.5, 1.2, 1.8, 1.3, 1.9, 2.2, 2.5],
                },
            ],
            headlines: vec![Headline {
                title: "Collecting latest BBC headlines...".to_string(),
                summary: "The news pane will become selectable once the first refresh completes."
                    .to_string(),
                published: String::new(),
                link: String::new(),
            }],
            table: Vec::new(),
            matches: vec![MatchSummary {
                when: "--".to_string(),
                status: "...".to_string(),
                summary: "Waiting for live Championship data".to_string(),
                result: String::new(),
                competition: "Championship".to_string(),
                is_non_league: false,
            }],
            cricket: CricketStatus::default(),
            f1: F1Data::default(),
            space: SpaceData::default(),
            economy: EconomyData::default(),
            football_league_slug: "championship".to_string(),
            football_league_name: "Championship".to_string(),
            updated_at: None,
            football_snapshot: None,
        }
    }
}

#[derive(Clone, Debug)]
pub struct TeamDetail {
    pub team: String,
    pub form: String,
    pub season_matches: Vec<MatchSummary>,
}

pub fn fetch_dashboard(range_code: &str, league_code: &str) -> Result<DashboardData, String> {
    let output = run_helper(["dashboard", range_code, league_code])?;
    parse_dashboard(&output)
}

pub fn fetch_team_detail(team_slug: &str, team_name: &str) -> Result<TeamDetail, String> {
    let output = run_helper(["team", team_slug, team_name])?;
    parse_team_detail(&output)
}

pub fn fetch_article_detail(link: &str) -> Result<ArticleDetail, String> {
    let output = run_helper(["news", link])?;
    parse_article_detail(&output)
}

fn run_helper<const N: usize>(args: [&str; N]) -> Result<String, String> {
    let script_path = helper_script_path();
    let output = Command::new("python3")
        .arg(script_path)
        .args(args)
        .output()
        .map_err(|error| format!("failed to start helper: {error}"))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(if stderr.is_empty() {
            "helper exited unsuccessfully".to_string()
        } else {
            stderr
        });
    }

    String::from_utf8(output.stdout)
        .map_err(|error| format!("helper output was not utf-8: {error}"))
}

fn helper_script_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("scripts")
        .join("fetch_data.py")
}

fn parse_dashboard(payload: &str) -> Result<DashboardData, String> {
    let mut data = DashboardData::loading();
    data.stocks.clear();
    data.headlines.clear();
    data.table.clear();
    data.matches.clear();
    data.f1 = F1Data::default();
    data.space = SpaceData::default();
    data.economy = EconomyData::default();

    for raw_line in payload.lines() {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }

        let fields: Vec<&str> = line.split('|').collect();
        match fields.first().copied().unwrap_or_default() {
            "STOCK" => {
                if fields.len() < 11 {
                    continue;
                }
                let series = fields[10]
                    .split(',')
                    .filter_map(|value| value.parse::<f64>().ok())
                    .collect::<Vec<_>>();
                data.stocks.push(StockCard {
                    symbol: fields[1].to_string(),
                    label: fields[2].to_string(),
                    price: fields[3].parse().unwrap_or_default(),
                    change_pct: fields[4].parse().unwrap_or_default(),
                    period_label: fields[5].to_string(),
                    start_label: fields[6].to_string(),
                    end_label: fields[7].to_string(),
                    low: fields[8].parse().unwrap_or_default(),
                    high: fields[9].parse().unwrap_or_default(),
                    series,
                });
            }
            "HEADLINE" => {
                if fields.len() < 5 {
                    continue;
                }
                data.headlines.push(Headline {
                    title: fields[1].to_string(),
                    summary: fields[2].to_string(),
                    published: fields[3].to_string(),
                    link: fields[4].to_string(),
                });
            }
            "TABLE" => {
                if fields.len() < 10 {
                    continue;
                }
                data.table.push(TeamTableRow {
                    rank: fields[1].parse().unwrap_or_default(),
                    team: fields[2].to_string(),
                    played: fields[3].parse().unwrap_or_default(),
                    won: fields[4].parse().unwrap_or_default(),
                    drawn: fields[5].parse().unwrap_or_default(),
                    lost: fields[6].parse().unwrap_or_default(),
                    goal_diff: fields[7].parse().unwrap_or_default(),
                    points: fields[8].parse().unwrap_or_default(),
                    team_slug: fields[9].to_string(),
                });
            }
            "MATCH" => {
                if fields.len() < 4 {
                    continue;
                }
                data.matches.push(MatchSummary {
                    status: fields[1].to_string(),
                    when: fields[2].to_string(),
                    summary: fields[3].to_string(),
                    result: String::new(),
                    competition: data.football_league_name.clone(),
                    is_non_league: false,
                });
            }
            "LEAGUE" => {
                if fields.len() < 3 {
                    continue;
                }
                data.football_league_slug = fields[1].to_string();
                data.football_league_name = fields[2].to_string();
            }
            "CRICKET" => {
                if fields.len() < 4 {
                    continue;
                }
                data.cricket = CricketStatus {
                    status: fields[1].to_string(),
                    summary: fields[2].to_string(),
                    detail: fields[3].to_string(),
                };
            }
            "SPACEISS" => {
                if fields.len() < 8 {
                    continue;
                }
                data.space = SpaceData {
                    timestamp_gmt: fields[1].to_string(),
                    latitude: fields[2].parse().unwrap_or_default(),
                    longitude: fields[3].parse().unwrap_or_default(),
                    altitude_km: fields[4].parse().unwrap_or_default(),
                    velocity_kmh: fields[5].parse().unwrap_or_default(),
                    visibility: fields[6].to_string(),
                    footprint_km: fields[7].parse().unwrap_or_default(),
                    headlines: Vec::new(),
                };
            }
            "SPACEHEADLINE" => {
                if fields.len() < 5 {
                    continue;
                }
                data.space.headlines.push(Headline {
                    title: fields[1].to_string(),
                    summary: fields[2].to_string(),
                    published: fields[3].to_string(),
                    link: fields[4].to_string(),
                });
            }
            "ECON" => {
                if fields.len() < 6 {
                    continue;
                }
                data.economy = EconomyData {
                    inflation_release: fields[1].to_string(),
                    inflation_period: fields[2].to_string(),
                    cpi_annual: fields[3].to_string(),
                    cpih_annual: fields[4].to_string(),
                    summary: fields[5].to_string(),
                    easy_access_isa: Vec::new(),
                    fixed_isa: Vec::new(),
                    mortgages: Vec::new(),
                    business_headlines: Vec::new(),
                };
            }
            "ISAEASY" => {
                if fields.len() < 5 {
                    continue;
                }
                data.economy.easy_access_isa.push(IsaRate {
                    product: fields[2].to_string(),
                    rate: fields[3].parse().unwrap_or_default(),
                    link: fields[4].to_string(),
                });
            }
            "ISAFIXED" => {
                if fields.len() < 5 {
                    continue;
                }
                data.economy.fixed_isa.push(IsaRate {
                    product: fields[2].to_string(),
                    rate: fields[3].parse().unwrap_or_default(),
                    link: fields[4].to_string(),
                });
            }
            "BIZ" => {
                if fields.len() < 4 {
                    continue;
                }
                data.economy.business_headlines.push(BusinessHeadline {
                    title: fields[1].to_string(),
                    published: fields[2].to_string(),
                    link: fields[3].to_string(),
                });
            }
            "MORTGAGE" => {
                if fields.len() < 6 {
                    continue;
                }
                data.economy.mortgages.push(MortgageDeal {
                    provider: fields[1].to_string(),
                    term: fields[2].to_string(),
                    rate: fields[3].parse().unwrap_or_default(),
                    summary: fields[4].to_string(),
                    link: fields[5].to_string(),
                });
            }
            "F1ROUND" => {
                if let Some(value) = fields.get(1) {
                    data.f1.current_round = (*value).to_string();
                }
            }
            "F1DRIVER" => {
                if fields.len() < 5 {
                    continue;
                }
                data.f1.driver_standings.push(F1StandingRow {
                    position: fields[1].parse().unwrap_or_default(),
                    name: fields[2].to_string(),
                    team: fields[3].to_string(),
                    points: fields[4].parse().unwrap_or_default(),
                });
            }
            "F1TEAM" => {
                if fields.len() < 4 {
                    continue;
                }
                data.f1.constructor_standings.push(F1ConstructorRow {
                    position: fields[1].parse().unwrap_or_default(),
                    name: fields[2].to_string(),
                    points: fields[3].parse().unwrap_or_default(),
                });
            }
            "F1RESULT" => {
                if fields.len() < 7 {
                    continue;
                }
                data.f1.completed_races.push(F1RaceResult {
                    round: fields[1].parse().unwrap_or_default(),
                    race_name: fields[2].to_string(),
                    date_gmt: fields[3].to_string(),
                    winner: fields[4].to_string(),
                    constructor: fields[5].to_string(),
                    podium: fields[6].to_string(),
                });
            }
            "F1NEXT" => {
                if fields.len() < 5 {
                    continue;
                }
                data.f1.upcoming_races.push(F1UpcomingRace {
                    round: fields[1].parse().unwrap_or_default(),
                    race_name: fields[2].to_string(),
                    race_time_gmt: fields[3].to_string(),
                    qualifying_time_gmt: fields[4].to_string(),
                });
            }
            "FOOTDATE" => {
                if let Some(value) = fields.get(1) {
                    data.football_snapshot = Some((*value).to_string());
                }
            }
            "UPDATED" => {
                if let Some(value) = fields.get(1) {
                    data.updated_at = Some((*value).to_string());
                }
            }
            _ => {}
        }
    }

    if data.stocks.is_empty() {
        return Err("no stock data returned".to_string());
    }

    if data.headlines.is_empty() {
        data.headlines.push(Headline {
            title: "No headlines were returned by the helper.".to_string(),
            summary: "Try another refresh shortly.".to_string(),
            published: String::new(),
            link: String::new(),
        });
    }

    if data.table.is_empty() {
        data.table.push(TeamTableRow {
            rank: 0,
            team: format!("No {} table available", data.football_league_name),
            played: 0,
            won: 0,
            drawn: 0,
            lost: 0,
            goal_diff: 0,
            points: 0,
            team_slug: String::new(),
        });
    }

    if data.matches.is_empty() {
        data.matches.push(MatchSummary {
            when: "--".to_string(),
            status: "...".to_string(),
            summary: format!(
                "No current {} matches were returned",
                data.football_league_name
            ),
            result: String::new(),
            competition: data.football_league_name.clone(),
            is_non_league: false,
        });
    }

    if data.space.headlines.is_empty() {
        data.space.headlines.push(Headline {
            title: "No space headlines were returned".to_string(),
            summary: "Try refreshing shortly.".to_string(),
            published: String::new(),
            link: String::new(),
        });
    }

    Ok(data)
}

fn parse_team_detail(payload: &str) -> Result<TeamDetail, String> {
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
                if fields.len() >= 7 {
                    season_matches.push(MatchSummary {
                        when: fields[1].to_string(),
                        summary: fields[2].to_string(),
                        result: fields[3].to_string(),
                        status: fields[4].to_string(),
                        competition: fields[5].to_string(),
                        is_non_league: fields[6] == "1",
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

fn parse_article_detail(payload: &str) -> Result<ArticleDetail, String> {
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
