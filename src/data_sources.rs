use std::env;
use std::path::{Path, PathBuf};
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
pub struct MarketSnapshot {
    pub range_code: String,
    pub cards: Vec<StockCard>,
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
pub struct LeagueSnapshot {
    pub slug: String,
    pub name: String,
    pub snapshot: String,
    pub table: Vec<TeamTableRow>,
    pub matches: Vec<MatchSummary>,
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
    pub track_points: Vec<(f64, f64)>,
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
            track_points: Vec::new(),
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
    pub market_cache: Vec<MarketSnapshot>,
    pub headlines: Vec<Headline>,
    pub table: Vec<TeamTableRow>,
    pub matches: Vec<MatchSummary>,
    pub leagues: Vec<LeagueSnapshot>,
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
            market_cache: vec![MarketSnapshot {
                range_code: "1W".to_string(),
                cards: vec![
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
                        symbol: "HSBC FTSE ALL WORLD".to_string(),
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
            }],
            matches: vec![MatchSummary {
                when: "--".to_string(),
                status: "...".to_string(),
                summary: "Waiting for live Championship data".to_string(),
                result: String::new(),
                competition: "Championship".to_string(),
                is_non_league: false,
            }],
            leagues: vec![LeagueSnapshot {
                slug: "championship".to_string(),
                name: "Championship".to_string(),
                snapshot: String::new(),
                table: Vec::new(),
                matches: Vec::new(),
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

#[derive(Clone, Debug)]
pub struct FootballData {
    pub leagues: Vec<LeagueSnapshot>,
    pub football_league_slug: String,
    pub football_league_name: String,
    pub football_snapshot: Option<String>,
}

pub fn fetch_markets() -> Result<Vec<MarketSnapshot>, String> {
    let output = run_helper(["markets"])?;
    parse_markets(&output)
}

pub fn fetch_headlines_feed() -> Result<Vec<Headline>, String> {
    let output = run_helper(["headlines"])?;
    parse_headlines_feed(&output)
}

pub fn fetch_football() -> Result<FootballData, String> {
    let output = run_helper(["football"])?;
    parse_football_feed(&output)
}

pub fn fetch_cricket_feed() -> Result<CricketStatus, String> {
    let output = run_helper(["cricket"])?;
    parse_cricket_feed(&output)
}

pub fn fetch_space_feed() -> Result<SpaceData, String> {
    let output = run_helper(["space"])?;
    parse_space_feed(&output)
}

pub fn fetch_economy_feed() -> Result<EconomyData, String> {
    let output = run_helper(["economy"])?;
    parse_economy_feed(&output)
}

pub fn fetch_f1_feed() -> Result<F1Data, String> {
    let output = run_helper(["f1"])?;
    parse_f1_feed(&output)
}

pub fn fetch_team_detail(team_slug: &str, team_name: &str) -> Result<TeamDetail, String> {
    let output = run_helper(["team", team_slug, team_name])?;
    parse_team_detail(&output)
}

pub fn fetch_article_detail(link: &str) -> Result<ArticleDetail, String> {
    let output = run_helper(["news", link])?;
    parse_article_detail(&output)
}

pub fn fetch_iss_telemetry() -> Result<SpaceData, String> {
    let output = run_helper(["iss"])?;
    parse_space_telemetry(&output)
}

fn run_helper<const N: usize>(args: [&str; N]) -> Result<String, String> {
    let script_path = helper_script_path()?;
    let output = Command::new("python3")
        .arg(&script_path)
        .args(args)
        .output()
        .map_err(|error| {
            format!(
                "failed to start python3 helper at {}: {error}",
                script_path.display()
            )
        })?;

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

fn helper_script_path() -> Result<PathBuf, String> {
    let candidates = helper_script_candidates();

    if let Some(path) = candidates.iter().find(|path| path.is_file()) {
        return Ok(path.clone());
    }

    Err(format!(
        "could not locate fetch_data.py; checked {}",
        candidates
            .into_iter()
            .map(|path| path.display().to_string())
            .collect::<Vec<_>>()
            .join(", ")
    ))
}

fn helper_script_candidates() -> Vec<PathBuf> {
    let mut candidates = Vec::new();

    if let Some(path) = env::var_os("AMSDASH_HELPER") {
        candidates.push(PathBuf::from(path));
    }

    if let Ok(exe_path) = env::current_exe() {
        if let Some(exe_dir) = exe_path.parent() {
            candidates.push(exe_dir.join("fetch_data.py"));

            if let Some(contents_dir) = exe_dir.parent() {
                candidates.push(contents_dir.join("Resources").join("fetch_data.py"));
            }
        }
    }

    candidates.push(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("scripts")
            .join("fetch_data.py"),
    );

    candidates
}

fn parse_markets(payload: &str) -> Result<Vec<MarketSnapshot>, String> {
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

fn parse_headlines_feed(payload: &str) -> Result<Vec<Headline>, String> {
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

fn parse_football_feed(payload: &str) -> Result<FootballData, String> {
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
                    result: String::new(),
                    competition: league.name.clone(),
                    is_non_league: false,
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

fn parse_cricket_feed(payload: &str) -> Result<CricketStatus, String> {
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

fn parse_space_feed(payload: &str) -> Result<SpaceData, String> {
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

fn parse_economy_feed(payload: &str) -> Result<EconomyData, String> {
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

fn parse_f1_feed(payload: &str) -> Result<F1Data, String> {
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
            "F1DRIVER" if fields.len() >= 5 => f1.driver_standings.push(F1StandingRow {
                position: fields[1].parse().unwrap_or_default(),
                name: fields[2].to_string(),
                team: fields[3].to_string(),
                points: fields[4].parse().unwrap_or_default(),
            }),
            "F1TEAM" if fields.len() >= 4 => f1.constructor_standings.push(F1ConstructorRow {
                position: fields[1].parse().unwrap_or_default(),
                name: fields[2].to_string(),
                points: fields[3].parse().unwrap_or_default(),
            }),
            "F1RESULT" if fields.len() >= 7 => f1.completed_races.push(F1RaceResult {
                round: fields[1].parse().unwrap_or_default(),
                race_name: fields[2].to_string(),
                date_gmt: fields[3].to_string(),
                winner: fields[4].to_string(),
                constructor: fields[5].to_string(),
                podium: fields[6].to_string(),
            }),
            "F1NEXT" if fields.len() >= 5 => f1.upcoming_races.push(F1UpcomingRace {
                round: fields[1].parse().unwrap_or_default(),
                race_name: fields[2].to_string(),
                race_time_gmt: fields[3].to_string(),
                qualifying_time_gmt: fields[4].to_string(),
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

fn parse_space_telemetry(payload: &str) -> Result<SpaceData, String> {
    let mut data = SpaceData::default();
    data.headlines.clear();
    data.track_points.clear();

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
            "SPACEPOINT" if fields.len() >= 3 => {
                let lon = fields[1].parse().unwrap_or_default();
                let lat = fields[2].parse().unwrap_or_default();
                data.track_points.push((lon, lat));
            }
            _ => {}
        }
    }

    if data.timestamp_gmt == "Waiting for ISS telemetry" {
        Err("iss telemetry response was incomplete".to_string())
    } else {
        Ok(data)
    }
}
