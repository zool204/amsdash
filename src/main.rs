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
};
use ratatui::{Frame, Terminal};

mod data_sources;

use data_sources::{
    ArticleDetail, BusinessHeadline, CricketStatus, DashboardData, F1Data, IsaRate, MatchSummary,
    MortgageDeal, StockCard, TeamDetail, fetch_article_detail, fetch_dashboard, fetch_team_detail,
};

const REFRESH_INTERVAL: Duration = Duration::from_secs(120);
const ISS_INCLINATION_DEG: f64 = 51.6;
const ISS_GROUND_TRACK_STEP_DEG: f64 = 12.0;
const TICK_RATE: Duration = Duration::from_millis(120);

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
    NewsDetail,
    EconomyDetail,
    F1Detail,
}

enum WorkerMessage {
    Dashboard(Result<DashboardData, String>),
    TeamDetail(Result<TeamDetail, String>),
    ArticleDetail(Result<ArticleDetail, String>),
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
            Self::Auto => Self::PremierLeague,
            Self::PremierLeague => Self::Championship,
            Self::Championship => Self::LeagueOne,
            Self::LeagueOne => Self::LeagueTwo,
            Self::LeagueTwo => Self::ScottishPremiership,
            Self::ScottishPremiership => Self::Auto,
        }
    }

    fn previous(self) -> Self {
        match self {
            Self::Auto => Self::ScottishPremiership,
            Self::PremierLeague => Self::Auto,
            Self::Championship => Self::PremierLeague,
            Self::LeagueOne => Self::Championship,
            Self::LeagueTwo => Self::LeagueOne,
            Self::ScottishPremiership => Self::LeagueTwo,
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
    economy_detail_scroll: usize,
    team_detail: Option<TeamDetail>,
    team_detail_selected: usize,
    team_detail_scroll: usize,
    article_detail: Option<ArticleDetail>,
    tx: Sender<WorkerMessage>,
    rx: Receiver<WorkerMessage>,
    refresh_in_flight: bool,
    team_detail_in_flight: bool,
    article_in_flight: bool,
    last_refresh_started: Option<Instant>,
    animation_tick: usize,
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
            football_league: FootballLeague::Auto,
            selected_team: 0,
            selected_news: 0,
            selected_space_news: 0,
            selected_economy: 0,
            economy_detail_scroll: 0,
            team_detail: None,
            team_detail_selected: 0,
            team_detail_scroll: 0,
            article_detail: None,
            tx,
            rx,
            refresh_in_flight: false,
            team_detail_in_flight: false,
            article_in_flight: false,
            last_refresh_started: None,
            animation_tick: 0,
            status: "Booting dashboard...".to_string(),
        }
    }

    fn spawn_dashboard_refresh(&mut self) {
        if self.refresh_in_flight {
            return;
        }

        self.refresh_in_flight = true;
        self.last_refresh_started = Some(Instant::now());
        self.status =
            "Refreshing markets, BBC headlines, live sport, ISS telemetry and UK economy feeds..."
                .to_string();
        let tx = self.tx.clone();
        let range_code = self.market_range.code().to_string();
        let league_code = self.football_league.code().to_string();
        thread::spawn(move || {
            let result = fetch_dashboard(&range_code, &league_code);
            let _ = tx.send(WorkerMessage::Dashboard(result));
        });
    }

    fn spawn_team_detail(&mut self) {
        let Some(team) = self.dashboard.table.get(self.selected_team).cloned() else {
            return;
        };
        if self.team_detail_in_flight || team.team_slug.is_empty() {
            return;
        }

        self.view = View::TeamDetail;
        self.team_detail = None;
        self.team_detail_selected = 0;
        self.team_detail_scroll = 0;
        self.team_detail_in_flight = true;
        self.status = format!("Loading {} form guide and fixtures...", team.team);
        let tx = self.tx.clone();
        thread::spawn(move || {
            let result = fetch_team_detail(&team.team_slug, &team.team);
            let _ = tx.send(WorkerMessage::TeamDetail(result));
        });
    }

    fn spawn_article_detail_from(&mut self, link: String, title: String) {
        if self.article_in_flight || link.is_empty() {
            return;
        }

        self.view = View::NewsDetail;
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

    fn handle_worker_messages(&mut self) {
        while let Ok(message) = self.rx.try_recv() {
            match message {
                WorkerMessage::Dashboard(result) => {
                    self.refresh_in_flight = false;
                    match result {
                        Ok(data) => {
                            self.dashboard = data;
                            if self.selected_team >= self.dashboard.table.len() {
                                self.selected_team = self.dashboard.table.len().saturating_sub(1);
                            }
                            if self.selected_news >= self.dashboard.headlines.len() {
                                self.selected_news =
                                    self.dashboard.headlines.len().saturating_sub(1);
                            }
                            if self.selected_space_news >= self.dashboard.space.headlines.len() {
                                self.selected_space_news =
                                    self.dashboard.space.headlines.len().saturating_sub(1);
                            }
                            let economy_items = self.economy_items();
                            if self.selected_economy >= economy_items.len() {
                                self.selected_economy = economy_items.len().saturating_sub(1);
                            }
                            let snapshot = self
                                .dashboard
                                .football_snapshot
                                .clone()
                                .unwrap_or_else(|| "today".to_string());
                            self.status = format!(
                                "Live data updated for {}. `Enter` drills into news, teams and F1.",
                                snapshot
                            );
                        }
                        Err(error) => {
                            self.status = format!("Refresh failed: {error}");
                        }
                    }
                }
                WorkerMessage::TeamDetail(result) => {
                    self.team_detail_in_flight = false;
                    match result {
                        Ok(detail) => {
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
                            self.status =
                                format!("{} loaded. Press `b` or `Esc` to return.", detail.team);
                        }
                        Err(error) => {
                            self.view = View::Dashboard;
                            self.status = format!("Team detail failed: {error}");
                        }
                    }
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
            self.spawn_dashboard_refresh();
        }
    }

    fn move_focus_next(&mut self) {
        self.focus = self.focus.next();
    }

    fn move_focus_previous(&mut self) {
        self.focus = self.focus.previous();
    }

    fn move_team_selection(&mut self, delta: isize) {
        if self.dashboard.table.is_empty() {
            return;
        }
        let len = self.dashboard.table.len() as isize;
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
        self.spawn_dashboard_refresh();
    }

    fn cycle_football_league(&mut self, delta: isize) {
        self.football_league = if delta >= 0 {
            self.football_league.next()
        } else {
            self.football_league.previous()
        };
        self.selected_team = 0;
        self.spawn_dashboard_refresh();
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

    fn selected_team_name(&self) -> &str {
        self.dashboard
            .table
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
            Pane::Space => self.spawn_article_detail(),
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
    app.spawn_dashboard_refresh();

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

            match app.view {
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
                    KeyCode::Char('r') => app.spawn_dashboard_refresh(),
                    KeyCode::Char('[') if app.focus == Pane::Stocks => app.cycle_market_range(-1),
                    KeyCode::Char(']') if app.focus == Pane::Stocks => app.cycle_market_range(1),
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
                    KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => break,
                    _ => {}
                },
                View::TeamDetail | View::NewsDetail | View::EconomyDetail | View::F1Detail => {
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
                            if matches!(app.view, View::EconomyDetail) =>
                        {
                            app.move_economy_selection(1);
                        }
                        KeyCode::Char('k') | KeyCode::Up
                            if matches!(app.view, View::EconomyDetail) =>
                        {
                            app.move_economy_selection(-1);
                        }
                        KeyCode::Enter if matches!(app.view, View::NewsDetail) => {
                            app.open_article_in_browser();
                        }
                        KeyCode::Enter if matches!(app.view, View::EconomyDetail) => {
                            app.open_selected_economy_item();
                        }
                        KeyCode::Esc | KeyCode::Backspace | KeyCode::Char('b') => {
                            app.view = View::Dashboard;
                            app.status = format!(
                                "Back on the main board. News: {}. Team: {}.",
                                app.selected_news_title(),
                                app.selected_team_name()
                            );
                        }
                        KeyCode::Char('r') => {
                            app.view = View::Dashboard;
                            app.spawn_dashboard_refresh();
                        }
                        _ => {}
                    }
                }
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
        View::NewsDetail => render_news_detail_overlay(frame, app, layout[0]),
        View::EconomyDetail => render_economy_detail_overlay(frame, app, layout[0]),
        View::F1Detail => render_f1_detail_overlay(frame, app, layout[0]),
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
            Constraint::Percentage(45),
            Constraint::Percentage(23),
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

fn render_stocks(frame: &mut Frame<'_>, app: &App, area: Rect) {
    let block = panel_block("Markets", app.focus == Pane::Stocks);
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

    for (index, card_area) in cards.iter().enumerate() {
        if let Some(stock) = app.dashboard.stocks.get(index) {
            render_stock_card(frame, stock, *card_area, app.animation_tick);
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

fn render_news(frame: &mut Frame<'_>, app: &App, area: Rect) {
    let block = panel_block("BBC Headlines", app.focus == Pane::News);
    let inner = block.inner(area);
    frame.render_widget(block, area);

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
    let block = panel_block("Space Desk", app.focus == Pane::Space);
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let sections = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(4),
            Constraint::Min(8),
            Constraint::Length(7),
        ])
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
            Span::raw("   "),
            Span::styled("Orbit ", Style::default().fg(Color::DarkGray)),
            Span::raw("90m"),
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
    ])
    .wrap(Wrap { trim: true });
    frame.render_widget(header, sections[0]);

    let map_lines = render_iss_map(space.latitude, space.longitude, sections[1].width as usize);
    frame.render_widget(
        Paragraph::new(map_lines)
            .block(
                Block::default()
                    .borders(Borders::TOP)
                    .border_style(Style::default().fg(Color::Rgb(40, 52, 69)))
                    .title(" ISS Ground Track "),
            )
            .wrap(Wrap { trim: true }),
        sections[1],
    );

    let headline_items: Vec<ListItem> = space
        .headlines
        .iter()
        .enumerate()
        .take(sections[2].height.saturating_sub(1) as usize)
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
                    trim_label(&headline.summary, sections[2].width as usize),
                    Style::default().fg(Color::Gray),
                )),
                Line::from(Span::styled(
                    trim_label(&headline.published, sections[2].width as usize),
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
        sections[2],
    );
}

fn render_table(frame: &mut Frame<'_>, app: &App, area: Rect) {
    let league_label = app.football_league.active_label(&app.dashboard);
    let date_hint = app
        .dashboard
        .football_snapshot
        .as_deref()
        .unwrap_or(league_label.as_str());
    let title = format!("{} Table  |  {}  |  [ / ] league", league_label, date_hint);
    let block = panel_block(&title, app.focus == Pane::Table);
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let header = Row::new(vec!["#", "Club", "P", "W", "D", "L", "GD", "Pts"])
        .style(
            Style::default()
                .fg(Color::Rgb(136, 180, 222))
                .add_modifier(Modifier::BOLD),
        )
        .height(1);

    let rows = app.dashboard.table.iter().enumerate().map(|(index, team)| {
        let style = if index == app.selected_team {
            Style::default()
                .fg(Color::Black)
                .bg(Color::Rgb(114, 224, 219))
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(Color::White)
        };
        Row::new(vec![
            Cell::from(team.rank.to_string()),
            Cell::from(trim_label(&team.team, inner.width as usize / 2)),
            Cell::from(team.played.to_string()),
            Cell::from(team.won.to_string()),
            Cell::from(team.drawn.to_string()),
            Cell::from(team.lost.to_string()),
            Cell::from(team.goal_diff.to_string()),
            Cell::from(team.points.to_string()),
        ])
        .style(style)
        .height(1)
    });

    let table = Table::new(
        rows,
        [
            Constraint::Length(3),
            Constraint::Length(18),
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

    frame.render_widget(table, inner);
}

fn render_scores(frame: &mut Frame<'_>, app: &App, area: Rect) {
    let title = format!(
        "{} Scores  |  [ / ] league",
        app.football_league.active_label(&app.dashboard)
    );
    let block = panel_block(&title, app.focus == Pane::Scores);
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let match_items: Vec<ListItem> = app
        .dashboard
        .matches
        .iter()
        .take(inner.height.saturating_sub(1) as usize)
        .map(render_match_item)
        .collect();
    frame.render_widget(List::new(match_items), inner);
}

fn render_cricket(frame: &mut Frame<'_>, app: &App, area: Rect) {
    let block = panel_block("England Cricket", app.focus == Pane::Cricket);
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let cricket_widget = Paragraph::new(render_cricket_text(&app.dashboard.cricket))
        .alignment(Alignment::Left)
        .wrap(Wrap { trim: true });
    frame.render_widget(cricket_widget, inner);
}

fn render_economy(frame: &mut Frame<'_>, app: &App, area: Rect) {
    let block = panel_block("UK Economy", app.focus == Pane::Economy);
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
    let block = panel_block("Formula 1", app.focus == Pane::F1);
    let inner = block.inner(area);
    frame.render_widget(block, area);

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
        let loading = Paragraph::new("Loading season results and fixtures...")
            .alignment(Alignment::Center)
            .style(Style::default().fg(Color::White));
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
                "Scroll: `j` / `k`    Manual refresh: `r`    Quit: `q`",
                Style::default().fg(Color::DarkGray),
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
    let popup = centered_rect(90, 86, area);
    frame.render_widget(Clear, popup);

    let block = overlay_block(" Formula 1 Board ");
    let inner = block.inner(popup);
    frame.render_widget(block, popup);

    let sections = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),
            Constraint::Percentage(45),
            Constraint::Percentage(55),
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
            "Drivers, constructors, completed race winners and the next races all stay on the main refresh cycle.",
            Style::default().fg(Color::Gray),
        )),
    ]);
    frame.render_widget(header, sections[0]);

    let top = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(58), Constraint::Percentage(42)])
        .split(sections[1]);
    render_f1_driver_table(frame, &app.dashboard.f1, top[0]);
    render_f1_constructor_table(frame, &app.dashboard.f1, top[1]);

    let bottom = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(52), Constraint::Percentage(48)])
        .split(sections[2]);
    render_f1_results_box(frame, &app.dashboard.f1, bottom[0]);
    render_f1_upcoming_box(frame, &app.dashboard.f1, bottom[1]);
}

