use std::io;
use std::time::{Duration, Instant};

use crossterm::event::{self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode};
use crossterm::execute;
use crossterm::terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen};

use ratatui::backend::CrosstermBackend;
use ratatui::layout::{Constraint, Direction, Layout};
use ratatui::widgets::{Block, Borders, Chart, Dataset, Gauge, GraphType, List, ListItem};
use ratatui::Terminal;

mod data_sources;

use data_sources::{FileExplorer, GraphData, ProgressData};

struct App {
    file_explorer: FileExplorer,
    graph_data: GraphData,
    progress_data: ProgressData,
    last_update: Instant,
}

impl App {
    fn new() -> Self {
        Self {
            file_explorer: FileExplorer::new(),
            graph_data: GraphData::new(),
            progress_data: ProgressData::new(),
            last_update: Instant::now(),
        }
    }

    fn update(&mut self) {
        let now = Instant::now();
        if now.duration_since(self.last_update) > Duration::from_millis(500) {
            self.graph_data.update();
            self.progress_data.update();
            self.last_update = now;
        }
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // setup terminal
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen, EnableMouseCapture)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    // create app
    let mut app = App::new();

    loop {
        app.update();

        terminal.draw(|f| {
            let size = f.area();
            let chunks = Layout::default()
                .direction(Direction::Vertical)
                .constraints([Constraint::Percentage(50), Constraint::Percentage(50)].as_ref())
                .split(size);

            let bottom_chunks = Layout::default()
                .direction(Direction::Horizontal)
                .constraints([Constraint::Percentage(70), Constraint::Percentage(30)].as_ref())
                .split(chunks[1]);

            // file explorer
            let max_visible = (chunks[0].height - 2) as usize;
            let fe = &mut app.file_explorer;
            if fe.selected < fe.scroll_offset {
                fe.scroll_offset = fe.selected;
            } else if fe.selected >= fe.scroll_offset + max_visible {
                fe.scroll_offset = fe.selected.saturating_sub(max_visible - 1);
            }
            let items: Vec<ListItem> = fe.entries.iter().skip(fe.scroll_offset).take(max_visible).enumerate().map(|(i, e)| {
                let global_index = i + fe.scroll_offset;
                let mut item = ListItem::new(e.clone());
                if global_index == fe.selected {
                    item = item.style(ratatui::style::Style::default().fg(ratatui::style::Color::Yellow));
                }
                item
            }).collect();

            let list = List::new(items)
                .block(Block::default().borders(Borders::ALL).title(format!("File Explorer: {}", app.file_explorer.current_dir.display())));
            f.render_widget(list, chunks[0]);

            // graph
            let datasets = vec![
                Dataset::default()
                    .name("data")
                    .marker(ratatui::symbols::Marker::Dot)
                    .graph_type(GraphType::Line)
                    .style(ratatui::style::Style::default().fg(ratatui::style::Color::Cyan))
                    .data(&app.graph_data.points),
            ];

            let chart = Chart::new(datasets)
                .block(Block::default().borders(Borders::ALL).title("Graph"))
                .x_axis(ratatui::widgets::Axis::default().bounds([0.0, 100.0]))
                .y_axis(ratatui::widgets::Axis::default().bounds([-2.0, 2.0]));
            f.render_widget(chart, bottom_chunks[0]);

            // progress
            let gauge = Gauge::default()
                .block(Block::default().borders(Borders::ALL).title("Progress"))
                .gauge_style(ratatui::style::Style::default().fg(ratatui::style::Color::Green))
                .percent((app.progress_data.progress * 100.0) as u16);
            f.render_widget(gauge, bottom_chunks[1]);
        })?;

        if event::poll(Duration::from_millis(100))? {
            if let Event::Key(key) = event::read()? {
                match key.code {
                    KeyCode::Char('q') | KeyCode::Char('Q') | KeyCode::Esc => break,
                    KeyCode::Up => app.file_explorer.move_selection(-1),
                    KeyCode::Down => app.file_explorer.move_selection(1),
                    KeyCode::Enter => app.file_explorer.enter(),
                    _ => {}
                }
            }
        }
    }

    // restore terminal
    disable_raw_mode()?;
    execute!(
        terminal.backend_mut(),
        LeaveAlternateScreen,
        DisableMouseCapture
    )?;
    terminal.show_cursor()?;

    Ok(())
}
