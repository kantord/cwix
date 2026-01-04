use std::io::{self, stdout};
use std::process::Command;

use crossterm::{
    event::{self, Event, KeyCode, KeyEventKind},
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
    ExecutableCommand,
};
use ratatui::{
    prelude::*,
    widgets::{Block, Borders, List, ListItem, ListState, Paragraph},
};

#[derive(Debug, Clone)]
struct Item {
    file: String,
    line: u32,
    col: u32,
    text: String,
    #[allow(dead_code)]
    raw: String,
}

struct App {
    items: Vec<Item>,
    list_state: ListState,
    status: Status,
    malformed_count: usize,
}

enum Status {
    Ok,
    Error(String),
}

impl App {
    fn new() -> Self {
        Self {
            items: Vec::new(),
            list_state: ListState::default(),
            status: Status::Ok,
            malformed_count: 0,
        }
    }

    fn run_cruxlines(&mut self) {
        self.items.clear();
        self.malformed_count = 0;

        let output = Command::new("cruxlines").output();

        match output {
            Ok(output) => {
                if output.status.success() {
                    let stdout = String::from_utf8_lossy(&output.stdout);
                    self.parse_output(&stdout);
                    self.status = Status::Ok;
                } else {
                    let stderr = String::from_utf8_lossy(&output.stderr);
                    self.status = Status::Error(stderr.trim().to_string());
                }
            }
            Err(e) => {
                self.status = Status::Error(format!("Failed to run cruxlines: {}", e));
            }
        }

        if !self.items.is_empty() {
            self.list_state.select(Some(0));
        } else {
            self.list_state.select(None);
        }
    }

    fn parse_output(&mut self, output: &str) {
        for raw_line in output.lines() {
            if raw_line.trim().is_empty() {
                continue;
            }

            if let Some(item) = self.parse_line(raw_line) {
                self.items.push(item);
            } else {
                self.malformed_count += 1;
            }
        }
    }

    fn parse_line(&self, raw: &str) -> Option<Item> {
        let parts: Vec<&str> = raw.splitn(4, ':').collect();
        if parts.len() < 4 {
            return None;
        }

        let file = parts[0].to_string();
        let line = parts[1].parse::<u32>().ok()?;
        let col = parts[2].parse::<u32>().ok()?;
        let text = parts[3].to_string();

        Some(Item {
            file,
            line,
            col,
            text,
            raw: raw.to_string(),
        })
    }

    fn move_selection(&mut self, delta: i32) {
        if self.items.is_empty() {
            return;
        }

        let current = self.list_state.selected().unwrap_or(0);
        let len = self.items.len();

        let new_index = if delta < 0 {
            current.saturating_sub((-delta) as usize)
        } else {
            (current + delta as usize).min(len - 1)
        };

        self.list_state.select(Some(new_index));
    }

    fn select_first(&mut self) {
        if !self.items.is_empty() {
            self.list_state.select(Some(0));
        }
    }

    fn select_last(&mut self) {
        if !self.items.is_empty() {
            self.list_state.select(Some(self.items.len() - 1));
        }
    }

    fn status_text(&self) -> String {
        let item_count = format!("{} items", self.items.len());
        let source = "source: cruxlines";

        let status_part = match &self.status {
            Status::Ok => {
                if self.malformed_count > 0 {
                    format!("ok (skipped {} malformed lines)", self.malformed_count)
                } else {
                    "ok".to_string()
                }
            }
            Status::Error(msg) => {
                let truncated = if msg.len() > 60 {
                    format!("{}...", &msg[..57])
                } else {
                    msg.clone()
                };
                format!("error: {}", truncated)
            }
        };

        format!("{} | {} | status: {}", item_count, source, status_part)
    }
}

fn main() -> io::Result<()> {
    enable_raw_mode()?;
    stdout().execute(EnterAlternateScreen)?;

    let mut terminal = Terminal::new(CrosstermBackend::new(stdout()))?;
    let mut app = App::new();

    app.run_cruxlines();

    loop {
        terminal.draw(|frame| ui(frame, &mut app))?;

        if let Event::Key(key) = event::read()? {
            if key.kind == KeyEventKind::Press {
                match key.code {
                    KeyCode::Char('q') => break,
                    KeyCode::Char('j') | KeyCode::Down => app.move_selection(1),
                    KeyCode::Char('k') | KeyCode::Up => app.move_selection(-1),
                    KeyCode::Char('g') => app.select_first(),
                    KeyCode::Char('G') => app.select_last(),
                    KeyCode::Char('R') => app.run_cruxlines(),
                    _ => {}
                }
            }
        }
    }

    disable_raw_mode()?;
    stdout().execute(LeaveAlternateScreen)?;
    Ok(())
}

fn ui(frame: &mut Frame, app: &mut App) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(1), Constraint::Length(1)])
        .split(frame.area());

    let items: Vec<ListItem> = app
        .items
        .iter()
        .map(|item| {
            let content = format!("{}:{}:{} {}", item.file, item.line, item.col, item.text);
            ListItem::new(content)
        })
        .collect();

    let list = List::new(items)
        .block(Block::default().borders(Borders::ALL).title("cwix"))
        .highlight_style(Style::default().bg(Color::DarkGray).add_modifier(Modifier::BOLD))
        .highlight_symbol("> ");

    frame.render_stateful_widget(list, chunks[0], &mut app.list_state);

    let status = Paragraph::new(app.status_text())
        .style(Style::default().bg(Color::Blue).fg(Color::White));

    frame.render_widget(status, chunks[1]);
}