fn render_f1_driver_table(frame: &mut Frame<'_>, f1: &F1Data, area: Rect) {
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .title(" Drivers ")
        .border_style(Style::default().fg(Color::Rgb(58, 84, 110)));
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let header = Row::new(vec!["#", "Driver", "Team", "Pts"])
        .style(Style::default().fg(Color::Rgb(136, 180, 222)))
        .height(1);
    let rows = f1.driver_standings.iter().take(10).map(|row| {
        Row::new(vec![
            Cell::from(row.position.to_string()),
            Cell::from(row.name.clone()),
            Cell::from(row.team.clone()),
            Cell::from(row.points.to_string()),
        ])
    });
    let table = Table::new(
        rows,
        [
            Constraint::Length(3),
            Constraint::Min(20),
            Constraint::Min(16),
            Constraint::Length(4),
        ],
    )
    .header(header)
    .column_spacing(1);
    frame.render_widget(table, inner);
}

fn render_f1_constructor_table(frame: &mut Frame<'_>, f1: &F1Data, area: Rect) {
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .title(" Constructors ")
        .border_style(Style::default().fg(Color::Rgb(58, 84, 110)));
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let header = Row::new(vec!["#", "Constructor", "Pts"])
        .style(Style::default().fg(Color::Rgb(255, 168, 77)))
        .height(1);
    let rows = f1.constructor_standings.iter().take(8).map(|row| {
        Row::new(vec![
            Cell::from(row.position.to_string()),
            Cell::from(trim_label(&row.name, 18)),
            Cell::from(row.points.to_string()),
        ])
    });
    let table = Table::new(
        rows,
        [
            Constraint::Length(3),
            Constraint::Min(14),
            Constraint::Length(4),
        ],
    )
    .header(header)
    .column_spacing(1);
    frame.render_widget(table, inner);
}

