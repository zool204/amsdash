use std::collections::{HashMap, HashSet, VecDeque};
use std::io;
use std::process::Command;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::{Duration, Instant};

use crossterm::event::{
    self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode, KeyEventKind, KeyModifiers,
};
use crossterm::execute;
use crossterm::terminal::{
    EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode,
};
use ratatui::backend::CrosstermBackend;
use ratatui::layout::{Alignment, Constraint, Direction, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::symbols;
use ratatui::text::{Line, Span};
use ratatui::widgets::{
    Axis, Block, BorderType, Borders, Cell, Chart, Clear, Dataset, GraphType, List, ListItem,
    Paragraph, Row, Table, Wrap,
    canvas::{Canvas, Line as CanvasLine, Map, MapResolution, Points},
};
use ratatui::{Frame, Terminal};

mod data_sources;

use data_sources::{
    ArticleDetail, BusinessHeadline, CricketStatus, DashboardData, F1Data, F1ParticipantDetail,
    F1ParticipantKind, F1RaceDetail, FootballData, IsaRate, LeagueSnapshot, MatchDetail,
    MatchSummary, MortgageDeal, StockCard, TeamDetail, TeamSeasonMatch, TeamTableRow,
    fetch_article_detail, fetch_cricket_feed, fetch_economy_feed, fetch_f1_feed,
    fetch_f1_participant_detail, fetch_f1_race_detail, fetch_football, fetch_headlines_feed,
    fetch_iss_telemetry, fetch_markets, fetch_match_detail, fetch_space_feed, fetch_team_detail,
};

const REFRESH_INTERVAL: Duration = Duration::from_secs(3600);
const ISS_DETAIL_REFRESH_INTERVAL: Duration = Duration::from_secs(5);
const TICK_RATE: Duration = Duration::from_millis(120);
const TEAM_PREFETCH_CONCURRENCY: usize = 2;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Pane {
    Stocks,
    News,
    Space,
    Table,
    Scores,
    Cricket,
    Economy,
    F1,
}

impl Pane {
    fn next(self) -> Self {
        match self {
            Self::Stocks => Self::News,
            Self::News => Self::Space,
            Self::Space => Self::Table,
            Self::Table => Self::Scores,
            Self::Scores => Self::Cricket,
            Self::Cricket => Self::Economy,
            Self::Economy => Self::F1,
            Self::F1 => Self::Stocks,
        }
    }

    fn previous(self) -> Self {
        match self {
            Self::Stocks => Self::F1,
            Self::News => Self::Stocks,
            Self::Space => Self::News,
            Self::Table => Self::Space,
            Self::Scores => Self::Table,
            Self::Cricket => Self::Scores,
            Self::Economy => Self::Cricket,
            Self::F1 => Self::Economy,
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Stocks => "Markets",
            Self::News => "News",
            Self::Space => "Space",
            Self::Table => "Table",
            Self::Scores => "Scores",
            Self::Cricket => "Cricket",
            Self::Economy => "Economy",
            Self::F1 => "F1",
        }
    }
}

enum View {
    Dashboard,
    TeamDetail,
    SpaceDetail,
    EconomyDetail,
    F1Detail,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum ModalView {
    ArticleDetail,
    MatchDetail,
    F1RaceDetail,
    F1ParticipantDetail,
}

enum WorkerMessage {
    Markets(Result<Vec<data_sources::MarketSnapshot>, String>),
    Headlines(Result<Vec<data_sources::Headline>, String>),
    Football(Result<FootballData, String>),
    Cricket(Result<CricketStatus, String>),
    Space(Result<data_sources::SpaceData, String>),
    Economy(Result<data_sources::EconomyData, String>),
    F1(Result<F1Data, String>),
    TeamFetched {
        team_slug: String,
        result: Result<TeamDetail, String>,
    },
    ArticleDetail(Result<ArticleDetail, String>),
    MatchDetail {
        match_path: String,
        result: Result<MatchDetail, String>,
    },
    F1RaceDetail {
        round: u32,
        result: Result<F1RaceDetail, String>,
    },
    F1ParticipantDetail {
        key: String,
        result: Result<F1ParticipantDetail, String>,
    },
    IssTelemetry(Result<data_sources::SpaceData, String>),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum F1BoardFocus {
    Drivers,
    Constructors,
    Results,
}

impl F1BoardFocus {
    fn next(self) -> Self {
        match self {
            Self::Drivers => Self::Constructors,
            Self::Constructors => Self::Results,
            Self::Results => Self::Drivers,
        }
    }

    fn previous(self) -> Self {
        match self {
            Self::Drivers => Self::Results,
            Self::Constructors => Self::Drivers,
            Self::Results => Self::Constructors,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum FootballLeague {
    Auto,
    PremierLeague,
    Championship,
    LeagueOne,
    LeagueTwo,
    ScottishPremiership,
}

impl FootballLeague {
    fn code(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::PremierLeague => "premier-league",
            Self::Championship => "championship",
            Self::LeagueOne => "league-one",
            Self::LeagueTwo => "league-two",
            Self::ScottishPremiership => "scottish-premiership",
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Auto => "Auto",
            Self::PremierLeague => "Premier League",
            Self::Championship => "Championship",
            Self::LeagueOne => "League One",
            Self::LeagueTwo => "League Two",
            Self::ScottishPremiership => "Scottish Premiership",
        }
    }

    fn next(self) -> Self {
        match self {
            Self::PremierLeague => Self::Championship,
            Self::Championship => Self::LeagueOne,
            Self::LeagueOne => Self::LeagueTwo,
            Self::LeagueTwo => Self::ScottishPremiership,
            Self::ScottishPremiership => Self::PremierLeague,
            Self::Auto => Self::PremierLeague,
        }
    }

    fn previous(self) -> Self {
        match self {
            Self::PremierLeague => Self::ScottishPremiership,
            Self::Championship => Self::PremierLeague,
            Self::LeagueOne => Self::Championship,
            Self::LeagueTwo => Self::LeagueOne,
            Self::ScottishPremiership => Self::LeagueTwo,
            Self::Auto => Self::ScottishPremiership,
        }
    }

    fn from_slug(slug: &str) -> Self {
        match slug {
            "premier-league" => Self::PremierLeague,
            "championship" => Self::Championship,
            "league-one" => Self::LeagueOne,
            "league-two" => Self::LeagueTwo,
            "scottish-premiership" => Self::ScottishPremiership,
            _ => Self::Championship,
        }
    }

    fn active_label(self, dashboard: &DashboardData) -> String {
        if self == Self::Auto {
            dashboard.football_league_name.clone()
        } else {
            self.label().to_string()
        }
    }
}

#[derive(Clone, Copy)]
enum MarketRange {
    OneDay,
    OneWeek,
    OneMonth,
    ThreeMonths,
    SixMonths,
    OneYear,
    FiveYears,
}

impl MarketRange {
    fn code(self) -> &'static str {
        match self {
            Self::OneDay => "1D",
            Self::OneWeek => "1W",
            Self::OneMonth => "1M",
            Self::ThreeMonths => "3M",
            Self::SixMonths => "6M",
            Self::OneYear => "1Y",
            Self::FiveYears => "5Y",
        }
    }

    fn label(self) -> &'static str {
        self.code()
    }

    fn next(self) -> Self {
        match self {
            Self::OneDay => Self::OneWeek,
            Self::OneWeek => Self::OneMonth,
            Self::OneMonth => Self::ThreeMonths,
            Self::ThreeMonths => Self::SixMonths,
            Self::SixMonths => Self::OneYear,
            Self::OneYear => Self::FiveYears,
            Self::FiveYears => Self::OneDay,
        }
    }

    fn previous(self) -> Self {
        match self {
            Self::OneDay => Self::FiveYears,
            Self::OneWeek => Self::OneDay,
            Self::OneMonth => Self::OneWeek,
            Self::ThreeMonths => Self::OneMonth,
            Self::SixMonths => Self::ThreeMonths,
            Self::OneYear => Self::SixMonths,
            Self::FiveYears => Self::OneYear,
        }
    }
}

#[derive(Clone)]
enum EconomySelection {
    EasyIsa(IsaRate),
    FixedIsa(IsaRate),
    Mortgage(MortgageDeal),
    Business(BusinessHeadline),
}

impl EconomySelection {
    fn label(&self) -> String {
        match self {
            Self::EasyIsa(rate) => format!("Easy ISA  {:>4.2}%  {}", rate.rate, rate.product),
            Self::FixedIsa(rate) => format!("Fixed ISA {:>4.2}%  {}", rate.rate, rate.product),
            Self::Mortgage(deal) => {
                format!(
                    "Mortgage {} {:>4.2}%  {}  {}",
                    deal.term, deal.rate, deal.provider, deal.summary
                )
            }
            Self::Business(headline) => {
                format!("Business News  {} ({})", headline.title, headline.published)
            }
        }
    }

    fn sublabel(&self) -> String {
        match self {
            Self::EasyIsa(rate) | Self::FixedIsa(rate) => rate.link.clone(),
            Self::Mortgage(deal) => deal.link.clone(),
            Self::Business(headline) => headline.link.clone(),
        }
    }

    fn open_link(&self) -> Option<&str> {
        match self {
            Self::EasyIsa(rate) | Self::FixedIsa(rate) => Some(rate.link.as_str()),
            Self::Mortgage(deal) => Some(deal.link.as_str()),
            Self::Business(_) => None,
        }
    }

    fn article_link(&self) -> Option<&str> {
        match self {
            Self::Business(headline) => Some(headline.link.as_str()),
            _ => None,
        }
    }
}

struct App {
    dashboard: DashboardData,
    focus: Pane,
    view: View,
    market_range: MarketRange,
    football_league: FootballLeague,
    selected_team: usize,
    selected_news: usize,
    selected_space_news: usize,
    selected_economy: usize,
    selected_f1_driver: usize,
    selected_f1_constructor: usize,
    selected_f1_result: usize,
    economy_detail_scroll: usize,
    f1_driver_scroll: usize,
    f1_constructor_scroll: usize,
    f1_results_scroll: usize,
    f1_board_focus: F1BoardFocus,
    team_detail: Option<TeamDetail>,
    team_detail_selected: usize,
    team_detail_scroll: usize,
    modal: Option<ModalView>,
    article_detail: Option<ArticleDetail>,
    match_detail: Option<MatchDetail>,
    f1_race_detail: Option<F1RaceDetail>,
    f1_participant_detail: Option<F1ParticipantDetail>,
    f1_participant_detail_error: Option<String>,
    match_detail_scroll: usize,
    f1_race_detail_scroll: usize,
    f1_participant_detail_scroll: usize,
    team_detail_cache: HashMap<String, TeamDetail>,
    match_detail_cache: HashMap<String, MatchDetail>,
    f1_race_detail_cache: HashMap<u32, F1RaceDetail>,
    f1_participant_detail_cache: HashMap<String, F1ParticipantDetail>,
    team_fetch_in_flight: HashSet<String>,
    team_prefetch_queue: VecDeque<(String, String)>,
    pending_team_slug: Option<String>,
    pending_match_path: Option<String>,
    pending_f1_race_round: Option<u32>,
    pending_f1_participant_key: Option<String>,
    tx: Sender<WorkerMessage>,
    rx: Receiver<WorkerMessage>,
    markets_in_flight: bool,
    news_in_flight: bool,
    football_in_flight: bool,
    cricket_in_flight: bool,
    space_in_flight: bool,
    economy_in_flight: bool,
    f1_in_flight: bool,
    iss_refresh_in_flight: bool,
    team_detail_in_flight: bool,
    article_in_flight: bool,
    match_detail_in_flight: bool,
    f1_race_detail_in_flight: bool,
    f1_participant_detail_in_flight: bool,
    markets_loaded: bool,
    news_loaded: bool,
    football_loaded: bool,
    cricket_loaded: bool,
    space_loaded: bool,
    economy_loaded: bool,
    f1_loaded: bool,
    last_refresh_started: Option<Instant>,
    last_iss_refresh_started: Option<Instant>,
    animation_tick: usize,
    league_initialized: bool,
    status: String,
}

impl App {
    fn new() -> Self {
        let (tx, rx) = mpsc::channel();
        Self {
            dashboard: DashboardData::loading(),
            focus: Pane::Stocks,
            view: View::Dashboard,
            market_range: MarketRange::OneWeek,
            football_league: FootballLeague::Championship,
            selected_team: 0,
            selected_news: 0,
            selected_space_news: 0,
            selected_economy: 0,
            selected_f1_driver: 0,
            selected_f1_constructor: 0,
            selected_f1_result: 0,
            economy_detail_scroll: 0,
            f1_driver_scroll: 0,
            f1_constructor_scroll: 0,
            f1_results_scroll: 0,
            f1_board_focus: F1BoardFocus::Results,
            team_detail: None,
            team_detail_selected: 0,
            team_detail_scroll: 0,
            modal: None,
            article_detail: None,
            match_detail: None,
            f1_race_detail: None,
            f1_participant_detail: None,
            f1_participant_detail_error: None,
            match_detail_scroll: 0,
            f1_race_detail_scroll: 0,
            f1_participant_detail_scroll: 0,
            team_detail_cache: HashMap::new(),
            match_detail_cache: HashMap::new(),
            f1_race_detail_cache: HashMap::new(),
            f1_participant_detail_cache: HashMap::new(),
            team_fetch_in_flight: HashSet::new(),
            team_prefetch_queue: VecDeque::new(),
            pending_team_slug: None,
            pending_match_path: None,
            pending_f1_race_round: None,
            pending_f1_participant_key: None,
            tx,
            rx,
            markets_in_flight: false,
            news_in_flight: false,
            football_in_flight: false,
            cricket_in_flight: false,
            space_in_flight: false,
            economy_in_flight: false,
            f1_in_flight: false,
            iss_refresh_in_flight: false,
            team_detail_in_flight: false,
            article_in_flight: false,
            match_detail_in_flight: false,
            f1_race_detail_in_flight: false,
            f1_participant_detail_in_flight: false,
            markets_loaded: false,
            news_loaded: false,
            football_loaded: false,
            cricket_loaded: false,
            space_loaded: false,
            economy_loaded: false,
            f1_loaded: false,
            last_refresh_started: None,
            last_iss_refresh_started: None,
            animation_tick: 0,
            league_initialized: false,
            status: "Booting dashboard...".to_string(),
        }
    }

    fn spawn_all_refreshes(&mut self) {
        self.last_refresh_started = Some(Instant::now());
        self.status =
            "Refreshing feeds in parallel and warming the ISS orbital path in the background."
                .to_string();
        self.spawn_markets_refresh();
        self.spawn_news_refresh();
        self.spawn_football_refresh();
        self.spawn_cricket_refresh();
        self.spawn_space_refresh();
        self.spawn_economy_refresh();
        self.spawn_f1_refresh();
        self.spawn_iss_refresh();
    }

    fn spawn_markets_refresh(&mut self) {
        if self.markets_in_flight {
            return;
        }
        self.markets_in_flight = true;
        let tx = self.tx.clone();
        thread::spawn(move || {
            let result = fetch_markets();
            let _ = tx.send(WorkerMessage::Markets(result));
        });
    }

    fn spawn_news_refresh(&mut self) {
        if self.news_in_flight {
            return;
        }
        self.news_in_flight = true;
        let tx = self.tx.clone();
        thread::spawn(move || {
            let result = fetch_headlines_feed();
            let _ = tx.send(WorkerMessage::Headlines(result));
        });
    }

    fn spawn_football_refresh(&mut self) {
        if self.football_in_flight {
            return;
        }
        self.football_in_flight = true;
        let tx = self.tx.clone();
        thread::spawn(move || {
            let result = fetch_football();
            let _ = tx.send(WorkerMessage::Football(result));
        });
    }

    fn spawn_cricket_refresh(&mut self) {
        if self.cricket_in_flight {
            return;
        }
        self.cricket_in_flight = true;
        let tx = self.tx.clone();
        thread::spawn(move || {
            let result = fetch_cricket_feed();
            let _ = tx.send(WorkerMessage::Cricket(result));
        });
    }

    fn spawn_space_refresh(&mut self) {
        if self.space_in_flight {
            return;
        }
        self.space_in_flight = true;
        let tx = self.tx.clone();
        thread::spawn(move || {
            let result = fetch_space_feed();
            let _ = tx.send(WorkerMessage::Space(result));
        });
    }

    fn spawn_economy_refresh(&mut self) {
        if self.economy_in_flight {
            return;
        }
        self.economy_in_flight = true;
        let tx = self.tx.clone();
        thread::spawn(move || {
            let result = fetch_economy_feed();
            let _ = tx.send(WorkerMessage::Economy(result));
        });
    }

    fn spawn_f1_refresh(&mut self) {
        if self.f1_in_flight {
            return;
        }
        self.f1_in_flight = true;
        let tx = self.tx.clone();
        thread::spawn(move || {
            let result = fetch_f1_feed();
            let _ = tx.send(WorkerMessage::F1(result));
        });
    }

    fn spawn_iss_refresh(&mut self) {
        if self.iss_refresh_in_flight {
            return;
        }
        self.iss_refresh_in_flight = true;
        self.last_iss_refresh_started = Some(Instant::now());
        let tx = self.tx.clone();
        thread::spawn(move || {
            let result = fetch_iss_telemetry();
            let _ = tx.send(WorkerMessage::IssTelemetry(result));
        });
    }

    fn active_league_slug(&self) -> &str {
        if self.football_league == FootballLeague::Auto {
            self.dashboard.football_league_slug.as_str()
        } else {
            self.football_league.code()
        }
    }

    fn active_league(&self) -> Option<&LeagueSnapshot> {
        let active_slug = self.active_league_slug();
        self.dashboard
            .leagues
            .iter()
            .find(|league| league.slug == active_slug)
    }

    fn active_table(&self) -> &[data_sources::TeamTableRow] {
        self.active_league()
            .map(|league| league.table.as_slice())
            .unwrap_or(self.dashboard.table.as_slice())
    }

    fn active_matches(&self) -> &[MatchSummary] {
        self.active_league()
            .map(|league| league.matches.as_slice())
            .unwrap_or(self.dashboard.matches.as_slice())
    }

    fn active_league_name(&self) -> String {
        self.active_league()
            .map(|league| league.name.clone())
            .unwrap_or_else(|| self.football_league.active_label(&self.dashboard))
    }

    fn active_football_snapshot(&self) -> Option<&str> {
        self.active_league()
            .and_then(|league| (!league.snapshot.is_empty()).then_some(league.snapshot.as_str()))
            .or(self.dashboard.football_snapshot.as_deref())
    }

    fn active_market_cards(&self) -> &[StockCard] {
        self.dashboard
            .market_cache
            .iter()
            .find(|snapshot| snapshot.range_code == self.market_range.code())
            .map(|snapshot| snapshot.cards.as_slice())
            .filter(|cards| !cards.is_empty())
            .unwrap_or(self.dashboard.stocks.as_slice())
    }

    fn apply_team_detail(&mut self, detail: TeamDetail) {
        self.team_detail_selected = detail
            .season_matches
            .iter()
            .rposition(|item| !item.result.is_empty())
            .unwrap_or(0);
        let visible = 18usize;
        self.team_detail_scroll = self
            .team_detail_selected
            .saturating_sub(visible.saturating_sub(1));
        self.team_detail = Some(detail.clone());
        self.status = format!("{} loaded. Press `b` or `Esc` to return.", detail.team);
    }

    fn selected_team_match(&self) -> Option<&TeamSeasonMatch> {
        self.team_detail
            .as_ref()
            .and_then(|detail| detail.season_matches.get(self.team_detail_selected))
    }

    fn selected_f1_race(&self) -> Option<&data_sources::F1RaceResult> {
        self.dashboard
            .f1
            .completed_races
            .get(self.selected_f1_result)
    }

    fn selected_f1_driver(&self) -> Option<&data_sources::F1StandingRow> {
        self.dashboard
            .f1
            .driver_standings
            .get(self.selected_f1_driver)
    }

    fn selected_f1_constructor(&self) -> Option<&data_sources::F1ConstructorRow> {
        self.dashboard
            .f1
            .constructor_standings
            .get(self.selected_f1_constructor)
    }

    fn clamp_dashboard_selections(&mut self) {
        if self.selected_team >= self.active_table().len() {
            self.selected_team = self.active_table().len().saturating_sub(1);
        }
        if self.selected_news >= self.dashboard.headlines.len() {
            self.selected_news = self.dashboard.headlines.len().saturating_sub(1);
        }
        if self.selected_space_news >= self.dashboard.space.headlines.len() {
            self.selected_space_news = self.dashboard.space.headlines.len().saturating_sub(1);
        }
        let economy_items = self.economy_items();
        if self.selected_economy >= economy_items.len() {
            self.selected_economy = economy_items.len().saturating_sub(1);
        }
        if self.selected_f1_result >= self.dashboard.f1.completed_races.len() {
            self.selected_f1_result = self.dashboard.f1.completed_races.len().saturating_sub(1);
        }
        if self.selected_f1_driver >= self.dashboard.f1.driver_standings.len() {
            self.selected_f1_driver = self.dashboard.f1.driver_standings.len().saturating_sub(1);
        }
        if self.selected_f1_constructor >= self.dashboard.f1.constructor_standings.len() {
            self.selected_f1_constructor = self
                .dashboard
                .f1
                .constructor_standings
                .len()
                .saturating_sub(1);
        }
    }

    fn spawn_team_fetch(&mut self, team_slug: String, team_name: String) {
        if team_slug.is_empty() || self.team_fetch_in_flight.contains(&team_slug) {
            return;
        }
        self.team_fetch_in_flight.insert(team_slug.clone());
        let tx = self.tx.clone();
        thread::spawn(move || {
            let result = fetch_team_detail(&team_slug, &team_name);
            let _ = tx.send(WorkerMessage::TeamFetched { team_slug, result });
        });
    }

    fn pump_team_prefetch_queue(&mut self) {
        while self.team_fetch_in_flight.len() < TEAM_PREFETCH_CONCURRENCY {
            let Some((team_slug, team_name)) = self.team_prefetch_queue.pop_front() else {
                break;
            };
            if team_slug.is_empty()
                || self.team_detail_cache.contains_key(&team_slug)
                || self.team_fetch_in_flight.contains(&team_slug)
            {
                continue;
            }
            self.spawn_team_fetch(team_slug, team_name);
        }
    }

    fn prefetch_league_team_details(&mut self, teams: Vec<TeamTableRow>) {
        self.team_prefetch_queue.clear();
        for team in teams {
            if team.team_slug.is_empty() || self.team_detail_cache.contains_key(&team.team_slug) {
                continue;
            }
            self.team_prefetch_queue
                .push_back((team.team_slug, team.team));
        }
        self.pump_team_prefetch_queue();
    }

    fn prefetch_active_league_team_details(&mut self) {
        self.prefetch_league_team_details(self.active_table().to_vec());
    }

    fn spawn_team_detail(&mut self) {
        let Some(team) = self.active_table().get(self.selected_team).cloned() else {
            return;
        };
        if team.team_slug.is_empty() {
            return;
        }

        self.view = View::TeamDetail;
        self.team_detail = None;
        self.team_detail_selected = 0;
        self.team_detail_scroll = 0;
        self.pending_team_slug = Some(team.team_slug.clone());
        if let Some(detail) = self.team_detail_cache.get(&team.team_slug).cloned() {
            self.team_detail_in_flight = false;
            self.pending_team_slug = None;
            self.apply_team_detail(detail);
            return;
        }

        self.team_detail_in_flight = true;
        self.status = format!("Loading {} form guide and fixtures...", team.team);
        self.spawn_team_fetch(team.team_slug, team.team);
    }

    fn spawn_match_detail(&mut self) {
        let Some(item) = self.selected_team_match().cloned() else {
            return;
        };
        if item.match_path.is_empty() {
            return;
        }

        self.modal = Some(ModalView::MatchDetail);
        self.match_detail = None;
        self.match_detail_scroll = 0;
        self.pending_match_path = Some(item.match_path.clone());
        if let Some(detail) = self.match_detail_cache.get(&item.match_path).cloned() {
            self.match_detail_in_flight = false;
            self.pending_match_path = None;
            self.match_detail = Some(detail);
            self.status = format!("Match detail open for {}.", item.summary);
            return;
        }

        self.match_detail_in_flight = true;
        self.status = format!("Loading match detail for {}...", item.summary);
        let tx = self.tx.clone();
        let match_path = item.match_path;
        thread::spawn(move || {
            let result = fetch_match_detail(&match_path);
            let _ = tx.send(WorkerMessage::MatchDetail { match_path, result });
        });
    }

    fn spawn_f1_race_detail(&mut self) {
        let Some(race) = self.selected_f1_race().cloned() else {
            return;
        };

        self.modal = Some(ModalView::F1RaceDetail);
        self.f1_race_detail = None;
        self.f1_race_detail_scroll = 0;
        self.pending_f1_race_round = Some(race.round);
        if let Some(detail) = self.f1_race_detail_cache.get(&race.round).cloned() {
            self.f1_race_detail_in_flight = false;
            self.pending_f1_race_round = None;
            self.f1_race_detail = Some(detail);
            self.status = format!("F1 race detail open for {}.", race.race_name);
            return;
        }

        self.f1_race_detail_in_flight = true;
        self.status = format!("Loading F1 weekend detail for {}...", race.race_name);
        let tx = self.tx.clone();
        let round = race.round;
        thread::spawn(move || {
            let result = fetch_f1_race_detail(round);
            let _ = tx.send(WorkerMessage::F1RaceDetail { round, result });
        });
    }

    fn spawn_f1_participant_detail(&mut self) {
        let (kind, id, label) = match self.f1_board_focus {
            F1BoardFocus::Drivers => {
                let Some(driver) = self.selected_f1_driver().cloned() else {
                    return;
                };
                ("driver", driver.driver_id, driver.name)
            }
            F1BoardFocus::Constructors => {
                let Some(constructor) = self.selected_f1_constructor().cloned() else {
                    return;
                };
                ("constructor", constructor.constructor_id, constructor.name)
            }
            F1BoardFocus::Results => {
                self.spawn_f1_race_detail();
                return;
            }
        };

        let key = format!("{kind}:{id}");
        self.modal = Some(ModalView::F1ParticipantDetail);
        self.f1_participant_detail = None;
        self.f1_participant_detail_error = None;
        self.f1_participant_detail_scroll = 0;
        self.pending_f1_participant_key = Some(key.clone());
        if let Some(detail) = self.f1_participant_detail_cache.get(&key).cloned() {
            self.f1_participant_detail_in_flight = false;
            self.pending_f1_participant_key = None;
            self.f1_participant_detail = Some(detail);
            self.status = format!("{label} season detail open.");
            return;
        }

        self.f1_participant_detail_in_flight = true;
        self.status = format!("Loading F1 season detail for {label}...");
        let tx = self.tx.clone();
        thread::spawn(move || {
            let result = fetch_f1_participant_detail(kind, &id);
            let _ = tx.send(WorkerMessage::F1ParticipantDetail { key, result });
        });
    }

    fn spawn_article_detail_from(&mut self, link: String, title: String) {
        if self.article_in_flight || link.is_empty() {
            return;
        }

        self.modal = Some(ModalView::ArticleDetail);
        self.article_detail = None;
        self.article_in_flight = true;
        self.status = format!("Loading story detail for \"{}\"...", title);
        let tx = self.tx.clone();
        thread::spawn(move || {
            let result = fetch_article_detail(&link);
            let _ = tx.send(WorkerMessage::ArticleDetail(result));
        });
    }

    fn spawn_article_detail(&mut self) {
        let headline = match self.focus {
            Pane::Space => self
                .dashboard
                .space
                .headlines
                .get(self.selected_space_news)
                .cloned(),
            _ => self.dashboard.headlines.get(self.selected_news).cloned(),
        };
        let Some(headline) = headline else {
            return;
        };
        self.spawn_article_detail_from(headline.link, headline.title);
    }

    fn close_modal(&mut self) {
        match self.modal {
            Some(ModalView::ArticleDetail) => {
                self.article_detail = None;
            }
            Some(ModalView::MatchDetail) => {
                self.match_detail = None;
                self.match_detail_scroll = 0;
                self.pending_match_path = None;
            }
            Some(ModalView::F1RaceDetail) => {
                self.f1_race_detail = None;
                self.f1_race_detail_scroll = 0;
                self.pending_f1_race_round = None;
            }
            Some(ModalView::F1ParticipantDetail) => {
                self.f1_participant_detail = None;
                self.f1_participant_detail_error = None;
                self.f1_participant_detail_scroll = 0;
                self.pending_f1_participant_key = None;
            }
            None => {}
        }
        self.modal = None;
    }

    fn close_base_view(&mut self) {
        if matches!(self.view, View::TeamDetail) {
            self.pending_team_slug = None;
            self.team_detail_in_flight = false;
        }
        self.close_modal();
        self.view = View::Dashboard;
        self.status = format!(
            "Back on the main board. News: {}. Team: {}.",
            self.selected_news_title(),
            self.selected_team_name()
        );
    }

    fn handle_worker_messages(&mut self) {
        while let Ok(message) = self.rx.try_recv() {
            match message {
                WorkerMessage::Markets(result) => {
                    self.markets_in_flight = false;
                    match result {
                        Ok(market_cache) => {
                            self.markets_loaded = true;
                            self.dashboard.market_cache = market_cache;
                            self.dashboard.stocks = self
                                .dashboard
                                .market_cache
                                .iter()
                                .find(|snapshot| snapshot.range_code == self.market_range.code())
                                .or_else(|| self.dashboard.market_cache.first())
                                .map(|snapshot| snapshot.cards.clone())
                                .unwrap_or_default();
                            self.status =
                                "Markets updated. Other panes will keep filling in as feeds complete."
                                    .to_string();
                        }
                        Err(error) => self.status = format!("Markets refresh failed: {error}"),
                    }
                }
                WorkerMessage::Headlines(result) => {
                    self.news_in_flight = false;
                    match result {
                        Ok(headlines) => {
                            self.news_loaded = true;
                            self.dashboard.headlines = headlines;
                            self.clamp_dashboard_selections();
                            self.status = "BBC headlines updated.".to_string();
                        }
                        Err(error) => self.status = format!("News refresh failed: {error}"),
                    }
                }
                WorkerMessage::Football(result) => {
                    self.football_in_flight = false;
                    match result {
                        Ok(football) => {
                            self.football_loaded = true;
                            self.team_detail_cache.clear();
                            self.match_detail_cache.clear();
                            self.team_prefetch_queue.clear();
                            self.dashboard.leagues = football.leagues;
                            self.dashboard.football_league_slug = football.football_league_slug;
                            self.dashboard.football_league_name = football.football_league_name;
                            self.dashboard.football_snapshot = football.football_snapshot;
                            if !self.league_initialized {
                                self.football_league =
                                    FootballLeague::from_slug(&self.dashboard.football_league_slug);
                                self.league_initialized = true;
                            }
                            if let Some(league) =
                                self.dashboard.leagues.iter().find(|league| {
                                    league.slug == self.dashboard.football_league_slug
                                })
                            {
                                self.dashboard.table = league.table.clone();
                                self.dashboard.matches = league.matches.clone();
                            }
                            self.clamp_dashboard_selections();
                            let snapshot = self
                                .dashboard
                                .football_snapshot
                                .clone()
                                .unwrap_or_else(|| "today".to_string());
                            self.status = format!(
                                "Football updated for {snapshot}. Team detail cache warming."
                            );
                            self.prefetch_active_league_team_details();
                        }
                        Err(error) => self.status = format!("Football refresh failed: {error}"),
                    }
                }
                WorkerMessage::Cricket(result) => {
                    self.cricket_in_flight = false;
                    match result {
                        Ok(cricket) => {
                            self.cricket_loaded = true;
                            self.dashboard.cricket = cricket;
                            self.status = "England cricket updated.".to_string();
                        }
                        Err(error) => self.status = format!("Cricket refresh failed: {error}"),
                    }
                }
                WorkerMessage::Space(result) => {
                    self.space_in_flight = false;
                    match result {
                        Ok(space) => {
                            self.space_loaded = true;
                            let track_points = self.dashboard.space.track_points.clone();
                            self.dashboard.space = space;
                            self.dashboard.space.track_points = track_points;
                            self.clamp_dashboard_selections();
                            self.status = "Space desk updated.".to_string();
                        }
                        Err(error) => self.status = format!("Space refresh failed: {error}"),
                    }
                }
                WorkerMessage::Economy(result) => {
                    self.economy_in_flight = false;
                    match result {
                        Ok(economy) => {
                            self.economy_loaded = true;
                            self.dashboard.economy = economy;
                            self.clamp_dashboard_selections();
                            self.status = "UK economy updated.".to_string();
                        }
                        Err(error) => self.status = format!("Economy refresh failed: {error}"),
                    }
                }
                WorkerMessage::F1(result) => {
                    self.f1_in_flight = false;
                    match result {
                        Ok(f1) => {
                            self.f1_loaded = true;
                            self.f1_race_detail_cache.clear();
                            self.f1_participant_detail_cache.clear();
                            self.dashboard.f1 = f1;
                            self.clamp_dashboard_selections();
                            self.status = "Formula 1 board updated.".to_string();
                        }
                        Err(error) => self.status = format!("F1 refresh failed: {error}"),
                    }
                }
                WorkerMessage::TeamFetched { team_slug, result } => {
                    self.team_fetch_in_flight.remove(&team_slug);
                    match result {
                        Ok(detail) => {
                            self.team_detail_cache
                                .insert(team_slug.clone(), detail.clone());
                            if self.pending_team_slug.as_deref() == Some(team_slug.as_str()) {
                                self.team_detail_in_flight = false;
                                self.pending_team_slug = None;
                                self.apply_team_detail(detail);
                            }
                        }
                        Err(error) => {
                            if self.pending_team_slug.as_deref() == Some(team_slug.as_str()) {
                                self.team_detail_in_flight = false;
                                self.pending_team_slug = None;
                                self.view = View::Dashboard;
                                self.status = format!("Team detail failed: {error}");
                            }
                        }
                    }
                    self.pump_team_prefetch_queue();
                }
                WorkerMessage::ArticleDetail(result) => {
                    self.article_in_flight = false;
                    match result {
                        Ok(detail) => {
                            self.article_detail = Some(detail.clone());
                            self.status = format!(
                                "\"{}\" loaded. Press `b` or `Esc` to return.",
                                detail.title
                            );
                        }
                        Err(error) => {
                            self.view = View::Dashboard;
                            self.status = format!("News detail failed: {error}");
                        }
                    }
                }
                WorkerMessage::MatchDetail { match_path, result } => {
                    self.match_detail_in_flight = false;
                    match result {
                        Ok(detail) => {
                            self.match_detail_cache
                                .insert(match_path.clone(), detail.clone());
                            if self.pending_match_path.as_deref() == Some(match_path.as_str()) {
                                self.pending_match_path = None;
                                self.match_detail = Some(detail.clone());
                                self.status = format!("{} loaded.", detail.title);
                            }
                        }
                        Err(error) => {
                            if self.pending_match_path.as_deref() == Some(match_path.as_str()) {
                                self.pending_match_path = None;
                                self.close_modal();
                                self.status = format!("Match detail failed: {error}");
                            }
                        }
                    }
                }
                WorkerMessage::F1RaceDetail { round, result } => {
                    self.f1_race_detail_in_flight = false;
                    match result {
                        Ok(detail) => {
                            self.f1_race_detail_cache.insert(round, detail.clone());
                            if self.pending_f1_race_round == Some(round) {
                                self.pending_f1_race_round = None;
                                self.f1_race_detail = Some(detail.clone());
                                self.status = format!("{} loaded.", detail.race_name);
                            }
                        }
                        Err(error) => {
                            if self.pending_f1_race_round == Some(round) {
                                self.pending_f1_race_round = None;
                                self.close_modal();
                                self.status = format!("F1 race detail failed: {error}");
                            }
                        }
                    }
                }
                WorkerMessage::F1ParticipantDetail { key, result } => {
                    self.f1_participant_detail_in_flight = false;
                    match result {
                        Ok(detail) => {
                            self.f1_participant_detail_cache
                                .insert(key.clone(), detail.clone());
                            if self.pending_f1_participant_key.as_deref() == Some(key.as_str()) {
                                self.pending_f1_participant_key = None;
                                self.f1_participant_detail_error = None;
                                self.f1_participant_detail = Some(detail.clone());
                                self.status = format!("{} loaded.", detail.name);
                            }
                        }
                        Err(error) => {
                            if self.pending_f1_participant_key.as_deref() == Some(key.as_str()) {
                                self.pending_f1_participant_key = None;
                                self.f1_participant_detail = None;
                                self.f1_participant_detail_error = Some(error.clone());
                                self.status = format!("F1 participant detail failed: {error}");
                            }
                        }
                    }
                }
                WorkerMessage::IssTelemetry(result) => {
                    self.iss_refresh_in_flight = false;
                    if let Ok(space) = result {
                        self.space_loaded = true;
                        self.dashboard.space.timestamp_gmt = space.timestamp_gmt;
                        self.dashboard.space.latitude = space.latitude;
                        self.dashboard.space.longitude = space.longitude;
                        self.dashboard.space.altitude_km = space.altitude_km;
                        self.dashboard.space.velocity_kmh = space.velocity_kmh;
                        self.dashboard.space.visibility = space.visibility;
                        self.dashboard.space.footprint_km = space.footprint_km;
                        self.dashboard.space.track_points = space.track_points;
                    }
                }
            }
        }
    }

    fn on_tick(&mut self) {
        self.animation_tick = self.animation_tick.wrapping_add(1);
        self.handle_worker_messages();

        let should_refresh = match self.last_refresh_started {
            Some(last) => last.elapsed() >= REFRESH_INTERVAL,
            None => true,
        };
        if should_refresh {
            self.spawn_all_refreshes();
        }

        let should_refresh_iss = matches!(self.view, View::SpaceDetail)
            && match self.last_iss_refresh_started {
                Some(last) => last.elapsed() >= ISS_DETAIL_REFRESH_INTERVAL,
                None => true,
            };
        if should_refresh_iss {
            self.spawn_iss_refresh();
        }
    }

    fn move_focus_next(&mut self) {
        self.focus = self.focus.next();
    }

    fn move_focus_previous(&mut self) {
        self.focus = self.focus.previous();
    }

    fn move_team_selection(&mut self, delta: isize) {
        if self.active_table().is_empty() {
            return;
        }
        let len = self.active_table().len() as isize;
        self.selected_team = ((self.selected_team as isize + delta + len) % len) as usize;
    }

    fn move_news_selection(&mut self, delta: isize) {
        if self.dashboard.headlines.is_empty() {
            return;
        }
        let len = self.dashboard.headlines.len() as isize;
        self.selected_news = ((self.selected_news as isize + delta + len) % len) as usize;
    }

    fn move_space_selection(&mut self, delta: isize) {
        if self.dashboard.space.headlines.is_empty() {
            return;
        }
        let len = self.dashboard.space.headlines.len() as isize;
        self.selected_space_news =
            ((self.selected_space_news as isize + delta + len) % len) as usize;
    }

    fn move_economy_selection(&mut self, delta: isize) {
        let items = self.economy_items();
        if items.is_empty() {
            return;
        }
        let max_index = items.len().saturating_sub(1);
        if delta > 0 && self.selected_economy < max_index {
            self.selected_economy += 1;
        } else if delta < 0 {
            self.selected_economy = self.selected_economy.saturating_sub(1);
        }

        let visible = 10usize;
        if self.selected_economy < self.economy_detail_scroll {
            self.economy_detail_scroll = self.selected_economy;
        } else if self.selected_economy >= self.economy_detail_scroll + visible {
            self.economy_detail_scroll = self.selected_economy + 1 - visible;
        }
    }

    fn cycle_market_range(&mut self, delta: isize) {
        self.market_range = if delta >= 0 {
            self.market_range.next()
        } else {
            self.market_range.previous()
        };
        self.status = format!(
            "Showing cached {} market range. Press `r` to refresh all feeds now.",
            self.market_range.label()
        );
    }

    fn cycle_football_league(&mut self, delta: isize) {
        self.football_league = if delta >= 0 {
            self.football_league.next()
        } else {
            self.football_league.previous()
        };
        self.selected_team = 0;
        self.status = format!(
            "Showing {} from cached live league snapshots. Background refresh continues.",
            self.active_league_name()
        );
        self.prefetch_active_league_team_details();
    }

    fn move_team_detail_selection(&mut self, delta: isize) {
        let Some(detail) = self.team_detail.as_ref() else {
            return;
        };
        if detail.season_matches.is_empty() {
            return;
        }

        let max_index = detail.season_matches.len().saturating_sub(1);
        if delta > 0 && self.team_detail_selected < max_index {
            self.team_detail_selected += 1;
        } else if delta < 0 {
            self.team_detail_selected = self.team_detail_selected.saturating_sub(1);
        }

        let visible = 18usize;
        if self.team_detail_selected < self.team_detail_scroll {
            self.team_detail_scroll = self.team_detail_selected;
        } else if self.team_detail_selected >= self.team_detail_scroll + visible {
            self.team_detail_scroll = self.team_detail_selected + 1 - visible;
        }
    }

    fn move_match_detail_scroll(&mut self, delta: isize) {
        let Some(detail) = self.match_detail.as_ref() else {
            return;
        };

        let total_lines = match_event_lines(detail, None).len();
        let visible = 20usize;
        let max_scroll = total_lines.saturating_sub(visible);
        if delta > 0 {
            self.match_detail_scroll = (self.match_detail_scroll + 1).min(max_scroll);
        } else if delta < 0 {
            self.match_detail_scroll = self.match_detail_scroll.saturating_sub(1);
        }
    }

    fn move_f1_result_selection(&mut self, delta: isize) {
        let len = self.dashboard.f1.completed_races.len();
        if len == 0 {
            return;
        }

        let max_index = len.saturating_sub(1);
        if delta > 0 && self.selected_f1_result < max_index {
            self.selected_f1_result += 1;
        } else if delta < 0 {
            self.selected_f1_result = self.selected_f1_result.saturating_sub(1);
        }

        let visible = 5usize;
        if self.selected_f1_result < self.f1_results_scroll {
            self.f1_results_scroll = self.selected_f1_result;
        } else if self.selected_f1_result >= self.f1_results_scroll + visible {
            self.f1_results_scroll = self.selected_f1_result + 1 - visible;
        }
    }

    fn move_f1_driver_selection(&mut self, delta: isize) {
        let len = self.dashboard.f1.driver_standings.len();
        if len == 0 {
            return;
        }

        let max_index = len.saturating_sub(1);
        if delta > 0 && self.selected_f1_driver < max_index {
            self.selected_f1_driver += 1;
        } else if delta < 0 {
            self.selected_f1_driver = self.selected_f1_driver.saturating_sub(1);
        }

        let visible = 10usize;
        if self.selected_f1_driver < self.f1_driver_scroll {
            self.f1_driver_scroll = self.selected_f1_driver;
        } else if self.selected_f1_driver >= self.f1_driver_scroll + visible {
            self.f1_driver_scroll = self.selected_f1_driver + 1 - visible;
        }
    }

    fn move_f1_constructor_selection(&mut self, delta: isize) {
        let len = self.dashboard.f1.constructor_standings.len();
        if len == 0 {
            return;
        }

        let max_index = len.saturating_sub(1);
        if delta > 0 && self.selected_f1_constructor < max_index {
            self.selected_f1_constructor += 1;
        } else if delta < 0 {
            self.selected_f1_constructor = self.selected_f1_constructor.saturating_sub(1);
        }

        let visible = 10usize;
        if self.selected_f1_constructor < self.f1_constructor_scroll {
            self.f1_constructor_scroll = self.selected_f1_constructor;
        } else if self.selected_f1_constructor >= self.f1_constructor_scroll + visible {
            self.f1_constructor_scroll = self.selected_f1_constructor + 1 - visible;
        }
    }

    fn move_f1_board_focus(&mut self, delta: isize) {
        self.f1_board_focus = if delta >= 0 {
            self.f1_board_focus.next()
        } else {
            self.f1_board_focus.previous()
        };
        self.status = format!(
            "Formula 1 board focus moved to {}.",
            match self.f1_board_focus {
                F1BoardFocus::Drivers => "drivers",
                F1BoardFocus::Constructors => "constructors",
                F1BoardFocus::Results => "results",
            }
        );
    }

    fn move_f1_race_detail_scroll(&mut self, delta: isize) {
        let Some(detail) = self.f1_race_detail.as_ref() else {
            return;
        };

        let max_lines = f1_race_detail_max_lines(detail);
        let visible = 10usize;
        let max_scroll = max_lines.saturating_sub(visible);
        if delta > 0 {
            self.f1_race_detail_scroll = (self.f1_race_detail_scroll + 1).min(max_scroll);
        } else if delta < 0 {
            self.f1_race_detail_scroll = self.f1_race_detail_scroll.saturating_sub(1);
        }
    }

    fn move_f1_participant_detail_scroll(&mut self, delta: isize) {
        let Some(detail) = self.f1_participant_detail.as_ref() else {
            return;
        };

        let total_lines = f1_participant_detail_lines(detail).len();
        let visible = 20usize;
        let max_scroll = total_lines.saturating_sub(visible);
        if delta > 0 {
            self.f1_participant_detail_scroll =
                (self.f1_participant_detail_scroll + 1).min(max_scroll);
        } else if delta < 0 {
            self.f1_participant_detail_scroll = self.f1_participant_detail_scroll.saturating_sub(1);
        }
    }

    fn selected_team_name(&self) -> &str {
        self.active_table()
            .get(self.selected_team)
            .map(|team| team.team.as_str())
            .unwrap_or("Championship")
    }

    fn selected_news_title(&self) -> &str {
        self.dashboard
            .headlines
            .get(self.selected_news)
            .map(|story| story.title.as_str())
            .unwrap_or("BBC News")
    }

    fn selected_economy_title(&self) -> String {
        self.economy_items()
            .get(self.selected_economy)
            .map(EconomySelection::label)
            .unwrap_or_else(|| "Economy".to_string())
    }

    fn selected_space_title(&self) -> &str {
        self.dashboard
            .space
            .headlines
            .get(self.selected_space_news)
            .map(|story| story.title.as_str())
            .unwrap_or("Space")
    }

    fn economy_items(&self) -> Vec<EconomySelection> {
        let mut items = Vec::new();
        for rate in &self.dashboard.economy.easy_access_isa {
            items.push(EconomySelection::EasyIsa(rate.clone()));
        }
        for rate in &self.dashboard.economy.fixed_isa {
            items.push(EconomySelection::FixedIsa(rate.clone()));
        }
        for mortgage in &self.dashboard.economy.mortgages {
            items.push(EconomySelection::Mortgage(mortgage.clone()));
        }
        for headline in &self.dashboard.economy.business_headlines {
            items.push(EconomySelection::Business(headline.clone()));
        }
        items
    }

    fn open_focused_detail(&mut self) {
        match self.focus {
            Pane::Table => self.spawn_team_detail(),
            Pane::News => self.spawn_article_detail(),
            Pane::Space => {
                self.view = View::SpaceDetail;
                self.last_iss_refresh_started = None;
                self.spawn_iss_refresh();
                self.status = format!(
                    "Space detail open. Selected story: {}.",
                    self.selected_space_title()
                );
            }
            Pane::Economy => {
                self.view = View::EconomyDetail;
                self.economy_detail_scroll = self.selected_economy.saturating_sub(4);
                self.status = format!(
                    "Economy detail open. Selected: {}.",
                    self.selected_economy_title()
                );
            }
            Pane::F1 => {
                self.view = View::F1Detail;
                self.f1_board_focus = F1BoardFocus::Results;
                self.selected_f1_result = self.dashboard.f1.completed_races.len().saturating_sub(1);
                self.f1_results_scroll = self.selected_f1_result.saturating_sub(4);
                self.selected_f1_driver = 0;
                self.selected_f1_constructor = 0;
                self.f1_driver_scroll = 0;
                self.f1_constructor_scroll = 0;
                self.status = "F1 detail board open. Press `b` or `Esc` to return.".to_string();
            }
            _ => {}
        }
    }

    fn open_article_in_browser(&mut self) {
        let Some(detail) = self.article_detail.as_ref() else {
            return;
        };
        if detail.link.is_empty() {
            return;
        }
        match Command::new("open").arg(&detail.link).spawn() {
            Ok(_) => {
                self.status = "Opened article source in your browser.".to_string();
            }
            Err(error) => {
                self.status = format!("Could not open browser: {error}");
            }
        }
    }

    fn open_link_in_browser(&mut self, link: &str, status_label: &str) {
        if link.is_empty() {
            return;
        }
        match Command::new("open").arg(link).spawn() {
            Ok(_) => {
                self.status = status_label.to_string();
            }
            Err(error) => {
                self.status = format!("Could not open browser: {error}");
            }
        }
    }

    fn open_selected_economy_item(&mut self) {
        let Some(item) = self.economy_items().get(self.selected_economy).cloned() else {
            return;
        };
        if let Some(link) = item.article_link() {
            self.spawn_article_detail_from(link.to_string(), item.label());
        } else if let Some(link) = item.open_link() {
            self.open_link_in_browser(link, "Opened economy source in your browser.");
        }
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen, EnableMouseCapture)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    let result = run_app(&mut terminal);

    disable_raw_mode()?;
    execute!(
        terminal.backend_mut(),
        LeaveAlternateScreen,
        DisableMouseCapture
    )?;
    terminal.show_cursor()?;

    result
}

fn run_app(
    terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
) -> Result<(), Box<dyn std::error::Error>> {
    let mut app = App::new();
    app.spawn_all_refreshes();

    loop {
        app.on_tick();
        terminal.draw(|frame| render(frame, &app))?;

        if event::poll(TICK_RATE)? {
            let Event::Key(key) = event::read()? else {
                continue;
            };
            if key.kind != KeyEventKind::Press {
                continue;
            }

            match app.modal {
                Some(ModalView::ArticleDetail) => match key.code {
                    KeyCode::Char('q') => break,
                    KeyCode::Enter => app.open_article_in_browser(),
                    KeyCode::Esc | KeyCode::Backspace | KeyCode::Char('b') => {
                        app.close_modal();
                    }
                    KeyCode::Char('r') => app.spawn_all_refreshes(),
                    _ => {}
                },
                Some(ModalView::MatchDetail) => match key.code {
                    KeyCode::Char('q') => break,
                    KeyCode::Char('j') | KeyCode::Down => app.move_match_detail_scroll(1),
                    KeyCode::Char('k') | KeyCode::Up => app.move_match_detail_scroll(-1),
                    KeyCode::Esc | KeyCode::Backspace | KeyCode::Char('b') => {
                        app.close_modal();
                    }
                    KeyCode::Char('r') => app.spawn_all_refreshes(),
                    _ => {}
                },
                Some(ModalView::F1RaceDetail) => match key.code {
                    KeyCode::Char('q') => break,
                    KeyCode::Char('j') | KeyCode::Down => app.move_f1_race_detail_scroll(1),
                    KeyCode::Char('k') | KeyCode::Up => app.move_f1_race_detail_scroll(-1),
                    KeyCode::Esc | KeyCode::Backspace | KeyCode::Char('b') => {
                        app.close_modal();
                    }
                    KeyCode::Char('r') => app.spawn_all_refreshes(),
                    _ => {}
                },
                Some(ModalView::F1ParticipantDetail) => match key.code {
                    KeyCode::Char('q') => break,
                    KeyCode::Enter if app.f1_participant_detail_error.is_some() => {
                        app.spawn_f1_participant_detail()
                    }
                    KeyCode::Char('j') | KeyCode::Down => app.move_f1_participant_detail_scroll(1),
                    KeyCode::Char('k') | KeyCode::Up => app.move_f1_participant_detail_scroll(-1),
                    KeyCode::Esc | KeyCode::Backspace | KeyCode::Char('b') => {
                        app.close_modal();
                    }
                    KeyCode::Char('r') => app.spawn_all_refreshes(),
                    _ => {}
                },
                None => match app.view {
                    View::Dashboard => match key.code {
                        KeyCode::Char('q') => break,
                        KeyCode::Tab | KeyCode::Right => app.move_focus_next(),
                        KeyCode::BackTab | KeyCode::Left => app.move_focus_previous(),
                        KeyCode::Char('1') => app.focus = Pane::Stocks,
                        KeyCode::Char('2') => app.focus = Pane::News,
                        KeyCode::Char('3') => app.focus = Pane::Table,
                        KeyCode::Char('4') => app.focus = Pane::Scores,
                        KeyCode::Char('5') => app.focus = Pane::Cricket,
                        KeyCode::Char('6') => app.focus = Pane::F1,
                        KeyCode::Char('7') => app.focus = Pane::Space,
                        KeyCode::Char('8') => app.focus = Pane::Economy,
                        KeyCode::Char('r') => app.spawn_all_refreshes(),
                        KeyCode::Char('[') if app.focus == Pane::Stocks => {
                            app.cycle_market_range(-1)
                        }
                        KeyCode::Char(']') if app.focus == Pane::Stocks => {
                            app.cycle_market_range(1)
                        }
                        KeyCode::Char('[') if matches!(app.focus, Pane::Table | Pane::Scores) => {
                            app.cycle_football_league(-1)
                        }
                        KeyCode::Char(']') if matches!(app.focus, Pane::Table | Pane::Scores) => {
                            app.cycle_football_league(1)
                        }
                        KeyCode::Char('j') | KeyCode::Down => match app.focus {
                            Pane::Table => app.move_team_selection(1),
                            Pane::News => app.move_news_selection(1),
                            Pane::Space => app.move_space_selection(1),
                            Pane::Economy => app.move_economy_selection(1),
                            _ => app.move_focus_next(),
                        },
                        KeyCode::Char('k') | KeyCode::Up => match app.focus {
                            Pane::Table => app.move_team_selection(-1),
                            Pane::News => app.move_news_selection(-1),
                            Pane::Space => app.move_space_selection(-1),
                            Pane::Economy => app.move_economy_selection(-1),
                            _ => app.move_focus_previous(),
                        },
                        KeyCode::Char('h') => app.move_focus_previous(),
                        KeyCode::Char('l') => app.move_focus_next(),
                        KeyCode::Enter => app.open_focused_detail(),
                        KeyCode::Esc => break,
                        KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                            break;
                        }
                        _ => {}
                    },
                    View::TeamDetail | View::SpaceDetail | View::EconomyDetail | View::F1Detail => {
                        match key.code {
                            KeyCode::Char('q') => break,
                            KeyCode::Char('j') | KeyCode::Down
                                if matches!(app.view, View::TeamDetail) =>
                            {
                                app.move_team_detail_selection(1);
                            }
                            KeyCode::Char('k') | KeyCode::Up
                                if matches!(app.view, View::TeamDetail) =>
                            {
                                app.move_team_detail_selection(-1);
                            }
                            KeyCode::Char('j') | KeyCode::Down
                                if matches!(app.view, View::SpaceDetail) =>
                            {
                                app.move_space_selection(1);
                            }
                            KeyCode::Char('k') | KeyCode::Up
                                if matches!(app.view, View::SpaceDetail) =>
                            {
                                app.move_space_selection(-1);
                            }
                            KeyCode::Char('j') | KeyCode::Down
                                if matches!(app.view, View::EconomyDetail) =>
                            {
                                app.move_economy_selection(1);
                            }
                            KeyCode::Char('k') | KeyCode::Up
                                if matches!(app.view, View::EconomyDetail) =>
                            {
                                app.move_economy_selection(-1);
                            }
                            KeyCode::Char('j') | KeyCode::Down
                                if matches!(app.view, View::F1Detail) =>
                            {
                                match app.f1_board_focus {
                                    F1BoardFocus::Drivers => app.move_f1_driver_selection(1),
                                    F1BoardFocus::Constructors => {
                                        app.move_f1_constructor_selection(1)
                                    }
                                    F1BoardFocus::Results => app.move_f1_result_selection(1),
                                }
                            }
                            KeyCode::Char('k') | KeyCode::Up
                                if matches!(app.view, View::F1Detail) =>
                            {
                                match app.f1_board_focus {
                                    F1BoardFocus::Drivers => app.move_f1_driver_selection(-1),
                                    F1BoardFocus::Constructors => {
                                        app.move_f1_constructor_selection(-1)
                                    }
                                    F1BoardFocus::Results => app.move_f1_result_selection(-1),
                                }
                            }
                            KeyCode::Char('h') | KeyCode::Left | KeyCode::BackTab
                                if matches!(app.view, View::F1Detail) =>
                            {
                                app.move_f1_board_focus(-1);
                            }
                            KeyCode::Char('l') | KeyCode::Right | KeyCode::Tab
                                if matches!(app.view, View::F1Detail) =>
                            {
                                app.move_f1_board_focus(1);
                            }
                            KeyCode::Enter if matches!(app.view, View::TeamDetail) => {
                                app.spawn_match_detail();
                            }
                            KeyCode::Enter if matches!(app.view, View::SpaceDetail) => {
                                app.spawn_article_detail();
                            }
                            KeyCode::Enter if matches!(app.view, View::EconomyDetail) => {
                                app.open_selected_economy_item();
                            }
                            KeyCode::Enter if matches!(app.view, View::F1Detail) => {
                                app.spawn_f1_participant_detail();
                            }
                            KeyCode::Esc | KeyCode::Backspace | KeyCode::Char('b') => {
                                app.close_base_view()
                            }
                            KeyCode::Char('r') => {
                                app.close_base_view();
                                app.spawn_all_refreshes();
                            }
                            _ => {}
                        }
                    }
                },
            }
        }
    }

    Ok(())
}

fn render(frame: &mut Frame<'_>, app: &App) {
    let root = frame.area();
    let layout = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(8), Constraint::Length(3)])
        .split(root);

    render_dashboard(frame, app, layout[0]);

    match app.view {
        View::Dashboard => {}
        View::TeamDetail => render_team_detail_overlay(frame, app, layout[0]),
        View::SpaceDetail => render_space_detail_overlay(frame, app, layout[0]),
        View::EconomyDetail => render_economy_detail_overlay(frame, app, layout[0]),
        View::F1Detail => render_f1_detail_overlay(frame, app, layout[0]),
    }

    match app.modal {
        Some(ModalView::ArticleDetail) => render_news_detail_overlay(frame, app, layout[0]),
        Some(ModalView::MatchDetail) => render_match_detail_overlay(frame, app, layout[0]),
        Some(ModalView::F1RaceDetail) => render_f1_race_detail_overlay(frame, app, layout[0]),
        Some(ModalView::F1ParticipantDetail) => {
            render_f1_participant_detail_overlay(frame, app, layout[0])
        }
        None => {}
    }

    render_footer(frame, app, layout[1]);
}

