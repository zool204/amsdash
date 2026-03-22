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
}

#[derive(Clone, Debug)]
pub struct TeamSeasonMatch {
    pub when: String,
    pub status: String,
    pub summary: String,
    pub result: String,
    pub competition: String,
    pub is_non_league: bool,
    pub match_path: String,
    pub attendance: String,
    pub scorers: String,
}

#[derive(Clone, Debug)]
pub struct MatchDetail {
    pub title: String,
    pub date_label: String,
    pub competition: String,
    pub kickoff: String,
    pub venue: String,
    pub attendance: String,
    pub referee: String,
    pub scorers: Vec<String>,
    pub bookings: Vec<String>,
    pub dismissals: Vec<String>,
    pub notes: Vec<String>,
    pub home_team: String,
    pub away_team: String,
    pub home_manager: String,
    pub away_manager: String,
    pub home_starters: Vec<String>,
    pub away_starters: Vec<String>,
    pub home_substitutes: Vec<String>,
    pub away_substitutes: Vec<String>,
}

impl Default for MatchDetail {
    fn default() -> Self {
        Self {
            title: "Loading match detail".to_string(),
            date_label: String::new(),
            competition: String::new(),
            kickoff: String::new(),
            venue: String::new(),
            attendance: String::new(),
            referee: String::new(),
            scorers: Vec::new(),
            bookings: Vec::new(),
            dismissals: Vec::new(),
            notes: Vec::new(),
            home_team: String::new(),
            away_team: String::new(),
            home_manager: String::new(),
            away_manager: String::new(),
            home_starters: Vec::new(),
            away_starters: Vec::new(),
            home_substitutes: Vec::new(),
            away_substitutes: Vec::new(),
        }
    }
}

#[derive(Clone, Debug)]
pub struct LeagueSnapshot {
    pub slug: String,
    pub name: String,
    pub snapshot: String,
    pub next_matchday: Option<String>,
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
    pub driver_id: String,
    pub position: u32,
    pub name: String,
    pub team: String,
    pub points: u32,
}

#[derive(Clone, Debug)]
pub struct F1ConstructorRow {
    pub constructor_id: String,
    pub position: u32,
    pub name: String,
    pub points: u32,
}

#[derive(Clone, Debug)]
pub struct F1RaceResult {
    pub round: u32,
    pub race_name: String,
    pub podium: String,
}

#[derive(Clone, Debug)]
pub struct F1UpcomingRace {
    pub round: u32,
    pub race_name: String,
    pub race_time_gmt: String,
}

#[derive(Clone, Debug)]
pub struct F1QualifyingEntry {
    pub position: u32,
    pub driver: String,
    pub constructor: String,
    pub q1: String,
    pub q2: String,
    pub q3: String,
}

#[derive(Clone, Debug)]
pub struct F1SprintQualifyingEntry {
    pub position: u32,
    pub driver: String,
    pub constructor: String,
    pub grid: String,
}

#[derive(Clone, Debug)]
pub struct F1ClassificationEntry {
    pub position: u32,
    pub driver: String,
    pub constructor: String,
    pub grid: String,
    pub laps: String,
    pub finish: String,
    pub points: String,
}

#[derive(Clone, Debug)]
pub struct F1RaceDetail {
    pub round: u32,
    pub race_name: String,
    pub circuit_name: String,
    pub locality: String,
    pub country: String,
    pub race_time_gmt: String,
    pub qualifying_time_gmt: String,
    pub sprint_qualifying_time_gmt: String,
    pub sprint_time_gmt: String,
    pub fastest_lap_driver: String,
    pub fastest_lap_time: String,
    pub qualifying_results: Vec<F1QualifyingEntry>,
    pub sprint_qualifying_results: Vec<F1SprintQualifyingEntry>,
    pub sprint_results: Vec<F1ClassificationEntry>,
    pub race_results: Vec<F1ClassificationEntry>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum F1ParticipantKind {
    Driver,
    Constructor,
}

#[derive(Clone, Debug)]
pub struct F1DriverWeekend {
    pub round: u32,
    pub race_name: String,
    pub qualifying: String,
    pub sprint: String,
    pub grid: String,
    pub finish: String,
    pub points: u32,
}

#[derive(Clone, Debug)]
pub struct F1ConstructorWeekendRow {
    pub round: u32,
    pub race_name: String,
    pub driver: String,
    pub qualifying: String,
    pub sprint: String,
    pub grid: String,
    pub finish: String,
    pub points: u32,
}

#[derive(Clone, Debug)]
pub struct F1ParticipantDetail {
    pub kind: F1ParticipantKind,
    pub id: String,
    pub name: String,
    pub subtitle: String,
    pub points: u32,
    pub driver_weekends: Vec<F1DriverWeekend>,
    pub constructor_weekends: Vec<F1ConstructorWeekendRow>,
}

impl Default for F1ParticipantDetail {
    fn default() -> Self {
        Self {
            kind: F1ParticipantKind::Driver,
            id: String::new(),
            name: "Loading F1 participant detail".to_string(),
            subtitle: String::new(),
            points: 0,
            driver_weekends: Vec::new(),
            constructor_weekends: Vec::new(),
        }
    }
}

impl Default for F1RaceDetail {
    fn default() -> Self {
        Self {
            round: 0,
            race_name: "Loading F1 race detail".to_string(),
            circuit_name: String::new(),
            locality: String::new(),
            country: String::new(),
            race_time_gmt: String::new(),
            qualifying_time_gmt: String::new(),
            sprint_qualifying_time_gmt: String::new(),
            sprint_time_gmt: String::new(),
            fastest_lap_driver: String::new(),
            fastest_lap_time: String::new(),
            qualifying_results: Vec::new(),
            sprint_qualifying_results: Vec::new(),
            sprint_results: Vec::new(),
            race_results: Vec::new(),
        }
    }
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
            }],
            leagues: vec![LeagueSnapshot {
                slug: "championship".to_string(),
                name: "Championship".to_string(),
                snapshot: String::new(),
                next_matchday: None,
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
    pub season_matches: Vec<TeamSeasonMatch>,
}

#[derive(Clone, Debug)]
pub struct FootballData {
    pub leagues: Vec<LeagueSnapshot>,
    pub football_league_slug: String,
    pub football_league_name: String,
    pub football_snapshot: Option<String>,
}