fn render_f1_results_box(frame: &mut Frame<'_>, f1: &F1Data, area: Rect) {
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .title(" Results So Far ")
        .border_style(Style::default().fg(Color::Rgb(58, 84, 110)));
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let mut items = Vec::new();
    for race in &f1.completed_races {
        items.push(ListItem::new(vec![
            Line::from(vec![
                Span::styled(
                    format!("R{} ", race.round),
                    Style::default().fg(Color::DarkGray),
                ),
                Span::styled(
                    race.race_name.as_str(),
                    Style::default()
                        .fg(Color::White)
                        .add_modifier(Modifier::BOLD),
                ),
            ]),
            Line::from(Span::styled(
                format!(
                    "{} | Winner: {} ({})",
                    race.date_gmt, race.winner, race.constructor
                ),
                Style::default().fg(Color::Gray),
            )),
            Line::from(Span::styled(
                race.podium.as_str(),
                Style::default().fg(Color::LightGreen),
            )),
        ]));
    }
    frame.render_widget(List::new(items), inner);
}

fn render_f1_upcoming_box(frame: &mut Frame<'_>, f1: &F1Data, area: Rect) {
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .title(" Upcoming Races ")
        .border_style(Style::default().fg(Color::Rgb(58, 84, 110)));
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let mut items = Vec::new();
    for race in f1.upcoming_races.iter().take(5) {
        items.push(ListItem::new(vec![
            Line::from(vec![
                Span::styled(
                    format!("R{} ", race.round),
                    Style::default().fg(Color::DarkGray),
                ),
                Span::styled(
                    race.race_name.as_str(),
                    Style::default()
                        .fg(Color::White)
                        .add_modifier(Modifier::BOLD),
                ),
            ]),
            Line::from(Span::styled(
                format!("Race: {}", race.race_time_gmt),
                Style::default().fg(Color::LightCyan),
            )),
            Line::from(Span::styled(
                format!("Qualifying: {}", race.qualifying_time_gmt),
                Style::default().fg(Color::Gray),
            )),
        ]));
    }
    frame.render_widget(List::new(items), inner);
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

    let visible = inner.height.saturating_sub(1) as usize;
    let lines: Vec<ListItem> = detail
        .season_matches
        .iter()
        .enumerate()
        .skip(scroll)
        .take(visible.max(1))
        .map(|(index, item)| {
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
            let spans = vec![
                Span::styled(
                    format!("{} ", item.when),
                    Style::default().fg(Color::DarkGray),
                ),
                Span::raw(item.summary.as_str()),
                Span::raw("  "),
                Span::styled(
                    format!("[{}]", item.competition),
                    Style::default().fg(competition_color),
                ),
                Span::raw("  "),
                Span::styled(marker, Style::default().fg(marker_color)),
            ];
            let style = if index == selected {
                Style::default()
                    .fg(Color::Black)
                    .bg(Color::Rgb(114, 224, 219))
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default()
            };
            ListItem::new(Line::from(spans)).style(style)
        })
        .collect();

    frame.render_widget(List::new(lines), inner);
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
                "Tab/h/l panes  j/k lists  [/] markets-or-league  Enter detail  r refresh  q quit",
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

fn render_iss_map(latitude: f64, longitude: f64, width: usize) -> Vec<Line<'static>> {
    let map_width = width.saturating_sub(4).clamp(24, 44);
    let map_height = 7usize;
    let mut grid = vec![vec![' '; map_width]; map_height];

    for (y, row) in grid.iter_mut().enumerate() {
        for (x, cell) in row.iter_mut().enumerate() {
            if y == map_height / 2 {
                *cell = '-';
            } else if x == map_width / 4 || x == map_width / 2 || x == (map_width * 3) / 4 {
                *cell = ':';
            } else {
                *cell = '.';
            }
        }
    }

    let phase = (latitude / ISS_INCLINATION_DEG).clamp(-1.0, 1.0).asin();
    for step in -15..=15 {
        let lon = wrap_longitude(longitude + step as f64 * ISS_GROUND_TRACK_STEP_DEG);
        let lat = ISS_INCLINATION_DEG
            * (phase + (step as f64 * ISS_GROUND_TRACK_STEP_DEG).to_radians()).sin();
        let (x, y) = map_point(map_width, map_height, lat, lon);
        grid[y][x] = if step < 0 { '+' } else { '*' };
    }

    let (iss_x, iss_y) = map_point(map_width, map_height, latitude, longitude);
    grid[iss_y][iss_x] = '@';

    let mut lines = Vec::new();
    let compass_padding = map_width.saturating_sub(2);
    lines.push(Line::from(Span::styled(
        format!("W{:>width$}E", "", width = compass_padding),
        Style::default().fg(Color::DarkGray),
    )));
    for row in grid {
        let rendered: String = row.into_iter().collect();
        lines.push(Line::from(Span::styled(
            format!("[{}]", rendered),
            Style::default().fg(Color::Rgb(136, 180, 222)),
        )));
    }
    lines.push(Line::from(vec![
        Span::styled("Legend ", Style::default().fg(Color::DarkGray)),
        Span::styled("@", Style::default().fg(Color::LightCyan)),
        Span::raw(" ISS  "),
        Span::styled("+", Style::default().fg(Color::Gray)),
        Span::raw(" past  "),
        Span::styled("*", Style::default().fg(Color::LightGreen)),
        Span::raw(" next"),
    ]));
    lines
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

fn map_point(width: usize, height: usize, latitude: f64, longitude: f64) -> (usize, usize) {
    let x = (((longitude + 180.0) / 360.0) * (width.saturating_sub(1)) as f64).round() as usize;
    let y = (((90.0 - latitude) / 180.0) * (height.saturating_sub(1)) as f64).round() as usize;
    (
        x.min(width.saturating_sub(1)),
        y.min(height.saturating_sub(1)),
    )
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