fn render_dashboard(frame: &mut Frame<'_>, app: &App, area: Rect) {
    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Percentage(42), Constraint::Percentage(58)])
        .split(area);
    let top = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage(42),
            Constraint::Percentage(33),
            Constraint::Percentage(25),
        ])
        .split(rows[0]);
    let bottom = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage(42),
            Constraint::Percentage(26),
            Constraint::Percentage(32),
        ])
        .split(rows[1]);
    let middle = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Percentage(58), Constraint::Percentage(42)])
        .split(bottom[1]);
    let right = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Percentage(42), Constraint::Percentage(58)])
        .split(bottom[2]);

    render_stocks(frame, app, top[0]);
    render_news(frame, app, top[1]);
    render_space(frame, app, top[2]);
    render_table(frame, app, bottom[0]);
    render_scores(frame, app, middle[0]);
    render_cricket(frame, app, middle[1]);
    render_economy(frame, app, right[0]);
    render_f1_summary(frame, app, right[1]);
}

fn pane_title(base: &str, refreshing: bool) -> String {
    if refreshing {
        format!("{base}  |  Refreshing...")
    } else {
        base.to_string()
    }
}

fn render_stocks(frame: &mut Frame<'_>, app: &App, area: Rect) {
    let title = pane_title("Markets", app.markets_in_flight);
    let block = panel_block(&title, app.focus == Pane::Stocks);
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(1), Constraint::Min(4)])
        .split(inner);

    let header = Paragraph::new(Line::from(vec![
        Span::styled("Range ", Style::default().fg(Color::Gray)),
        Span::styled(
            app.market_range.label(),
            Style::default().fg(Color::LightCyan),
        ),
        Span::raw("   "),
        Span::styled("[ / ]", Style::default().fg(Color::Yellow)),
        Span::raw(" to change period"),
    ]));
    frame.render_widget(header, chunks[0]);

    let cards = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage(34),
            Constraint::Percentage(33),
            Constraint::Percentage(33),
        ])
        .split(chunks[1]);

    if !app.markets_loaded {
        for card_area in cards.iter().copied() {
            render_loading_card(frame, card_area, "Loading market cache", app.animation_tick);
        }
        return;
    }

    let active_cards = app.active_market_cards();
    for (index, card_area) in cards.iter().enumerate() {
        if let Some(stock) = active_cards.get(index) {
            render_stock_card(frame, stock, *card_area, app.animation_tick);
        } else {
            render_loading_card(
                frame,
                *card_area,
                "Loading market cache",
                app.animation_tick,
            );
        }
    }
}

fn render_stock_card(frame: &mut Frame<'_>, stock: &StockCard, area: Rect, _tick: usize) {
    let card = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(Color::Rgb(58, 84, 110)))
        .border_type(BorderType::Rounded);
    let inner = card.inner(area);
    frame.render_widget(card, area);

    let sections = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(4),
            Constraint::Min(7),
            Constraint::Length(2),
        ])
        .split(inner);

    let change_color = if stock.change_pct >= 0.0 {
        Color::LightGreen
    } else {
        Color::LightRed
    };

    let summary = Paragraph::new(vec![
        Line::from(Span::styled(
            stock.symbol.as_str(),
            Style::default()
                .fg(Color::White)
                .add_modifier(Modifier::BOLD),
        )),
        Line::from(vec![
            Span::styled(
                format!("{:.2}", stock.price),
                Style::default()
                    .fg(Color::White)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::raw("  "),
            Span::styled(stock.change_label(), Style::default().fg(change_color)),
        ]),
        Line::from(vec![
            Span::styled(stock.label.as_str(), Style::default().fg(Color::Gray)),
            Span::raw("   "),
            Span::styled(
                stock.period_label.as_str(),
                Style::default().fg(Color::Yellow),
            ),
        ]),
        Line::from(Span::styled(
            format!("{} -> {}", stock.start_label, stock.end_label),
            Style::default().fg(Color::DarkGray),
        )),
    ]);
    frame.render_widget(summary, sections[0]);

    let points: Vec<(f64, f64)> = stock
        .series
        .iter()
        .enumerate()
        .map(|(index, value)| (index as f64, *value))
        .collect();
    let chart = Chart::new(vec![
        Dataset::default()
            .graph_type(GraphType::Line)
            .marker(symbols::Marker::Braille)
            .style(Style::default().fg(change_color))
            .data(&points),
    ])
    .x_axis(
        Axis::default()
            .style(Style::default().fg(Color::DarkGray))
            .bounds([0.0, points.len().saturating_sub(1) as f64])
            .labels(vec![
                Span::styled(
                    stock.start_label.as_str(),
                    Style::default().fg(Color::DarkGray),
                ),
                Span::styled(
                    stock.end_label.as_str(),
                    Style::default().fg(Color::DarkGray),
                ),
            ]),
    )
    .y_axis(
        Axis::default()
            .style(Style::default().fg(Color::DarkGray))
            .bounds([stock.low.min(stock.high), stock.high.max(stock.low + 0.1)])
            .labels(vec![
                Span::styled(
                    format!("{:.0}", stock.low),
                    Style::default().fg(Color::DarkGray),
                ),
                Span::styled(
                    format!("{:.0}", stock.high),
                    Style::default().fg(Color::DarkGray),
                ),
            ]),
    );
    frame.render_widget(chart, sections[1]);

    let scan_line = Paragraph::new(Line::from(vec![
        Span::styled(
            format!("Low {:.2}  High {:.2}", stock.low, stock.high),
            Style::default().fg(Color::DarkGray),
        ),
        Span::raw("   "),
        Span::styled(
            "Line chart",
            Style::default()
                .fg(Color::Cyan)
                .add_modifier(Modifier::BOLD),
        ),
    ]));
    frame.render_widget(scan_line, sections[2]);
}

fn render_loading_card(frame: &mut Frame<'_>, area: Rect, label: &str, tick: usize) {
    let card = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(Color::Rgb(58, 84, 110)))
        .border_type(BorderType::Rounded);
    let inner = card.inner(area);
    frame.render_widget(card, area);
    frame.render_widget(
        Paragraph::new(vec![
            Line::from(Span::styled(
                label,
                Style::default()
                    .fg(Color::White)
                    .add_modifier(Modifier::BOLD),
            )),
            Line::from(Span::styled(
                loading_bar(tick, inner.width as usize),
                Style::default().fg(Color::LightCyan),
            )),
            Line::from(Span::styled(
                loading_status(tick),
                Style::default().fg(Color::Gray),
            )),
        ])
        .alignment(Alignment::Center)
        .wrap(Wrap { trim: true }),
        inner,
    );
}

fn render_news(frame: &mut Frame<'_>, app: &App, area: Rect) {
    let title = pane_title("BBC Headlines", app.news_in_flight);
    let block = panel_block(&title, app.focus == Pane::News);
    let inner = block.inner(area);
    frame.render_widget(block, area);

    if !app.news_loaded {
        frame.render_widget(
            Paragraph::new(vec![
                Line::from(Span::styled(
                    "Loading BBC headlines",
                    Style::default()
                        .fg(Color::White)
                        .add_modifier(Modifier::BOLD),
                )),
                Line::from(Span::styled(
                    loading_bar(app.animation_tick, inner.width as usize),
                    Style::default().fg(Color::LightCyan),
                )),
                Line::from(Span::styled(
                    "The news list will become selectable as soon as the feed lands.",
                    Style::default().fg(Color::Gray),
                )),
            ])
            .alignment(Alignment::Center)
            .wrap(Wrap { trim: true }),
            inner,
        );
        return;
    }

    let items: Vec<ListItem> = app
        .dashboard
        .headlines
        .iter()
        .enumerate()
        .map(|(index, headline)| {
            let style = if index == app.selected_news {
                Style::default()
                    .fg(Color::Black)
                    .bg(Color::Rgb(114, 224, 219))
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(Color::White)
            };
            ListItem::new(vec![
                Line::from(vec![
                    Span::styled(
                        format!("{:>2}. ", index + 1),
                        Style::default().fg(Color::DarkGray),
                    ),
                    Span::styled(headline.title.as_str(), style),
                ]),
                Line::from(Span::styled(
                    trim_label(&headline.summary, inner.width as usize),
                    Style::default().fg(Color::Gray),
                )),
                Line::from(Span::styled(
                    trim_label(&headline.published, inner.width as usize),
                    Style::default().fg(Color::DarkGray),
                )),
            ])
        })
        .collect();

    frame.render_widget(List::new(items), inner);
}

fn render_space(frame: &mut Frame<'_>, app: &App, area: Rect) {
    let title = pane_title("Space Desk", app.space_in_flight);
    let block = panel_block(&title, app.focus == Pane::Space);
    let inner = block.inner(area);
    frame.render_widget(block, area);

    if !app.space_loaded {
        frame.render_widget(
            Paragraph::new(vec![
                Line::from(Span::styled(
                    "Loading ISS telemetry and space news",
                    Style::default()
                        .fg(Color::White)
                        .add_modifier(Modifier::BOLD),
                )),
                Line::from(Span::styled(
                    loading_bar(app.animation_tick, inner.width as usize),
                    Style::default().fg(Color::LightCyan),
                )),
                Line::from(Span::styled(
                    "The summary lands first. The orbital path loads when you open the detail view.",
                    Style::default().fg(Color::Gray),
                )),
            ])
            .alignment(Alignment::Center)
            .wrap(Wrap { trim: true }),
            inner,
        );
        return;
    }

    let sections = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(5), Constraint::Min(5)])
        .split(inner);

    let space = &app.dashboard.space;
    let header = Paragraph::new(vec![
        Line::from(vec![
            Span::styled("ISS ", Style::default().fg(Color::LightCyan)),
            Span::styled(
                space.timestamp_gmt.as_str(),
                Style::default().fg(Color::Gray),
            ),
        ]),
        Line::from(vec![
            Span::styled("Lat/Lon ", Style::default().fg(Color::DarkGray)),
            Span::raw(format!("{:+.2} / {:+.2}", space.latitude, space.longitude)),
        ]),
        Line::from(vec![
            Span::styled("Alt ", Style::default().fg(Color::DarkGray)),
            Span::raw(format!("{:.0} km", space.altitude_km)),
            Span::raw("   "),
            Span::styled("Vel ", Style::default().fg(Color::DarkGray)),
            Span::raw(format!("{:.0} km/h", space.velocity_kmh)),
        ]),
        Line::from(vec![
            Span::styled("Vis ", Style::default().fg(Color::DarkGray)),
            Span::styled(
                space.visibility.as_str(),
                Style::default().fg(Color::Yellow),
            ),
            Span::raw("   "),
            Span::styled("Footprint ", Style::default().fg(Color::DarkGray)),
            Span::raw(format!("{:.0} km", space.footprint_km)),
        ]),
        Line::from(Span::styled(
            "Enter for ISS map + space headlines",
            Style::default().fg(Color::LightCyan),
        )),
    ])
    .wrap(Wrap { trim: true });
    frame.render_widget(header, sections[0]);

    let headline_items: Vec<ListItem> = space
        .headlines
        .iter()
        .enumerate()
        .take(sections[1].height.saturating_sub(1) as usize)
        .map(|(index, headline)| {
            let style = if index == app.selected_space_news {
                Style::default()
                    .fg(Color::Black)
                    .bg(Color::Rgb(114, 224, 219))
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(Color::White)
            };
            ListItem::new(vec![
                Line::from(vec![
                    Span::styled(
                        format!("{:>2}. ", index + 1),
                        Style::default().fg(Color::DarkGray),
                    ),
                    Span::styled(headline.title.as_str(), style),
                ]),
                Line::from(Span::styled(
                    trim_label(&headline.summary, sections[1].width as usize),
                    Style::default().fg(Color::Gray),
                )),
                Line::from(Span::styled(
                    trim_label(&headline.published, sections[1].width as usize),
                    Style::default().fg(Color::DarkGray),
                )),
            ])
        })
        .collect();
    frame.render_widget(
        List::new(headline_items).block(
            Block::default()
                .borders(Borders::TOP)
                .border_style(Style::default().fg(Color::Rgb(40, 52, 69)))
                .title(" Space News "),
        ),
        sections[1],
    );
}

fn render_table(frame: &mut Frame<'_>, app: &App, area: Rect) {
    let league_label = app.active_league_name();
    let date_hint = app
        .active_football_snapshot()
        .unwrap_or(league_label.as_str());
    let title = if app.football_in_flight {
        format!(
            "{} Table  |  {}  |  [ / ] league  |  Refreshing...",
            league_label, date_hint
        )
    } else {
        format!("{} Table  |  {}  |  [ / ] league", league_label, date_hint)
    };
    let block = panel_block(&title, app.focus == Pane::Table);
    let inner = block.inner(area);
    frame.render_widget(block, area);
    let table_area = Rect {
        x: inner.x,
        y: inner.y,
        width: inner.width.saturating_sub(1),
        height: inner.height,
    };

    if !app.football_loaded || app.active_table().is_empty() {
        frame.render_widget(
            Paragraph::new(vec![
                Line::from(Span::styled(
                    "Loading league table",
                    Style::default()
                        .fg(Color::White)
                        .add_modifier(Modifier::BOLD),
                )),
                Line::from(Span::styled(
                    loading_bar(app.animation_tick, table_area.width as usize),
                    Style::default().fg(Color::LightCyan),
                )),
                Line::from(Span::styled(
                    "The live league cache will appear here once the first refresh completes.",
                    Style::default().fg(Color::Gray),
                )),
            ])
            .alignment(Alignment::Center)
            .wrap(Wrap { trim: true }),
            table_area,
        );
        return;
    }

    let header = Row::new(vec![
        Cell::from(Line::from("#").alignment(Alignment::Left)),
        Cell::from(Line::from("Club").alignment(Alignment::Left)),
        Cell::from(Line::from("P").alignment(Alignment::Right)),
        Cell::from(Line::from("W").alignment(Alignment::Right)),
        Cell::from(Line::from("D").alignment(Alignment::Right)),
        Cell::from(Line::from("L").alignment(Alignment::Right)),
        Cell::from(Line::from("GD").alignment(Alignment::Right)),
        Cell::from(Line::from("Pts").alignment(Alignment::Right)),
    ])
    .style(
        Style::default()
            .fg(Color::Rgb(136, 180, 222))
            .add_modifier(Modifier::BOLD),
    )
    .height(1);

    let rows = app.active_table().iter().enumerate().map(|(index, team)| {
        let style = if index == app.selected_team {
            Style::default()
                .fg(Color::Black)
                .bg(Color::Rgb(114, 224, 219))
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(Color::White)
        };
        Row::new(vec![
            Cell::from(Line::from(team.rank.to_string()).alignment(Alignment::Left)),
            Cell::from(Line::from(team.team.clone()).alignment(Alignment::Left)),
            Cell::from(Line::from(team.played.to_string()).alignment(Alignment::Right)),
            Cell::from(Line::from(team.won.to_string()).alignment(Alignment::Right)),
            Cell::from(Line::from(team.drawn.to_string()).alignment(Alignment::Right)),
            Cell::from(Line::from(team.lost.to_string()).alignment(Alignment::Right)),
            Cell::from(Line::from(team.goal_diff.to_string()).alignment(Alignment::Right)),
            Cell::from(Line::from(team.points.to_string()).alignment(Alignment::Right)),
        ])
        .style(style)
        .height(1)
    });

    let table = Table::new(
        rows,
        [
            Constraint::Length(3),
            Constraint::Min(16),
            Constraint::Length(3),
            Constraint::Length(3),
            Constraint::Length(3),
            Constraint::Length(3),
            Constraint::Length(4),
            Constraint::Length(4),
        ],
    )
    .header(header)
    .column_spacing(1);

    frame.render_widget(table, table_area);
}

fn render_scores(frame: &mut Frame<'_>, app: &App, area: Rect) {
    let title = if app.football_in_flight {
        format!(
            "{} Scores  |  [ / ] league  |  Refreshing...",
            app.active_league_name()
        )
    } else {
        format!("{} Scores  |  [ / ] league", app.active_league_name())
    };
    let block = panel_block(&title, app.focus == Pane::Scores);
    let inner = block.inner(area);
    frame.render_widget(block, area);

    if !app.football_loaded || app.active_matches().is_empty() {
        frame.render_widget(
            Paragraph::new(vec![
                Line::from(Span::styled(
                    "Loading live scores",
                    Style::default()
                        .fg(Color::White)
                        .add_modifier(Modifier::BOLD),
                )),
                Line::from(Span::styled(
                    loading_bar(app.animation_tick, inner.width as usize),
                    Style::default().fg(Color::LightCyan),
                )),
                Line::from(Span::styled(
                    "Fixtures and live scores will appear here as soon as the league bundle lands.",
                    Style::default().fg(Color::Gray),
                )),
            ])
            .alignment(Alignment::Center)
            .wrap(Wrap { trim: true }),
            inner,
        );
        return;
    }

    let match_items: Vec<ListItem> = app
        .active_matches()
        .iter()
        .take(inner.height.saturating_sub(1) as usize)
        .map(render_match_item)
        .collect();
    frame.render_widget(List::new(match_items), inner);
}

fn render_cricket(frame: &mut Frame<'_>, app: &App, area: Rect) {
    let title = pane_title("England Cricket", app.cricket_in_flight);
    let block = panel_block(&title, app.focus == Pane::Cricket);
    let inner = block.inner(area);
    frame.render_widget(block, area);

    if !app.cricket_loaded {
        frame.render_widget(
            Paragraph::new(vec![
                Line::from(Span::styled(
                    "Loading England cricket",
                    Style::default()
                        .fg(Color::White)
                        .add_modifier(Modifier::BOLD),
                )),
                Line::from(Span::styled(
                    loading_bar(app.animation_tick, inner.width as usize),
                    Style::default().fg(Color::LightCyan),
                )),
                Line::from(Span::styled(
                    "This pane will switch to the current England status as soon as the match feed responds.",
                    Style::default().fg(Color::Gray),
                )),
            ])
            .alignment(Alignment::Center)
            .wrap(Wrap { trim: true }),
            inner,
        );
        return;
    }

    let cricket_widget = Paragraph::new(render_cricket_text(&app.dashboard.cricket))
        .alignment(Alignment::Left)
        .wrap(Wrap { trim: true });
    frame.render_widget(cricket_widget, inner);
}

fn render_economy(frame: &mut Frame<'_>, app: &App, area: Rect) {
    let title = pane_title("UK Economy", app.economy_in_flight);
    let block = panel_block(&title, app.focus == Pane::Economy);
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let sections = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(4),
            Constraint::Length(5),
            Constraint::Length(5),
            Constraint::Min(3),
        ])
        .split(inner);

    let economy = &app.dashboard.economy;
    if !app.economy_loaded
        || economy.easy_access_isa.is_empty()
            && economy.fixed_isa.is_empty()
            && economy.mortgages.is_empty()
            && economy.business_headlines.is_empty()
    {
        frame.render_widget(
            Paragraph::new(vec![
                Line::from(Span::styled(
                    "Loading UK economy feeds",
                    Style::default()
                        .fg(Color::White)
                        .add_modifier(Modifier::BOLD),
                )),
                Line::from(Span::styled(
                    loading_bar(app.animation_tick, inner.width as usize),
                    Style::default().fg(Color::LightCyan),
                )),
                Line::from(Span::styled(
                    economy.summary.as_str(),
                    Style::default().fg(Color::Gray),
                )),
            ])
            .alignment(Alignment::Center)
            .wrap(Wrap { trim: true }),
            inner,
        );
        return;
    }
    let inflation = Paragraph::new(vec![
        Line::from(vec![
            Span::styled("ONS ", Style::default().fg(Color::LightCyan)),
            Span::styled(
                economy.inflation_release.as_str(),
                Style::default().fg(Color::Gray),
            ),
        ]),
        Line::from(vec![
            Span::styled("For ", Style::default().fg(Color::DarkGray)),
            Span::raw(economy.inflation_period.as_str()),
            Span::raw("   "),
            Span::styled("CPI ", Style::default().fg(Color::DarkGray)),
            Span::styled(
                format!("{}%", economy.cpi_annual),
                Style::default()
                    .fg(Color::White)
                    .add_modifier(Modifier::BOLD),
            ),
        ]),
        Line::from(vec![
            Span::styled("CPIH ", Style::default().fg(Color::DarkGray)),
            Span::styled(
                format!("{}%", economy.cpih_annual),
                Style::default()
                    .fg(Color::White)
                    .add_modifier(Modifier::BOLD),
            ),
        ]),
        Line::from(Span::styled(
            trim_label(&economy.summary, inner.width as usize),
            Style::default().fg(Color::Gray),
        )),
    ])
    .wrap(Wrap { trim: true });
    frame.render_widget(inflation, sections[0]);

    let mut isa_lines = vec![Line::from(Span::styled(
        "Cash ISA Watch",
        Style::default()
            .fg(Color::Rgb(255, 168, 77))
            .add_modifier(Modifier::BOLD),
    ))];
    for rate in economy.easy_access_isa.iter().take(2) {
        isa_lines.push(Line::from(vec![
            Span::styled("Easy  ", Style::default().fg(Color::LightGreen)),
            Span::styled(
                format!("{:>4.2}%", rate.rate),
                Style::default().fg(Color::White),
            ),
            Span::raw("  "),
            Span::raw(trim_label(
                rate.product.as_str(),
                (sections[1].width as usize).saturating_sub(14),
            )),
        ]));
    }
    for rate in economy.fixed_isa.iter().take(2) {
        isa_lines.push(Line::from(vec![
            Span::styled("Fixed ", Style::default().fg(Color::Yellow)),
            Span::styled(
                format!("{:>4.2}%", rate.rate),
                Style::default().fg(Color::White),
            ),
            Span::raw("  "),
            Span::raw(trim_label(
                rate.product.as_str(),
                (sections[1].width as usize).saturating_sub(14),
            )),
        ]));
    }
    frame.render_widget(
        Paragraph::new(isa_lines)
            .block(
                Block::default()
                    .borders(Borders::TOP)
                    .border_style(Style::default().fg(Color::Rgb(40, 52, 69))),
            )
            .wrap(Wrap { trim: true }),
        sections[1],
    );

    let mut mortgage_lines = vec![Line::from(Span::styled(
        "Fixed Mortgage Watch",
        Style::default()
            .fg(Color::Rgb(255, 168, 77))
            .add_modifier(Modifier::BOLD),
    ))];
    for deal in economy.mortgages.iter().take(3) {
        mortgage_lines.push(Line::from(vec![
            Span::styled(
                format!("{:<2} ", deal.term),
                Style::default().fg(Color::Yellow),
            ),
            Span::styled(
                format!("{:>4.2}%", deal.rate),
                Style::default().fg(Color::White),
            ),
            Span::raw("  "),
            Span::raw(trim_label(
                &format!("{} {}", deal.provider, deal.summary),
                (sections[2].width as usize).saturating_sub(12),
            )),
        ]));
    }
    frame.render_widget(
        Paragraph::new(mortgage_lines)
            .block(
                Block::default()
                    .borders(Borders::TOP)
                    .border_style(Style::default().fg(Color::Rgb(40, 52, 69))),
            )
            .wrap(Wrap { trim: true }),
        sections[2],
    );

    let mut biz_lines = vec![Line::from(Span::styled(
        "BBC Business",
        Style::default()
            .fg(Color::Rgb(136, 180, 222))
            .add_modifier(Modifier::BOLD),
    ))];
    for headline in economy
        .business_headlines
        .iter()
        .take(sections[3].height.saturating_sub(1) as usize)
    {
        biz_lines.push(Line::from(vec![
            Span::styled("• ", Style::default().fg(Color::DarkGray)),
            Span::raw(trim_label(
                &format!("{} ({})", headline.title, headline.published),
                sections[3].width as usize - 3,
            )),
        ]));
    }
    frame.render_widget(
        Paragraph::new(biz_lines)
            .block(
                Block::default()
                    .borders(Borders::TOP)
                    .border_style(Style::default().fg(Color::Rgb(40, 52, 69))),
            )
            .wrap(Wrap { trim: true }),
        sections[3],
    );
}

fn render_f1_summary(frame: &mut Frame<'_>, app: &App, area: Rect) {
    let title = pane_title("Formula 1", app.f1_in_flight);
    let block = panel_block(&title, app.focus == Pane::F1);
    let inner = block.inner(area);
    frame.render_widget(block, area);

    if !app.f1_loaded
        || app.dashboard.f1.driver_standings.is_empty()
            && app.dashboard.f1.constructor_standings.is_empty()
    {
        frame.render_widget(
            Paragraph::new(vec![
                Line::from(Span::styled(
                    "Loading Formula 1 board",
                    Style::default()
                        .fg(Color::White)
                        .add_modifier(Modifier::BOLD),
                )),
                Line::from(Span::styled(
                    loading_bar(app.animation_tick, inner.width as usize),
                    Style::default().fg(Color::LightCyan),
                )),
                Line::from(Span::styled(
                    "Standings, results and next races will appear after the first refresh.",
                    Style::default().fg(Color::Gray),
                )),
            ])
            .alignment(Alignment::Center)
            .wrap(Wrap { trim: true }),
            inner,
        );
        return;
    }

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(2),
            Constraint::Length(8),
            Constraint::Min(4),
        ])
        .split(inner);

    let headline = Paragraph::new(vec![Line::from(vec![
        Span::styled("2026 round ", Style::default().fg(Color::Gray)),
        Span::styled(
            app.dashboard.f1.current_round.as_str(),
            Style::default().fg(Color::LightCyan),
        ),
    ])]);
    frame.render_widget(headline, chunks[0]);

    let standings = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
        .split(chunks[1]);

    let mut driver_lines = vec![Line::from(Span::styled(
        "Drivers Top 3",
        Style::default()
            .fg(Color::Rgb(136, 180, 222))
            .add_modifier(Modifier::BOLD),
    ))];
    let driver_name_width = app
        .dashboard
        .f1
        .driver_standings
        .iter()
        .take(3)
        .map(|row| row.name.chars().count())
        .max()
        .unwrap_or(0)
        .max(12);
    for row in app.dashboard.f1.driver_standings.iter().take(3) {
        driver_lines.push(Line::from(Span::raw(format!(
            "P{} {:<width$}\t{:>3} pts",
            row.position,
            row.name,
            row.points,
            width = driver_name_width
        ))));
    }
    frame.render_widget(
        Paragraph::new(driver_lines).wrap(Wrap { trim: true }),
        standings[0],
    );

    let mut constructor_lines = vec![Line::from(Span::styled(
        "Constructors Top 3",
        Style::default()
            .fg(Color::Rgb(255, 168, 77))
            .add_modifier(Modifier::BOLD),
    ))];
    let constructor_name_width = app
        .dashboard
        .f1
        .constructor_standings
        .iter()
        .take(3)
        .map(|row| row.name.chars().count())
        .max()
        .unwrap_or(0)
        .max(12);
    for row in app.dashboard.f1.constructor_standings.iter().take(3) {
        constructor_lines.push(Line::from(Span::raw(format!(
            "P{} {:<width$}\t{:>3} pts",
            row.position,
            row.name,
            row.points,
            width = constructor_name_width
        ))));
    }
    frame.render_widget(
        Paragraph::new(constructor_lines).wrap(Wrap { trim: true }),
        standings[1],
    );

    let mut lines = vec![Line::from(Span::styled(
        "Upcoming races (GMT)",
        Style::default()
            .fg(Color::Rgb(136, 180, 222))
            .add_modifier(Modifier::BOLD),
    ))];
    for race in app.dashboard.f1.upcoming_races.iter().take(3) {
        lines.push(Line::from(vec![
            Span::styled(
                format!("R{} ", race.round),
                Style::default().fg(Color::DarkGray),
            ),
            Span::raw(trim_label(&race.race_name, chunks[2].width as usize / 2)),
        ]));
        lines.push(Line::from(Span::styled(
            race.race_time_gmt.as_str(),
            Style::default().fg(Color::Gray),
        )));
    }
    lines.push(Line::from(Span::styled(
        "Press Enter for full F1 board",
        Style::default().fg(Color::DarkGray),
    )));
    frame.render_widget(Paragraph::new(lines).wrap(Wrap { trim: true }), chunks[2]);
}

fn render_team_detail_overlay(frame: &mut Frame<'_>, app: &App, area: Rect) {
    let popup = centered_rect(84, 82, area);
    frame.render_widget(Clear, popup);

    let block = overlay_block(" Team View ");
    let inner = block.inner(popup);
    frame.render_widget(block, popup);

    let Some(detail) = app.team_detail.as_ref() else {
        let loading = Paragraph::new(vec![
            Line::from(Span::styled(
                "Loading season results and fixtures...",
                Style::default()
                    .fg(Color::White)
                    .add_modifier(Modifier::BOLD),
            )),
            Line::from(Span::styled(
                loading_bar(app.animation_tick, inner.width as usize),
                Style::default().fg(Color::LightCyan),
            )),
            Line::from(Span::styled(
                "This team is being warmed into the football cache so future opens are immediate.",
                Style::default().fg(Color::Gray),
            )),
        ])
        .alignment(Alignment::Center)
        .wrap(Wrap { trim: true });
        frame.render_widget(loading, inner);
        return;
    };

    let sections = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),
            Constraint::Min(12),
            Constraint::Length(2),
        ])
        .split(inner);

    let summary = Paragraph::new(vec![
        Line::from(Span::styled(
            detail.team.as_str(),
            Style::default()
                .fg(Color::White)
                .add_modifier(Modifier::BOLD),
        )),
        Line::from(vec![
            Span::styled("Form: ", Style::default().fg(Color::Gray)),
            Span::styled(detail.form.as_str(), Style::default().fg(Color::LightGreen)),
            Span::raw("   "),
            Span::styled("Back: ", Style::default().fg(Color::Gray)),
            Span::raw("`b` / `Esc`"),
        ]),
    ]);
    frame.render_widget(summary, sections[0]);

    render_team_season_box(
        frame,
        detail,
        sections[1],
        app.team_detail_scroll,
        app.team_detail_selected,
    );

    frame.render_widget(
        Paragraph::new(vec![
            Line::from(Span::styled(
                "Full current-season schedule from the live Football Web Pages team feed. Cup ties are highlighted.",
                Style::default().fg(Color::Gray),
            )),
            Line::from(Span::styled(
                "Scroll: `j` / `k`    Match detail: `Enter`    Back: `b` / `Esc`",
                Style::default().fg(Color::DarkGray),
            )),
        ])
        .wrap(Wrap { trim: true }),
        sections[2],
    );
}

fn render_match_detail_overlay(frame: &mut Frame<'_>, app: &App, area: Rect) {
    let popup = centered_rect(72, 74, area);
    frame.render_widget(Clear, popup);

    let block = overlay_block(" Match Detail ");
    let inner = block.inner(popup);
    frame.render_widget(block, popup);

    let Some(detail) = app.match_detail.as_ref() else {
        let loading_label = app
            .selected_team_match()
            .map(|item| item.summary.as_str())
            .unwrap_or("selected fixture");
        frame.render_widget(
            Paragraph::new(vec![
                Line::from(Span::styled(
                    format!("Loading match detail for {loading_label}..."),
                    Style::default()
                        .fg(Color::White)
                        .add_modifier(Modifier::BOLD),
                )),
                Line::from(Span::styled(
                    loading_bar(app.animation_tick, inner.width as usize),
                    Style::default().fg(Color::LightCyan),
                )),
                Line::from(Span::styled(
                    "This pane stacks on top of the team season list. Press `Esc` to drop back one level.",
                    Style::default().fg(Color::Gray),
                )),
            ])
            .alignment(Alignment::Center)
            .wrap(Wrap { trim: true }),
            inner,
        );
        return;
    };

    let sections = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(4),
            Constraint::Min(10),
            Constraint::Length(2),
        ])
        .split(inner);

    let selected_match = app.selected_team_match();
    let attendance = if !detail.attendance.is_empty() {
        detail.attendance.as_str()
    } else if let Some(match_row) = selected_match.filter(|item| !item.attendance.is_empty()) {
        match_row.attendance.as_str()
    } else {
        "TBC"
    };
    let kickoff = if detail.kickoff.is_empty() {
        if let Some(match_row) = selected_match {
            match_row.status.as_str()
        } else {
            "TBC"
        }
    } else {
        detail.kickoff.as_str()
    };
    let venue = if detail.venue.is_empty() {
        "Venue TBC"
    } else {
        detail.venue.as_str()
    };
    let competition = if detail.competition.is_empty() {
        selected_match
            .map(|item| item.competition.as_str())
            .unwrap_or_default()
    } else {
        detail.competition.as_str()
    };

    let header = Paragraph::new(vec![
        Line::from(Span::styled(
            detail.title.as_str(),
            Style::default()
                .fg(Color::White)
                .add_modifier(Modifier::BOLD),
        )),
        Line::from(vec![
            Span::styled("Date ", Style::default().fg(Color::Gray)),
            Span::raw(detail.date_label.as_str()),
            Span::raw("   "),
            Span::styled("Kick-off ", Style::default().fg(Color::Gray)),
            Span::raw(kickoff),
        ]),
        Line::from(vec![
            Span::styled("Venue ", Style::default().fg(Color::Gray)),
            Span::raw(venue),
            Span::raw("   "),
            Span::styled("Attendance ", Style::default().fg(Color::Gray)),
            Span::raw(attendance),
        ]),
        Line::from(vec![
            Span::styled("Referee ", Style::default().fg(Color::Gray)),
            Span::raw(if detail.referee.is_empty() {
                "TBC"
            } else {
                detail.referee.as_str()
            }),
            Span::raw("   "),
            Span::styled("Competition ", Style::default().fg(Color::Gray)),
            Span::raw(competition),
        ]),
    ])
    .wrap(Wrap { trim: true });
    frame.render_widget(header, sections[0]);

    let home_lineup = match_lineup_lines(
        detail.home_team.as_str(),
        detail.home_manager.as_str(),
        &detail.home_starters,
        &detail.home_substitutes,
    );
    let away_lineup = match_lineup_lines(
        detail.away_team.as_str(),
        detail.away_manager.as_str(),
        &detail.away_starters,
        &detail.away_substitutes,
    );
    let show_lineups = !home_lineup.is_empty() || !away_lineup.is_empty();
    let event_lines = match_event_lines(
        detail,
        selected_match.and_then(|item| (!item.scorers.is_empty()).then_some(item.scorers.as_str())),
    );

    if show_lineups {
        let max_lineup_lines = home_lineup.len().max(away_lineup.len()) as u16;
        let lineup_height = max_lineup_lines
            .saturating_add(2)
            .min(sections[1].height.saturating_sub(6))
            .max(8);
        let body = Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Length(lineup_height), Constraint::Min(6)])
            .split(sections[1]);
        let lineup_cols = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
            .split(body[0]);

        frame.render_widget(
            Paragraph::new(home_lineup)
                .block(
                    Block::default()
                        .borders(Borders::ALL)
                        .border_type(BorderType::Rounded)
                        .title(" Home XI ")
                        .border_style(Style::default().fg(Color::Rgb(58, 84, 110))),
                )
                .wrap(Wrap { trim: true }),
            lineup_cols[0],
        );
        frame.render_widget(
            Paragraph::new(away_lineup)
                .block(
                    Block::default()
                        .borders(Borders::ALL)
                        .border_type(BorderType::Rounded)
                        .title(" Away XI ")
                        .border_style(Style::default().fg(Color::Rgb(58, 84, 110))),
                )
                .wrap(Wrap { trim: true }),
            lineup_cols[1],
        );
        frame.render_widget(
            Paragraph::new(event_lines)
                .wrap(Wrap { trim: true })
                .scroll((app.match_detail_scroll as u16, 0)),
            body[1],
        );
    } else {
        frame.render_widget(
            Paragraph::new(event_lines)
                .wrap(Wrap { trim: true })
                .scroll((app.match_detail_scroll as u16, 0)),
            sections[1],
        );
    }

    frame.render_widget(
        Paragraph::new(vec![
            Line::from(Span::styled(
                "Scroll events: `j` / `k`    Back one pane: `b` / `Esc`",
                Style::default().fg(Color::DarkGray),
            )),
            Line::from(Span::styled(
                "Line-ups render side by side when the selected match page provides them.",
                Style::default().fg(Color::Gray),
            )),
        ])
        .wrap(Wrap { trim: true }),
        sections[2],
    );
}

fn render_news_detail_overlay(frame: &mut Frame<'_>, app: &App, area: Rect) {
    let popup = centered_rect(84, 82, area);
    frame.render_widget(Clear, popup);

    let block = overlay_block(" Story View ");
    let inner = block.inner(popup);
    frame.render_widget(block, popup);

    let Some(detail) = app.article_detail.as_ref() else {
        let loading = Paragraph::new("Loading article summary, byline and body snippets...")
            .alignment(Alignment::Center)
            .style(Style::default().fg(Color::White));
        frame.render_widget(loading, inner);
        return;
    };

    let mut lines = vec![
        Line::from(Span::styled(
            detail.title.as_str(),
            Style::default()
                .fg(Color::White)
                .add_modifier(Modifier::BOLD),
        )),
        Line::from(vec![
            Span::styled("Published: ", Style::default().fg(Color::Gray)),
            Span::raw(detail.published.as_str()),
        ]),
        Line::from(vec![
            Span::styled("Byline: ", Style::default().fg(Color::Gray)),
            Span::raw(detail.byline.as_str()),
        ]),
        Line::from(Span::styled(
            detail.summary.as_str(),
            Style::default().fg(Color::LightCyan),
        )),
        Line::from(Span::raw("")),
    ];

    for paragraph in &detail.paragraphs {
        lines.push(Line::from(paragraph.as_str()));
        lines.push(Line::from(Span::raw("")));
    }

    lines.push(Line::from(Span::raw("")));
    lines.push(Line::from(Span::styled(
        "Open Source",
        Style::default()
            .fg(Color::Black)
            .bg(Color::Rgb(114, 224, 219))
            .add_modifier(Modifier::BOLD),
    )));
    lines.push(Line::from(Span::styled(
        detail.link.as_str(),
        Style::default().fg(Color::LightCyan),
    )));
    lines.push(Line::from(Span::styled(
        "Press Enter to open in your browser. Back: `b` / `Esc`",
        Style::default().fg(Color::DarkGray),
    )));

    frame.render_widget(
        Paragraph::new(lines)
            .wrap(Wrap { trim: true })
            .alignment(Alignment::Left),
        inner,
    );
}

fn render_space_detail_overlay(frame: &mut Frame<'_>, app: &App, area: Rect) {
    let popup = centered_rect(90, 86, area);
    frame.render_widget(Clear, popup);

    let block = overlay_block(" Space Desk ");
    let inner = block.inner(popup);
    frame.render_widget(block, popup);

    let sections = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(4),
            Constraint::Min(16),
            Constraint::Length(2),
        ])
        .split(inner);

    let space = &app.dashboard.space;
    let header = Paragraph::new(vec![
        Line::from(vec![
            Span::styled("ISS fix ", Style::default().fg(Color::LightCyan)),
            Span::raw(space.timestamp_gmt.as_str()),
            Span::raw("   "),
            Span::styled("Lat/Lon ", Style::default().fg(Color::DarkGray)),
            Span::raw(format!("{:+.2} / {:+.2}", space.latitude, space.longitude)),
        ]),
        Line::from(vec![
            Span::styled("Alt ", Style::default().fg(Color::DarkGray)),
            Span::raw(format!("{:.0} km", space.altitude_km)),
            Span::raw("   "),
            Span::styled("Vel ", Style::default().fg(Color::DarkGray)),
            Span::raw(format!("{:.0} km/h", space.velocity_kmh)),
            Span::raw("   "),
            Span::styled("Visibility ", Style::default().fg(Color::DarkGray)),
            Span::styled(space.visibility.as_str(), Style::default().fg(Color::Yellow)),
        ]),
        Line::from(Span::styled(
            "The green line is sampled from recent and predicted ISS positions around the live fix. Select a headline below and press Enter for article detail.",
            Style::default().fg(Color::Gray),
        )),
    ])
    .wrap(Wrap { trim: true });
    frame.render_widget(header, sections[0]);

    let body = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(64), Constraint::Percentage(36)])
        .split(sections[1]);

    let orbit_points = if space.track_points.is_empty() {
        vec![(space.longitude, space.latitude)]
    } else {
        space.track_points.clone()
    };
    let dense_orbit_points = densify_track(&orbit_points);
    let moving_east = iss_moving_east(&dense_orbit_points);
    let arrow_label = if moving_east { ">>>" } else { "<<<" };
    let orbit_segments = orbit_segments(&dense_orbit_points);
    let orbit_draw_points = orbit_display_points(&orbit_segments);
    let map = Canvas::default()
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_type(BorderType::Rounded)
                .title(" ISS Global Map ")
                .border_style(Style::default().fg(Color::Rgb(58, 84, 110))),
        )
        .x_bounds([-180.0, 180.0])
        .y_bounds([-90.0, 90.0])
        .paint(|ctx| {
            ctx.draw(&Map {
                color: Color::Rgb(56, 86, 110),
                resolution: MapResolution::High,
            });
            for (start, end) in &orbit_segments {
                ctx.draw(&CanvasLine {
                    x1: start.0,
                    y1: start.1,
                    x2: end.0,
                    y2: end.1,
                    color: Color::LightGreen,
                });
            }
            if !space.track_points.is_empty() {
                ctx.draw(&Points {
                    coords: orbit_draw_points.as_slice(),
                    color: Color::LightGreen,
                });
            }
            ctx.draw(&CanvasLine {
                x1: wrap_longitude(space.longitude - 3.0),
                y1: space.latitude,
                x2: wrap_longitude(space.longitude + 3.0),
                y2: space.latitude,
                color: Color::Red,
            });
            ctx.draw(&CanvasLine {
                x1: space.longitude,
                y1: (space.latitude - 2.2).clamp(-89.0, 89.0),
                x2: space.longitude,
                y2: (space.latitude + 2.2).clamp(-89.0, 89.0),
                color: Color::Red,
            });
            ctx.draw(&Points {
                coords: &[(space.longitude, space.latitude)],
                color: Color::Red,
            });
            ctx.print(
                wrap_longitude(if moving_east {
                    space.longitude - 8.0
                } else {
                    space.longitude + 2.0
                }),
                (space.latitude + 3.0).clamp(-86.0, 86.0),
                Span::styled(
                    arrow_label,
                    Style::default().fg(Color::Red).add_modifier(Modifier::BOLD),
                ),
            );
        });
    frame.render_widget(map, body[0]);

    let items: Vec<ListItem> = space
        .headlines
        .iter()
        .enumerate()
        .take(body[1].height.saturating_sub(1) as usize)
        .map(|(index, headline)| {
            let style = if index == app.selected_space_news {
                Style::default()
                    .fg(Color::Black)
                    .bg(Color::Rgb(114, 224, 219))
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(Color::White)
            };
            ListItem::new(vec![
                Line::from(Span::styled(
                    trim_label(&headline.title, sections[2].width as usize),
                    style,
                )),
                Line::from(Span::styled(
                    trim_label(&headline.published, sections[2].width as usize),
                    Style::default().fg(Color::DarkGray),
                )),
            ])
        })
        .collect();
    frame.render_widget(
        List::new(items).block(
            Block::default()
                .borders(Borders::ALL)
                .border_type(BorderType::Rounded)
                .title(" Space Headlines ")
                .border_style(Style::default().fg(Color::Rgb(58, 84, 110))),
        ),
        body[1],
    );

    let mut footer_lines = vec![Line::from(Span::styled(
        format!(
            "Track: sampled ISS ground path, red {} = direction of travel. `j` / `k` selects headlines, `Enter` opens story detail on top, `b` returns.",
            arrow_label
        ),
        Style::default().fg(Color::DarkGray),
    ))];
    if app.iss_refresh_in_flight && space.track_points.is_empty() {
        footer_lines.push(Line::from(vec![
            Span::styled(
                "Loading orbital path... ",
                Style::default().fg(Color::White),
            ),
            Span::styled(
                loading_bar(app.animation_tick, sections[2].width as usize / 2),
                Style::default().fg(Color::LightGreen),
            ),
        ]));
    } else {
        footer_lines.push(Line::from(Span::styled(
            "Orbital path loaded from sampled ISS positions around the current fix.",
            Style::default().fg(Color::Gray),
        )));
    }
    frame.render_widget(
        Paragraph::new(footer_lines).wrap(Wrap { trim: true }),
        sections[2],
    );
}

fn render_economy_detail_overlay(frame: &mut Frame<'_>, app: &App, area: Rect) {
    let popup = centered_rect(86, 82, area);
    frame.render_widget(Clear, popup);

    let block = overlay_block(" Economy Detail ");
    let inner = block.inner(popup);
    frame.render_widget(block, popup);

    let sections = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(4),
            Constraint::Min(10),
            Constraint::Length(2),
        ])
        .split(inner);

    let economy = &app.dashboard.economy;
    let header = Paragraph::new(vec![
        Line::from(vec![
            Span::styled("Inflation release: ", Style::default().fg(Color::Gray)),
            Span::raw(economy.inflation_release.as_str()),
            Span::raw("   "),
            Span::styled("CPI ", Style::default().fg(Color::DarkGray)),
            Span::styled(
                format!("{}%", economy.cpi_annual),
                Style::default().fg(Color::White).add_modifier(Modifier::BOLD),
            ),
            Span::raw("   "),
            Span::styled("CPIH ", Style::default().fg(Color::DarkGray)),
            Span::styled(
                format!("{}%", economy.cpih_annual),
                Style::default().fg(Color::White).add_modifier(Modifier::BOLD),
            ),
        ]),
        Line::from(Span::styled(
            trim_label(&economy.summary, sections[0].width as usize),
            Style::default().fg(Color::Gray),
        )),
        Line::from(Span::styled(
            "Enter opens a source page for ISA and mortgage rows, or opens article detail for business stories.",
            Style::default().fg(Color::DarkGray),
        )),
    ])
    .wrap(Wrap { trim: true });
    frame.render_widget(header, sections[0]);

    let items = app.economy_items();
    let lines: Vec<ListItem> = items
        .iter()
        .enumerate()
        .skip(app.economy_detail_scroll)
        .take(sections[1].height as usize / 2)
        .map(|(index, item)| {
            let style = if index == app.selected_economy {
                Style::default()
                    .fg(Color::Black)
                    .bg(Color::Rgb(114, 224, 219))
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(Color::White)
            };
            ListItem::new(vec![
                Line::from(Span::styled(
                    trim_label(&item.label(), sections[1].width as usize),
                    style,
                )),
                Line::from(Span::styled(
                    trim_label(&item.sublabel(), sections[1].width as usize),
                    Style::default().fg(Color::DarkGray),
                )),
            ])
        })
        .collect();
    frame.render_widget(List::new(lines), sections[1]);

    frame.render_widget(
        Paragraph::new(vec![
            Line::from(Span::styled(
                "Navigate: `j` / `k`    Open: `Enter`    Back: `b` / `Esc`",
                Style::default().fg(Color::DarkGray),
            )),
            Line::from(Span::styled(
                "Economy rows stay live on the normal dashboard refresh cycle.",
                Style::default().fg(Color::Gray),
            )),
        ])
        .wrap(Wrap { trim: true }),
        sections[2],
    );
}

fn render_f1_detail_overlay(frame: &mut Frame<'_>, app: &App, area: Rect) {
    let popup = centered_rect(92, 88, area);
    frame.render_widget(Clear, popup);

    let block = overlay_block(" Formula 1 Board ");
    let inner = block.inner(popup);
    frame.render_widget(block, popup);

    let sections = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(4),
            Constraint::Length(13),
            Constraint::Min(10),
            Constraint::Length(2),
        ])
        .split(inner);

    let header = Paragraph::new(vec![
        Line::from(vec![
            Span::styled("2026 current round: ", Style::default().fg(Color::Gray)),
            Span::styled(
                app.dashboard.f1.current_round.as_str(),
                Style::default()
                    .fg(Color::LightCyan)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::raw("   "),
            Span::styled("Times shown in GMT", Style::default().fg(Color::Yellow)),
        ]),
        Line::from(Span::styled(
            "Use `h` / `l` or `Tab` to move between Drivers, Constructors and Results, then `Enter` to open stacked detail.",
            Style::default().fg(Color::Gray),
        )),
        Line::from(Span::styled(
            "Driver and constructor tables now include the full field, including entries on zero points.",
            Style::default().fg(Color::DarkGray),
        )),
    ]);
    frame.render_widget(header, sections[0]);

    let top = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(58), Constraint::Percentage(42)])
        .split(sections[1]);
    render_f1_driver_table(frame, app, top[0]);
    render_f1_constructor_table(frame, app, top[1]);

    let bottom = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(52), Constraint::Percentage(48)])
        .split(sections[2]);
    render_f1_results_box(frame, app, bottom[0]);
    render_f1_upcoming_box(frame, &app.dashboard.f1, bottom[1]);

    frame.render_widget(
        Paragraph::new(Line::from(Span::styled(
            "Move section: `h` / `l` or `Tab`    Navigate rows: `j` / `k`    Open: `Enter`    Back: `b` / `Esc`",
            Style::default().fg(Color::DarkGray),
        ))),
        sections[3],
    );
}

fn render_f1_driver_table(frame: &mut Frame<'_>, app: &App, area: Rect) {
    let focused = app.f1_board_focus == F1BoardFocus::Drivers;
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .title(" Drivers ")
        .border_style(if focused {
            Style::default().fg(Color::LightCyan)
        } else {
            Style::default().fg(Color::Rgb(58, 84, 110))
        });
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let sections = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(1), Constraint::Min(1)])
        .split(inner);
    let table_width = f1_driver_table_width(sections[1].width as usize) as u16;
    let table_area = Rect {
        x: sections[1].x,
        y: sections[0].y,
        width: sections[1].width.min(table_width),
        height: inner.height,
    };
    let table_sections = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(1), Constraint::Min(1)])
        .split(table_area);
    let widths = f1_driver_column_widths(table_sections[1].width as usize);
    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(
                pad_column("#", widths.0),
                Style::default()
                    .fg(Color::Rgb(136, 180, 222))
                    .add_modifier(Modifier::BOLD),
            ),
            Span::raw(" "),
            Span::styled(
                pad_column("Driver", widths.1),
                Style::default()
                    .fg(Color::Rgb(136, 180, 222))
                    .add_modifier(Modifier::BOLD),
            ),
            Span::raw(" "),
            Span::styled(
                pad_column("Team", widths.2),
                Style::default()
                    .fg(Color::Rgb(136, 180, 222))
                    .add_modifier(Modifier::BOLD),
            ),
            Span::raw(" "),
            Span::styled(
                pad_column("Pts", widths.3),
                Style::default()
                    .fg(Color::Rgb(136, 180, 222))
                    .add_modifier(Modifier::BOLD),
            ),
        ])),
        table_sections[0],
    );

    let rows: Vec<ListItem> = app
        .dashboard
        .f1
        .driver_standings
        .iter()
        .enumerate()
        .skip(app.f1_driver_scroll)
        .take(table_sections[1].height as usize)
        .map(|(index, row)| {
            let is_selected = focused && index == app.selected_f1_driver;
            let row_style = if is_selected {
                Style::default()
                    .fg(Color::Black)
                    .bg(Color::Rgb(114, 224, 219))
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default()
            };
            ListItem::new(Line::from(vec![
                Span::styled(
                    pad_column(&row.position.to_string(), widths.0),
                    if is_selected {
                        row_style
                    } else {
                        Style::default().fg(Color::DarkGray)
                    },
                ),
                Span::styled(" ", row_style),
                Span::styled(
                    pad_column(&row.name, widths.1),
                    if is_selected {
                        row_style
                    } else {
                        Style::default().fg(Color::White)
                    },
                ),
                Span::styled(" ", row_style),
                Span::styled(
                    pad_column(&row.team, widths.2),
                    if is_selected {
                        row_style
                    } else {
                        Style::default().fg(Color::Gray)
                    },
                ),
                Span::styled(" ", row_style),
                Span::styled(
                    format!("{:>width$}", row.points, width = widths.3),
                    if is_selected {
                        row_style
                    } else {
                        Style::default().fg(Color::LightGreen)
                    },
                ),
            ]))
        })
        .collect();
    frame.render_widget(List::new(rows), table_sections[1]);
}

fn render_f1_constructor_table(frame: &mut Frame<'_>, app: &App, area: Rect) {
    let focused = app.f1_board_focus == F1BoardFocus::Constructors;
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .title(" Constructors ")
        .border_style(if focused {
            Style::default().fg(Color::LightCyan)
        } else {
            Style::default().fg(Color::Rgb(58, 84, 110))
        });
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let sections = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(1), Constraint::Min(1)])
        .split(inner);
    let widths = f1_constructor_column_widths(sections[1].width as usize);
    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(
                pad_column("#", widths.0),
                Style::default()
                    .fg(Color::Rgb(255, 168, 77))
                    .add_modifier(Modifier::BOLD),
            ),
            Span::raw(" "),
            Span::styled(
                pad_column("Constructor", widths.1),
                Style::default()
                    .fg(Color::Rgb(255, 168, 77))
                    .add_modifier(Modifier::BOLD),
            ),
            Span::raw(" "),
            Span::styled(
                pad_column("Pts", widths.2),
                Style::default()
                    .fg(Color::Rgb(255, 168, 77))
                    .add_modifier(Modifier::BOLD),
            ),
        ])),
        sections[0],
    );

    let rows: Vec<ListItem> = app
        .dashboard
        .f1
        .constructor_standings
        .iter()
        .enumerate()
        .skip(app.f1_constructor_scroll)
        .take(sections[1].height as usize)
        .map(|(index, row)| {
            let is_selected = focused && index == app.selected_f1_constructor;
            let row_style = if is_selected {
                Style::default()
                    .fg(Color::Black)
                    .bg(Color::Rgb(114, 224, 219))
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default()
            };
            ListItem::new(Line::from(vec![
                Span::styled(
                    pad_column(&row.position.to_string(), widths.0),
                    if is_selected {
                        row_style
                    } else {
                        Style::default().fg(Color::DarkGray)
                    },
                ),
                Span::styled(" ", row_style),
                Span::styled(
                    pad_column(&row.name, widths.1),
                    if is_selected {
                        row_style
                    } else {
                        Style::default().fg(Color::White)
                    },
                ),
                Span::styled(" ", row_style),
                Span::styled(
                    format!("{:>width$}", row.points, width = widths.2),
                    if is_selected {
                        row_style
                    } else {
                        Style::default().fg(Color::LightGreen)
                    },
                ),
            ]))
        })
        .collect();
    frame.render_widget(List::new(rows), sections[1]);
}

fn render_f1_results_box(frame: &mut Frame<'_>, app: &App, area: Rect) {
    let focused = app.f1_board_focus == F1BoardFocus::Results;
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .title(" Results So Far ")
        .border_style(if focused {
            Style::default().fg(Color::LightCyan)
        } else {
            Style::default().fg(Color::Rgb(58, 84, 110))
        });
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let list_width = f1_results_list_width(inner.width as usize) as u16;
    let list_area = Rect {
        x: inner.x,
        y: inner.y,
        width: inner.width.min(list_width),
        height: inner.height,
    };
    let visible_items = list_area.height as usize;
    let rows: Vec<ListItem> = app
        .dashboard
        .f1
        .completed_races
        .iter()
        .enumerate()
        .skip(app.f1_results_scroll)
        .take(visible_items)
        .map(|(index, race)| {
            let is_selected = focused && index == app.selected_f1_result;
            let row_style = if is_selected {
                Style::default()
                    .fg(Color::Black)
                    .bg(Color::Rgb(114, 224, 219))
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default()
            };
            ListItem::new(Line::from(vec![
                Span::styled(
                    pad_column(&format!("R{:02}", race.round), 4),
                    if is_selected {
                        row_style
                    } else {
                        Style::default().fg(Color::DarkGray)
                    },
                ),
                Span::styled(" ", row_style),
                Span::styled(
                    pad_column(&race.race_name, 24),
                    if is_selected {
                        row_style
                    } else {
                        Style::default()
                            .fg(Color::White)
                            .add_modifier(Modifier::BOLD)
                    },
                ),
                Span::styled(" ", row_style),
                Span::styled(
                    trim_label(&race.podium, list_area.width.saturating_sub(30) as usize),
                    if is_selected {
                        row_style
                    } else {
                        Style::default().fg(Color::LightGreen)
                    },
                ),
            ]))
        })
        .collect();
    frame.render_widget(List::new(rows), list_area);
}

fn render_f1_upcoming_box(frame: &mut Frame<'_>, f1: &F1Data, area: Rect) {
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .title(" Upcoming Races ")
        .border_style(Style::default().fg(Color::Rgb(58, 84, 110)));
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let widths = f1_upcoming_column_widths(inner.width as usize);
    let rows: Vec<ListItem> = f1
        .upcoming_races
        .iter()
        .take(inner.height as usize)
        .map(|race| {
            ListItem::new(Line::from(vec![
                Span::styled(
                    pad_column(&format!("R{:02}", race.round), widths.0),
                    Style::default().fg(Color::DarkGray),
                ),
                Span::raw(" "),
                Span::styled(
                    pad_column(&race.race_name, widths.1),
                    Style::default()
                        .fg(Color::White)
                        .add_modifier(Modifier::BOLD),
                ),
                Span::raw(" "),
                Span::styled(
                    pad_column(&race.race_time_gmt, widths.2),
                    Style::default().fg(Color::LightCyan),
                ),
            ]))
        })
        .collect();
    frame.render_widget(List::new(rows), inner);
}

fn render_f1_race_detail_overlay(frame: &mut Frame<'_>, app: &App, area: Rect) {
    let popup = centered_rect(84, 82, area);
    frame.render_widget(Clear, popup);

    let block = overlay_block(" F1 Race Detail ");
    let inner = block.inner(popup);
    frame.render_widget(block, popup);

    let Some(detail) = app.f1_race_detail.as_ref() else {
        let loading_label = app
            .selected_f1_race()
            .map(|race| race.race_name.as_str())
            .unwrap_or("selected race");
        frame.render_widget(
            Paragraph::new(vec![
                Line::from(Span::styled(
                    format!("Loading race weekend detail for {loading_label}..."),
                    Style::default()
                        .fg(Color::White)
                        .add_modifier(Modifier::BOLD),
                )),
                Line::from(Span::styled(
                    loading_bar(app.animation_tick, inner.width as usize),
                    Style::default().fg(Color::LightCyan),
                )),
                Line::from(Span::styled(
                    "This pane stacks on top of the F1 board. Press `Esc` to drop back one level.",
                    Style::default().fg(Color::Gray),
                )),
            ])
            .alignment(Alignment::Center)
            .wrap(Wrap { trim: true }),
            inner,
        );
        return;
    };

    let sections = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(5),
            Constraint::Min(10),
            Constraint::Length(2),
        ])
        .split(inner);

    let mut meta_line = vec![
        Span::styled("Location ", Style::default().fg(Color::Gray)),
        Span::raw(format!("{}, {}", detail.locality, detail.country)),
        Span::raw("   "),
        Span::styled("Circuit ", Style::default().fg(Color::Gray)),
        Span::raw(detail.circuit_name.as_str()),
    ];
    if detail.locality.is_empty() && detail.country.is_empty() {
        meta_line = vec![
            Span::styled("Circuit ", Style::default().fg(Color::Gray)),
            Span::raw(detail.circuit_name.as_str()),
        ];
    }

    let mut schedule_lines = vec![
        Line::from(Span::styled(
            format!("Round {}  {}", detail.round, detail.race_name),
            Style::default()
                .fg(Color::White)
                .add_modifier(Modifier::BOLD),
        )),
        Line::from(meta_line),
        Line::from(vec![
            Span::styled("Race ", Style::default().fg(Color::Gray)),
            Span::raw(detail.race_time_gmt.as_str()),
            Span::raw("   "),
            Span::styled("Qualifying ", Style::default().fg(Color::Gray)),
            Span::raw(detail.qualifying_time_gmt.as_str()),
        ]),
    ];
    if !detail.fastest_lap_driver.is_empty() && !detail.fastest_lap_time.is_empty() {
        schedule_lines.push(Line::from(vec![
            Span::styled("Fastest lap ", Style::default().fg(Color::Gray)),
            Span::styled(
                detail.fastest_lap_driver.as_str(),
                Style::default()
                    .fg(Color::Yellow)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::raw("  "),
            Span::styled(
                detail.fastest_lap_time.as_str(),
                Style::default()
                    .fg(Color::Yellow)
                    .add_modifier(Modifier::BOLD),
            ),
        ]));
    }
    if !detail.sprint_qualifying_time_gmt.is_empty() || !detail.sprint_time_gmt.is_empty() {
        schedule_lines.push(Line::from(vec![
            Span::styled("Sprint Qualifying ", Style::default().fg(Color::Gray)),
            Span::raw(if detail.sprint_qualifying_time_gmt.is_empty() {
                "n/a"
            } else {
                detail.sprint_qualifying_time_gmt.as_str()
            }),
            Span::raw("   "),
            Span::styled("Sprint ", Style::default().fg(Color::Gray)),
            Span::raw(if detail.sprint_time_gmt.is_empty() {
                "n/a"
            } else {
                detail.sprint_time_gmt.as_str()
            }),
        ]));
    }
    schedule_lines.push(Line::from(Span::styled(
        "Full classifications are listed below in weekend order.",
        Style::default().fg(Color::DarkGray),
    )));
    frame.render_widget(
        Paragraph::new(schedule_lines).wrap(Wrap { trim: true }),
        sections[0],
    );
    let qualifying_lines = f1_qualifying_lines("Qualifying", &detail.qualifying_results);
    let race_lines = f1_classification_lines(
        "Race Result",
        &detail.race_results,
        (!detail.fastest_lap_driver.is_empty() && !detail.fastest_lap_time.is_empty()).then_some((
            detail.fastest_lap_driver.as_str(),
            detail.fastest_lap_time.as_str(),
        )),
    );
    let sprint_qualifying_lines =
        f1_sprint_qualifying_lines("Sprint Qualifying", &detail.sprint_qualifying_results);
    let sprint_lines = f1_classification_lines("Sprint Race", &detail.sprint_results, None);
    let has_sprint_row = !sprint_qualifying_lines.is_empty() || !sprint_lines.is_empty();

    if has_sprint_row {
        let rows = Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
            .split(sections[1]);
        let top = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
            .split(rows[0]);
        let bottom = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
            .split(rows[1]);

        render_f1_session_box(
            frame,
            " Qualifying ",
            qualifying_lines,
            top[0],
            Color::LightCyan,
            app.f1_race_detail_scroll,
        );
        render_f1_session_box(
            frame,
            " Race Result ",
            race_lines,
            top[1],
            Color::LightGreen,
            app.f1_race_detail_scroll,
        );
        render_f1_session_box(
            frame,
            " Sprint Qualifying ",
            sprint_qualifying_lines,
            bottom[0],
            Color::Yellow,
            app.f1_race_detail_scroll,
        );
        render_f1_session_box(
            frame,
            " Sprint Race ",
            sprint_lines,
            bottom[1],
            Color::LightGreen,
            app.f1_race_detail_scroll,
        );
    } else {
        let top = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
            .split(sections[1]);
        render_f1_session_box(
            frame,
            " Qualifying ",
            qualifying_lines,
            top[0],
            Color::LightCyan,
            app.f1_race_detail_scroll,
        );
        render_f1_session_box(
            frame,
            " Race Result ",
            race_lines,
            top[1],
            Color::LightGreen,
            app.f1_race_detail_scroll,
        );
    }

    frame.render_widget(
        Paragraph::new(Line::from(Span::styled(
            "Scroll both session rows: `j` / `k`    Back one pane: `b` / `Esc`",
            Style::default().fg(Color::DarkGray),
        ))),
        sections[2],
    );
}

fn render_f1_participant_detail_overlay(frame: &mut Frame<'_>, app: &App, area: Rect) {
    let popup = centered_rect(84, 80, area);
    frame.render_widget(Clear, popup);

    let block = overlay_block(" F1 Season Detail ");
    let inner = block.inner(popup);
    frame.render_widget(block, popup);

    if let Some(error) = app.f1_participant_detail_error.as_ref() {
        frame.render_widget(
            Paragraph::new(vec![
                Line::from(Span::styled(
                    "Could not load F1 season detail.",
                    Style::default()
                        .fg(Color::White)
                        .add_modifier(Modifier::BOLD),
                )),
                Line::from(Span::styled(
                    error.as_str(),
                    Style::default().fg(Color::LightRed),
                )),
                Line::from(""),
                Line::from(Span::styled(
                    "Press `Enter` to retry or `Esc` to close this pane.",
                    Style::default().fg(Color::Gray),
                )),
            ])
            .alignment(Alignment::Center)
            .wrap(Wrap { trim: true }),
            inner,
        );
        return;
    }

    let Some(detail) = app.f1_participant_detail.as_ref() else {
        let loading_label = match app.f1_board_focus {
            F1BoardFocus::Drivers => app
                .selected_f1_driver()
                .map(|driver| driver.name.as_str())
                .unwrap_or("selected driver"),
            F1BoardFocus::Constructors => app
                .selected_f1_constructor()
                .map(|constructor| constructor.name.as_str())
                .unwrap_or("selected constructor"),
            F1BoardFocus::Results => "selected result",
        };
        frame.render_widget(
            Paragraph::new(vec![
                Line::from(Span::styled(
                    format!("Loading season detail for {loading_label}..."),
                    Style::default()
                        .fg(Color::White)
                        .add_modifier(Modifier::BOLD),
                )),
                Line::from(Span::styled(
                    loading_bar(app.animation_tick, inner.width as usize),
                    Style::default().fg(Color::LightCyan),
                )),
                Line::from(Span::styled(
                    "This pane stacks on top of the F1 board. Press `Esc` to drop back one level.",
                    Style::default().fg(Color::Gray),
                )),
            ])
            .alignment(Alignment::Center)
            .wrap(Wrap { trim: true }),
            inner,
        );
        return;
    };

    let sections = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(4),
            Constraint::Min(10),
            Constraint::Length(2),
        ])
        .split(inner);

    let mut header_lines = vec![Line::from(Span::styled(
        detail.name.as_str(),
        Style::default()
            .fg(Color::White)
            .add_modifier(Modifier::BOLD),
    ))];
    if !detail.subtitle.is_empty() {
        header_lines.push(Line::from(vec![
            Span::styled("Team ", Style::default().fg(Color::Gray)),
            Span::raw(detail.subtitle.as_str()),
        ]));
    }
    header_lines.push(Line::from(vec![
        Span::styled("Season points ", Style::default().fg(Color::Gray)),
        Span::styled(
            detail.points.to_string(),
            Style::default()
                .fg(Color::LightGreen)
                .add_modifier(Modifier::BOLD),
        ),
    ]));
    header_lines.push(Line::from(Span::styled(
        match detail.kind {
            F1ParticipantKind::Driver => {
                "Race-by-race positions cover qualifying, sprint where present, grid, race finish and weekend points."
            }
            F1ParticipantKind::Constructor => {
                "Each completed race shows both drivers with qualifying, sprint where present, grid, race finish and weekend points."
            }
        },
        Style::default().fg(Color::DarkGray),
    )));
    frame.render_widget(
        Paragraph::new(header_lines).wrap(Wrap { trim: true }),
        sections[0],
    );

    frame.render_widget(
        Paragraph::new(f1_participant_detail_lines(detail))
            .wrap(Wrap { trim: false })
            .scroll((app.f1_participant_detail_scroll as u16, 0)),
        sections[1],
    );

    frame.render_widget(
        Paragraph::new(Line::from(Span::styled(
            "Scroll: `j` / `k`    Back one pane: `b` / `Esc`",
            Style::default().fg(Color::DarkGray),
        ))),
        sections[2],
    );
}

fn render_team_season_box(
    frame: &mut Frame<'_>,
    detail: &TeamDetail,
    area: Rect,
    scroll: usize,
    selected: usize,
) {
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .title(" Season Results And Fixtures ")
        .border_style(Style::default().fg(Color::Rgb(58, 84, 110)));
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let table_width = team_season_table_width(inner.width as usize) as u16;
    let table_area = Rect {
        x: inner.x,
        y: inner.y,
        width: inner.width.min(table_width),
        height: inner.height,
    };

    let sections = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(1), Constraint::Min(1)])
        .split(table_area);

    let widths = team_season_column_widths(sections[1].width as usize);
    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(
                pad_column("Date", widths.0),
                Style::default()
                    .fg(Color::Rgb(136, 180, 222))
                    .add_modifier(Modifier::BOLD),
            ),
            Span::raw("  "),
            Span::styled(
                pad_column("Club", widths.1),
                Style::default()
                    .fg(Color::Rgb(136, 180, 222))
                    .add_modifier(Modifier::BOLD),
            ),
            Span::raw("  "),
            Span::styled(
                pad_column("Competition", widths.2),
                Style::default()
                    .fg(Color::Rgb(136, 180, 222))
                    .add_modifier(Modifier::BOLD),
            ),
            Span::raw("  "),
            Span::styled(
                pad_column("Result/Time", widths.3),
                Style::default()
                    .fg(Color::Rgb(136, 180, 222))
                    .add_modifier(Modifier::BOLD),
            ),
        ])),
        sections[0],
    );

    let visible = sections[1].height as usize;
    let lines: Vec<ListItem> = detail
        .season_matches
        .iter()
        .enumerate()
        .skip(scroll)
        .take(visible.max(1))
        .map(|(index, item)| {
            let is_selected = index == selected;
            let competition_color = if item.is_non_league {
                Color::Yellow
            } else {
                Color::DarkGray
            };
            let marker = if item.result.is_empty() {
                item.status.as_str()
            } else {
                item.result.as_str()
            };
            let marker_color = match item.result.as_str() {
                "W" => Color::LightGreen,
                "D" => Color::Yellow,
                "L" => Color::LightRed,
                _ => Color::Gray,
            };
            let row_style = if is_selected {
                Style::default()
                    .fg(Color::Black)
                    .bg(Color::Rgb(114, 224, 219))
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default()
            };
            let spans = vec![
                Span::styled(
                    pad_column(item.when.as_str(), widths.0),
                    if is_selected {
                        row_style
                    } else {
                        Style::default().fg(Color::DarkGray)
                    },
                ),
                Span::styled(
                    "  ",
                    if is_selected {
                        row_style
                    } else {
                        Style::default()
                    },
                ),
                Span::styled(
                    pad_column(item.summary.as_str(), widths.1),
                    if is_selected {
                        row_style
                    } else {
                        Style::default().fg(Color::White)
                    },
                ),
                Span::styled(
                    "  ",
                    if is_selected {
                        row_style
                    } else {
                        Style::default()
                    },
                ),
                Span::styled(
                    pad_column(item.competition.as_str(), widths.2),
                    if is_selected {
                        row_style
                    } else {
                        Style::default().fg(competition_color)
                    },
                ),
                Span::styled(
                    "  ",
                    if is_selected {
                        row_style
                    } else {
                        Style::default()
                    },
                ),
                Span::styled(
                    pad_column(marker, widths.3),
                    if is_selected {
                        row_style
                    } else {
                        Style::default().fg(marker_color)
                    },
                ),
            ];
            let style = if is_selected {
                Style::default().bg(Color::Rgb(114, 224, 219))
            } else {
                Style::default()
            };
            ListItem::new(Line::from(spans)).style(style)
        })
        .collect();

    frame.render_widget(List::new(lines), sections[1]);
}

fn team_season_column_widths(total_width: usize) -> (usize, usize, usize, usize) {
    let spacing = 6;
    let usable = total_width.min(86).saturating_sub(spacing).max(16);
    let date_width = 12.min(usable);
    let marker_width = 11.min(usable.saturating_sub(date_width).max(6));
    let competition_width = 18.min(usable.saturating_sub(date_width + marker_width).max(10));
    let summary_width = usable.saturating_sub(date_width + marker_width + competition_width);

    (
        date_width,
        summary_width.max(8),
        competition_width,
        marker_width,
    )
}

fn team_season_table_width(total_width: usize) -> usize {
    total_width.min(86)
}

fn pad_column(value: &str, width: usize) -> String {
    format!("{:<width$}", trim_label(value, width), width = width)
}

fn match_event_lines(detail: &MatchDetail, fallback_scorers: Option<&str>) -> Vec<Line<'static>> {
    let mut lines = Vec::new();

    if !detail.scorers.is_empty() {
        lines.push(Line::from(Span::styled(
            "Scorers",
            Style::default()
                .fg(Color::LightGreen)
                .add_modifier(Modifier::BOLD),
        )));
        for item in &detail.scorers {
            lines.push(Line::from(Span::raw(format!("• {item}"))));
        }
        lines.push(Line::from(Span::raw("")));
    } else if let Some(fallback) = fallback_scorers {
        lines.push(Line::from(Span::styled(
            "Scorers",
            Style::default()
                .fg(Color::LightGreen)
                .add_modifier(Modifier::BOLD),
        )));
        lines.push(Line::from(Span::raw(format!("• {fallback}"))));
        lines.push(Line::from(Span::raw("")));
    }

    if !detail.bookings.is_empty() {
        lines.push(Line::from(Span::styled(
            "Bookings",
            Style::default()
                .fg(Color::Yellow)
                .add_modifier(Modifier::BOLD),
        )));
        for item in &detail.bookings {
            lines.push(Line::from(Span::raw(format!("• {item}"))));
        }
        lines.push(Line::from(Span::raw("")));
    }

    if !detail.dismissals.is_empty() {
        lines.push(Line::from(Span::styled(
            "Sending Offs",
            Style::default()
                .fg(Color::LightRed)
                .add_modifier(Modifier::BOLD),
        )));
        for item in &detail.dismissals {
            lines.push(Line::from(Span::raw(format!("• {item}"))));
        }
        lines.push(Line::from(Span::raw("")));
    }

    if !detail.notes.is_empty() {
        lines.push(Line::from(Span::styled(
            "Other Match Events",
            Style::default()
                .fg(Color::Rgb(136, 180, 222))
                .add_modifier(Modifier::BOLD),
        )));
        for item in &detail.notes {
            lines.push(Line::from(Span::raw(format!("• {item}"))));
        }
    }

    if lines.is_empty() {
        lines.push(Line::from(Span::styled(
            "No detailed match events are available yet for this fixture.",
            Style::default().fg(Color::Gray),
        )));
    }

    lines
}

fn match_lineup_lines(
    team_name: &str,
    manager: &str,
    starters: &[String],
    substitutes: &[String],
) -> Vec<Line<'static>> {
    let mut lines = Vec::new();
    if team_name.is_empty() || (starters.is_empty() && substitutes.is_empty() && manager.is_empty())
    {
        return lines;
    }

    lines.push(Line::from(Span::styled(
        team_name.to_string(),
        Style::default()
            .fg(Color::Rgb(136, 180, 222))
            .add_modifier(Modifier::BOLD),
    )));
    if !manager.is_empty() {
        lines.push(Line::from(Span::styled(
            format!("Manager: {manager}"),
            Style::default().fg(Color::Gray),
        )));
    }
    if !starters.is_empty() {
        lines.push(Line::from(Span::styled(
            "Starting XI",
            Style::default()
                .fg(Color::White)
                .add_modifier(Modifier::BOLD),
        )));
        for item in starters {
            lines.push(Line::from(Span::raw(format!("• {item}"))));
        }
    }
    if !substitutes.is_empty() {
        lines.push(Line::from(Span::styled(
            "Substitutes",
            Style::default()
                .fg(Color::Gray)
                .add_modifier(Modifier::BOLD),
        )));
        for item in substitutes {
            lines.push(Line::from(Span::raw(format!("• {item}"))));
        }
    }
    lines
}

fn f1_driver_column_widths(total_width: usize) -> (usize, usize, usize, usize) {
    let usable = total_width.saturating_sub(3).max(18);
    let position_width = 2;
    let points_width = 3;
    let team_width = 14.min(usable.saturating_sub(position_width + points_width + 10));
    let driver_width = usable.saturating_sub(position_width + points_width + team_width);
    (
        position_width,
        driver_width.max(8),
        team_width.max(8),
        points_width,
    )
}

fn f1_driver_table_width(total_width: usize) -> usize {
    total_width.min(44)
}

fn f1_constructor_column_widths(total_width: usize) -> (usize, usize, usize) {
    let usable = total_width.saturating_sub(2).max(12);
    let position_width = 2;
    let points_width = 3;
    let name_width = usable.saturating_sub(position_width + points_width);
    (position_width, name_width.max(8), points_width)
}

fn f1_results_list_width(total_width: usize) -> usize {
    total_width.min(68)
}

fn f1_upcoming_column_widths(total_width: usize) -> (usize, usize, usize) {
    let usable = total_width.saturating_sub(2).max(18);
    let round_width = 4;
    let time_width = 20.min(usable.saturating_sub(round_width + 8).max(10));
    let race_width = usable.saturating_sub(round_width + time_width + 2);
    (round_width, race_width.max(10), time_width)
}

fn f1_participant_detail_lines(detail: &F1ParticipantDetail) -> Vec<Line<'static>> {
    match detail.kind {
        F1ParticipantKind::Driver => {
            let mut lines = vec![Line::from(Span::styled(
                format!(
                    "{} {} {} {} {} {} {}",
                    pad_column("Rnd", 3),
                    pad_column("Race", 24),
                    pad_column("Qual", 5),
                    pad_column("Sprint", 6),
                    pad_column("Grid", 4),
                    pad_column("Race", 5),
                    pad_column("Pts", 4),
                ),
                Style::default().fg(Color::DarkGray),
            ))];
            for row in &detail.driver_weekends {
                lines.push(Line::from(Span::raw(format!(
                    "{} {} {} {} {} {} {}",
                    pad_column(&row.round.to_string(), 3),
                    pad_column(&row.race_name, 24),
                    pad_column(blank_if_empty(&row.qualifying), 5),
                    pad_column(blank_if_empty(&row.sprint), 6),
                    pad_column(blank_if_empty(&row.grid), 4),
                    pad_column(blank_if_empty(&row.finish), 5),
                    format!("{:>4}", row.points),
                ))));
            }
            lines
        }
        F1ParticipantKind::Constructor => {
            let mut lines = Vec::new();
            let mut index = 0usize;
            while index < detail.constructor_weekends.len() {
                let round = detail.constructor_weekends[index].round;
                let race_name = detail.constructor_weekends[index].race_name.clone();
                let mut total_points = 0u32;
                let start = index;
                while index < detail.constructor_weekends.len()
                    && detail.constructor_weekends[index].round == round
                    && detail.constructor_weekends[index].race_name == race_name
                {
                    total_points += detail.constructor_weekends[index].points;
                    index += 1;
                }
                lines.push(Line::from(vec![
                    Span::styled(
                        format!("R{:02} ", round),
                        Style::default().fg(Color::DarkGray),
                    ),
                    Span::styled(
                        race_name.clone(),
                        Style::default()
                            .fg(Color::White)
                            .add_modifier(Modifier::BOLD),
                    ),
                    Span::raw("  "),
                    Span::styled(
                        format!("Weekend points {total_points}"),
                        Style::default().fg(Color::LightGreen),
                    ),
                ]));
                lines.push(Line::from(Span::styled(
                    format!(
                        "{} {} {} {} {} {}",
                        pad_column("Driver", 22),
                        pad_column("Qual", 5),
                        pad_column("Sprint", 6),
                        pad_column("Grid", 4),
                        pad_column("Race", 5),
                        pad_column("Pts", 4),
                    ),
                    Style::default().fg(Color::DarkGray),
                )));
                for row in &detail.constructor_weekends[start..index] {
                    lines.push(Line::from(Span::raw(format!(
                        "{} {} {} {} {} {}",
                        pad_column(&row.driver, 22),
                        pad_column(blank_if_empty(&row.qualifying), 5),
                        pad_column(blank_if_empty(&row.sprint), 6),
                        pad_column(blank_if_empty(&row.grid), 4),
                        pad_column(blank_if_empty(&row.finish), 5),
                        format!("{:>4}", row.points),
                    ))));
                }
                lines.push(Line::from(Span::raw("")));
            }
            lines
        }
    }
}

fn f1_race_detail_max_lines(detail: &F1RaceDetail) -> usize {
    [
        f1_qualifying_lines("Qualifying", &detail.qualifying_results).len(),
        f1_sprint_qualifying_lines("Sprint Qualifying", &detail.sprint_qualifying_results).len(),
        f1_classification_lines("Sprint Race", &detail.sprint_results, None).len(),
        f1_classification_lines(
            "Race Result",
            &detail.race_results,
            (!detail.fastest_lap_driver.is_empty() && !detail.fastest_lap_time.is_empty())
                .then_some((
                    detail.fastest_lap_driver.as_str(),
                    detail.fastest_lap_time.as_str(),
                )),
        )
        .len(),
    ]
    .into_iter()
    .max()
    .unwrap_or(0)
}

fn render_f1_session_box(
    frame: &mut Frame<'_>,
    title: &str,
    lines: Vec<Line<'static>>,
    area: Rect,
    _accent: Color,
    scroll: usize,
) {
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .title(title)
        .border_style(Style::default().fg(Color::Rgb(58, 84, 110)));
    let inner = block.inner(area);
    frame.render_widget(block, area);

    if lines.is_empty() {
        frame.render_widget(
            Paragraph::new(Line::from(Span::styled(
                "No session data for this part of the weekend.",
                Style::default().fg(Color::Gray),
            )))
            .alignment(Alignment::Center)
            .wrap(Wrap { trim: true }),
            inner,
        );
        return;
    }

    frame.render_widget(
        Paragraph::new(lines)
            .wrap(Wrap { trim: false })
            .scroll((scroll as u16, 0)),
        inner,
    );
}

fn f1_qualifying_lines(
    title: &str,
    rows: &[data_sources::F1QualifyingEntry],
) -> Vec<Line<'static>> {
    if rows.is_empty() {
        return Vec::new();
    }

    let mut lines = Vec::new();
    lines.push(Line::from(Span::styled(
        title.to_string(),
        Style::default()
            .fg(Color::LightCyan)
            .add_modifier(Modifier::BOLD),
    )));
    lines.push(Line::from(Span::styled(
        format!(
            "{} {} {} {} {} {}",
            pad_column("#", 3),
            pad_column("Driver", 18),
            pad_column("Team", 14),
            pad_column("Q1", 10),
            pad_column("Q2", 10),
            pad_column("Q3", 10),
        ),
        Style::default().fg(Color::DarkGray),
    )));
    for row in rows {
        lines.push(Line::from(Span::raw(format!(
            "{} {} {} {} {} {}",
            pad_column(&row.position.to_string(), 3),
            pad_column(&row.driver, 18),
            pad_column(&row.constructor, 14),
            pad_column(blank_if_empty(&row.q1), 10),
            pad_column(blank_if_empty(&row.q2), 10),
            pad_column(blank_if_empty(&row.q3), 10),
        ))));
    }
    lines
}

fn f1_sprint_qualifying_lines(
    title: &str,
    rows: &[data_sources::F1SprintQualifyingEntry],
) -> Vec<Line<'static>> {
    if rows.is_empty() {
        return Vec::new();
    }

    let mut lines = Vec::new();
    lines.push(Line::from(Span::styled(
        title.to_string(),
        Style::default()
            .fg(Color::Yellow)
            .add_modifier(Modifier::BOLD),
    )));
    lines.push(Line::from(Span::styled(
        format!(
            "{} {} {} {}",
            pad_column("#", 3),
            pad_column("Driver", 24),
            pad_column("Team", 18),
            pad_column("Grid", 4),
        ),
        Style::default().fg(Color::DarkGray),
    )));
    for row in rows {
        lines.push(Line::from(Span::raw(format!(
            "{} {} {} {}",
            pad_column(&row.position.to_string(), 3),
            pad_column(&row.driver, 24),
            pad_column(&row.constructor, 18),
            pad_column(blank_if_empty(&row.grid), 4),
        ))));
    }
    lines
}

fn f1_classification_lines(
    title: &str,
    rows: &[data_sources::F1ClassificationEntry],
    fastest_lap: Option<(&str, &str)>,
) -> Vec<Line<'static>> {
    if rows.is_empty() {
        return Vec::new();
    }

    let mut lines = Vec::new();
    lines.push(Line::from(Span::styled(
        title.to_string(),
        Style::default()
            .fg(Color::LightGreen)
            .add_modifier(Modifier::BOLD),
    )));
    lines.push(Line::from(Span::styled(
        format!(
            "{} {} {} {} {} {} {}",
            pad_column("#", 3),
            pad_column("Driver", 18),
            pad_column("Team", 14),
            pad_column("Grid", 4),
            pad_column("Laps", 4),
            pad_column("Finish", 12),
            pad_column("Pts", 4),
        ),
        Style::default().fg(Color::DarkGray),
    )));
    for row in rows {
        let base = format!(
            "{} {} {} {} {} {} {}",
            pad_column(&row.position.to_string(), 3),
            pad_column(&row.driver, 18),
            pad_column(&row.constructor, 14),
            pad_column(blank_if_empty(&row.grid), 4),
            pad_column(blank_if_empty(&row.laps), 4),
            pad_column(blank_if_empty(&row.finish), 12),
            pad_column(blank_if_empty(&row.points), 4),
        );
        if let Some((driver, lap_time)) = fastest_lap
            && row.driver == driver
        {
            lines.push(Line::from(vec![
                Span::styled(
                    base,
                    Style::default()
                        .fg(Color::Yellow)
                        .add_modifier(Modifier::BOLD),
                ),
                Span::styled(
                    format!("  FL {lap_time}"),
                    Style::default()
                        .fg(Color::Yellow)
                        .add_modifier(Modifier::BOLD),
                ),
            ]));
        } else {
            lines.push(Line::from(Span::raw(base)));
        }
    }
    lines
}

fn blank_if_empty(value: &str) -> &str {
    if value.is_empty() { "-" } else { value }
}

fn render_footer(frame: &mut Frame<'_>, app: &App, area: Rect) {
    let updated = app
        .dashboard
        .updated_at
        .as_deref()
        .unwrap_or("waiting for first successful refresh");
    let line = Paragraph::new(vec![
        Line::from(vec![
            Span::styled("Focus ", Style::default().fg(Color::DarkGray)),
            Span::styled(app.focus.label(), Style::default().fg(Color::LightCyan)),
            Span::raw("   "),
            Span::styled("Updated ", Style::default().fg(Color::DarkGray)),
            Span::styled(updated, Style::default().fg(Color::White)),
            Span::raw("   "),
            Span::styled("Keys ", Style::default().fg(Color::DarkGray)),
            Span::raw(
                "Tab/h/l panes  j/k lists  [/] markets-or-league  Enter detail  r refresh all  q quit",
            ),
        ]),
        Line::from(Span::styled(
            app.status.as_str(),
            Style::default().fg(Color::Gray),
        )),
    ])
    .block(
        Block::default()
            .borders(Borders::TOP)
            .border_style(Style::default().fg(Color::Rgb(40, 52, 69))),
    )
    .wrap(Wrap { trim: true });
    frame.render_widget(line, area);
}

fn panel_block(title: &str, focused: bool) -> Block<'_> {
    let border_style = if focused {
        Style::default()
            .fg(Color::LightCyan)
            .add_modifier(Modifier::BOLD)
    } else {
        Style::default().fg(Color::Rgb(58, 84, 110))
    };

    Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .title(format!(" {} ", title))
        .title_style(Style::default().fg(Color::White))
        .style(Style::default().bg(Color::Rgb(9, 12, 18)))
        .border_style(border_style)
}

fn overlay_block(title: &str) -> Block<'_> {
    Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .style(Style::default().bg(Color::Rgb(9, 12, 18)))
        .border_style(Style::default().fg(Color::LightCyan))
        .title(title)
        .title_style(
            Style::default()
                .fg(Color::White)
                .add_modifier(Modifier::BOLD),
        )
}

fn render_match_item(item: &MatchSummary) -> ListItem<'_> {
    ListItem::new(Line::from(vec![
        Span::styled(
            format!("{:<7}", item.status),
            Style::default().fg(Color::Rgb(255, 168, 77)),
        ),
        Span::styled(
            format!("{} ", item.when),
            Style::default().fg(Color::DarkGray),
        ),
        Span::raw(item.summary.as_str()),
    ]))
}

fn render_cricket_text(cricket: &CricketStatus) -> Vec<Line<'_>> {
    vec![
        Line::from(Span::styled(
            cricket.status.as_str(),
            Style::default()
                .fg(Color::LightGreen)
                .add_modifier(Modifier::BOLD),
        )),
        Line::from(Span::raw(cricket.summary.as_str())),
        Line::from(Span::styled(
            cricket.detail.as_str(),
            Style::default().fg(Color::Gray),
        )),
    ]
}

fn loading_status(tick: usize) -> &'static str {
    match tick % 4 {
        0 => "Loading",
        1 => "Loading.",
        2 => "Loading..",
        _ => "Loading...",
    }
}

fn loading_bar(tick: usize, width: usize) -> String {
    let usable = width.saturating_sub(8).clamp(8, 24);
    let filled = (tick % (usable + 1)).min(usable);
    let mut bar = String::from("[");
    for index in 0..usable {
        if index < filled {
            bar.push('=');
        } else {
            bar.push('·');
        }
    }
    bar.push(']');
    bar
}

fn densify_track(track: &[(f64, f64)]) -> Vec<(f64, f64)> {
    if track.len() < 2 {
        return track.to_vec();
    }

    let mut dense = Vec::with_capacity(track.len() * 6);
    for segment in track.windows(2) {
        let [start, end] = segment else {
            continue;
        };
        let mut delta_lon = end.0 - start.0;
        if delta_lon > 180.0 {
            delta_lon -= 360.0;
        } else if delta_lon < -180.0 {
            delta_lon += 360.0;
        }
        let delta_lat = end.1 - start.1;
        let steps = ((delta_lon.abs().max(delta_lat.abs()) / 0.35).ceil() as usize).clamp(1, 64);
        for step in 0..steps {
            let fraction = step as f64 / steps as f64;
            dense.push((
                wrap_longitude(start.0 + delta_lon * fraction),
                (start.1 + delta_lat * fraction).clamp(-89.5, 89.5),
            ));
        }
    }

    if let Some(last) = track.last() {
        dense.push((wrap_longitude(last.0), last.1.clamp(-89.5, 89.5)));
    }
    dense
}

fn shortest_longitude_delta(start: f64, end: f64) -> f64 {
    let mut delta = end - start;
    if delta > 180.0 {
        delta -= 360.0;
    } else if delta < -180.0 {
        delta += 360.0;
    }
    delta
}

fn orbit_segments(track: &[(f64, f64)]) -> Vec<((f64, f64), (f64, f64))> {
    let mut segments = Vec::new();
    let boundary_inset = 179.4;
    let edge_stub = 0.45;
    for pair in track.windows(2) {
        let [start, end] = pair else {
            continue;
        };
        let start_lon = wrap_longitude(start.0);
        let start_lat = start.1.clamp(-89.5, 89.5);
        let end_lat = end.1.clamp(-89.5, 89.5);
        let delta_lon = shortest_longitude_delta(start_lon, end.0);
        let end_unwrapped = start_lon + delta_lon;

        if delta_lon.abs() < f64::EPSILON {
            segments.push(((start_lon, start_lat), (start_lon, end_lat)));
            continue;
        }

        if end_unwrapped > 180.0 {
            let boundary_lon = boundary_inset;
            let fraction = ((boundary_lon - start_lon) / delta_lon).clamp(0.0, 1.0);
            let boundary_lat = start_lat + (end_lat - start_lat) * fraction;
            segments.push(((start_lon, start_lat), (boundary_lon, boundary_lat)));
            segments.push((
                (boundary_lon, boundary_lat),
                (180.0 - edge_stub, boundary_lat),
            ));
            segments.push((
                (-180.0 + edge_stub, boundary_lat),
                (-boundary_inset, boundary_lat),
            ));
            segments.push((
                (-boundary_inset, boundary_lat),
                (wrap_longitude(end_unwrapped), end_lat),
            ));
        } else if end_unwrapped < -180.0 {
            let boundary_lon = -boundary_inset;
            let fraction = ((boundary_lon - start_lon) / delta_lon).clamp(0.0, 1.0);
            let boundary_lat = start_lat + (end_lat - start_lat) * fraction;
            segments.push(((start_lon, start_lat), (boundary_lon, boundary_lat)));
            segments.push((
                (boundary_lon, boundary_lat),
                (-180.0 + edge_stub, boundary_lat),
            ));
            segments.push((
                (180.0 - edge_stub, boundary_lat),
                (boundary_inset, boundary_lat),
            ));
            segments.push((
                (boundary_inset, boundary_lat),
                (wrap_longitude(end_unwrapped), end_lat),
            ));
        } else {
            segments.push(((start_lon, start_lat), (end_unwrapped, end_lat)));
        }
    }
    segments
}

fn orbit_display_points(segments: &[((f64, f64), (f64, f64))]) -> Vec<(f64, f64)> {
    let mut points = Vec::with_capacity(segments.len() * 8);
    for (start, end) in segments {
        let delta_lon = end.0 - start.0;
        let delta_lat = end.1 - start.1;
        let steps = ((delta_lon.abs().max(delta_lat.abs()) / 0.25).ceil() as usize).clamp(1, 96);
        for step in 0..=steps {
            let fraction = step as f64 / steps as f64;
            points.push((
                wrap_longitude(start.0 + delta_lon * fraction),
                (start.1 + delta_lat * fraction).clamp(-89.5, 89.5),
            ));
        }
    }
    points
}

fn iss_moving_east(track: &[(f64, f64)]) -> bool {
    let center = track.len() / 2;
    let Some(current) = track.get(center) else {
        return true;
    };
    let Some(next) = track.get(center.saturating_add(1)) else {
        return true;
    };
    let delta = shortest_longitude_delta(current.0, next.0);
    delta >= 0.0
}

fn wrap_longitude(longitude: f64) -> f64 {
    let mut value = longitude;
    while value > 180.0 {
        value -= 360.0;
    }
    while value < -180.0 {
        value += 360.0;
    }
    value
}

fn centered_rect(percent_x: u16, percent_y: u16, rect: Rect) -> Rect {
    let vertical = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Percentage((100 - percent_y) / 2),
            Constraint::Percentage(percent_y),
            Constraint::Percentage((100 - percent_y) / 2),
        ])
        .split(rect);
    let horizontal = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage((100 - percent_x) / 2),
            Constraint::Percentage(percent_x),
            Constraint::Percentage((100 - percent_x) / 2),
        ])
        .split(vertical[1]);
    horizontal[1]
}

fn trim_label(value: &str, max_width: usize) -> String {
    if value.chars().count() <= max_width {
        return value.to_string();
    }
    let mut shortened = String::new();
    for ch in value.chars().take(max_width.saturating_sub(1)) {
        shortened.push(ch);
    }
    shortened.push('…');
    shortened
}
