use crate::{
    checks::{CheckResult, Status},
    config::Config,
    runner, shell,
};
use anyhow::{Context, Result};
use crossterm::{
    cursor::Show,
    event::{self, Event, KeyCode, KeyEventKind, KeyModifiers},
    execute,
    terminal::{EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode},
};
use ratatui::{
    Frame, Terminal,
    backend::CrosstermBackend,
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Cell, Clear, Paragraph, Row, Table, TableState, Wrap},
};
use std::io::{self, Stdout, Write};

struct App {
    results: Vec<CheckResult>,
    selected: TableState,
    confirming: bool,
    confirm_scroll: u16,
    message: String,
    fix_failed: bool,
}

impl App {
    fn new(results: Vec<CheckResult>) -> Self {
        let mut selected = TableState::default();
        if !results.is_empty() {
            selected.select(Some(0));
        }
        Self {
            results,
            selected,
            confirming: false,
            confirm_scroll: 0,
            message: String::new(),
            fix_failed: false,
        }
    }

    fn selected(&self) -> Option<&CheckResult> {
        self.selected.selected().and_then(|i| self.results.get(i))
    }

    fn move_selection(&mut self, down: bool) {
        if self.results.is_empty() {
            return;
        }
        let current = self.selected.selected().unwrap_or(0);
        let next = if down {
            (current + 1).min(self.results.len() - 1)
        } else {
            current.saturating_sub(1)
        };
        self.selected.select(Some(next));
    }

    fn request_fix(&mut self) {
        match self.selected() {
            Some(result) if result.status == Status::Ok => {
                self.message = "This check is already OK.".into();
            }
            Some(result) if result.fix.is_some() => {
                self.confirming = true;
                self.confirm_scroll = 0;
            }
            Some(_) => self.message = "No fix command is configured for this check.".into(),
            None => self.message = "No check selected.".into(),
        }
    }

    fn refresh(&mut self, config: &Config) {
        self.results = runner::run(config);
        let selected = self.selected.selected().unwrap_or(0);
        self.selected.select(if self.results.is_empty() {
            None
        } else {
            Some(selected.min(self.results.len() - 1))
        });
    }
}

struct Screen {
    terminal: Terminal<CrosstermBackend<Stdout>>,
    active: bool,
}

impl Screen {
    fn new() -> Result<Self> {
        let terminal = Terminal::new(CrosstermBackend::new(io::stdout()))
            .context("Could not initialize terminal")?;
        let mut screen = Self {
            terminal,
            active: false,
        };
        screen.enter()?;
        Ok(screen)
    }

    fn enter(&mut self) -> Result<()> {
        enable_raw_mode().context("Could not enable raw terminal mode")?;
        if let Err(error) = execute!(self.terminal.backend_mut(), EnterAlternateScreen) {
            disable_raw_mode()
                .context("Could not restore terminal after entering screen failed")?;
            return Err(error).context("Could not enter alternate screen");
        }
        self.active = true;
        self.terminal.clear().context("Could not clear terminal")?;
        Ok(())
    }

    fn leave(&mut self) -> Result<()> {
        if self.active {
            // Attempt both operations even if one fails.
            let raw_result = disable_raw_mode();
            let screen_result = execute!(self.terminal.backend_mut(), LeaveAlternateScreen, Show);
            if raw_result.is_ok() && screen_result.is_ok() {
                self.active = false;
            }
            raw_result.context("Could not restore terminal mode")?;
            screen_result.context("Could not leave alternate screen")?;
        }
        Ok(())
    }
}

impl Drop for Screen {
    fn drop(&mut self) {
        if self.active {
            let _ = disable_raw_mode();
            let _ = execute!(self.terminal.backend_mut(), LeaveAlternateScreen, Show);
        }
    }
}

pub fn run(config: &Config) -> Result<(Vec<CheckResult>, bool)> {
    let mut screen = Screen::new()?;
    let mut app = App::new(Vec::new());
    app.message = "Running checks...".into();
    screen.terminal.draw(|frame| draw(frame, &mut app))?;
    app.refresh(config);
    app.message.clear();

    loop {
        screen.terminal.draw(|frame| draw(frame, &mut app))?;
        let Event::Key(key) = event::read().context("Could not read terminal event")? else {
            continue;
        };
        if key.kind != KeyEventKind::Press {
            continue;
        }
        if key.code == KeyCode::Char('c') && key.modifiers.contains(KeyModifiers::CONTROL) {
            break;
        }
        if app.confirming {
            match key.code {
                KeyCode::Char('y' | 'Y') => {
                    let command = app.selected().and_then(|result| result.fix.clone());
                    app.confirming = false;
                    if let Some(command) = command {
                        screen.leave()?;
                        println!("\nRunning: {command}\n");
                        let outcome = shell::command_process(&command).status();
                        match &outcome {
                            Ok(status) if status.success() => {
                                println!("\nFix completed successfully.")
                            }
                            Ok(status) => eprintln!("\nFix failed: {status}"),
                            Err(error) => eprintln!("\nCould not run fix: {error}"),
                        }
                        println!("Press Enter to return to driftcheck.");
                        io::stdout().flush().context("Could not flush terminal")?;
                        let mut input = String::new();
                        io::stdin()
                            .read_line(&mut input)
                            .context("Could not read confirmation")?;
                        screen.enter()?;
                        app.message = match outcome {
                            Ok(status) if status.success() => {
                                "Fix completed; checks refreshed.".into()
                            }
                            Ok(status) => {
                                app.fix_failed = true;
                                format!("Fix failed: {status}")
                            }
                            Err(error) => {
                                app.fix_failed = true;
                                format!("Could not run fix: {error}")
                            }
                        };
                        screen.terminal.draw(|frame| draw(frame, &mut app))?;
                        app.refresh(config);
                    }
                }
                KeyCode::Esc | KeyCode::Char('n' | 'N') => app.confirming = false,
                KeyCode::Down | KeyCode::Char('j') => {
                    app.confirm_scroll = app.confirm_scroll.saturating_add(1);
                }
                KeyCode::Up | KeyCode::Char('k') => {
                    app.confirm_scroll = app.confirm_scroll.saturating_sub(1);
                }
                _ => {}
            }
            continue;
        }

        match key.code {
            KeyCode::Char('q') | KeyCode::Esc => break,
            KeyCode::Up | KeyCode::Char('k') => app.move_selection(false),
            KeyCode::Down | KeyCode::Char('j') => app.move_selection(true),
            KeyCode::Char('f') => app.request_fix(),
            KeyCode::Char('r') => {
                app.message = "Running checks...".into();
                screen.terminal.draw(|frame| draw(frame, &mut app))?;
                app.refresh(config);
                app.message = "Checks refreshed.".into();
            }
            _ => {}
        }
    }
    screen.leave()?;
    Ok((app.results, app.fix_failed))
}

fn status_style(status: Status) -> Style {
    let color = match status {
        Status::Ok => Color::Green,
        Status::Drift => Color::Yellow,
        Status::Missing | Status::Error => Color::Red,
    };
    Style::default().fg(color).add_modifier(Modifier::BOLD)
}

fn status_label(status: Status) -> &'static str {
    match status {
        Status::Ok => "OK",
        Status::Drift => "DRIFT",
        Status::Missing => "MISSING",
        Status::Error => "ERROR",
    }
}

fn draw(frame: &mut Frame<'_>, app: &mut App) {
    let areas = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),
            Constraint::Min(4),
            Constraint::Length(7),
            Constraint::Length(2),
        ])
        .split(frame.area());

    let ok = app
        .results
        .iter()
        .filter(|r| r.status == Status::Ok)
        .count();
    let issues = app.results.len() - ok;
    let header = Paragraph::new(Line::from(vec![
        Span::styled(
            " driftcheck ",
            Style::default()
                .fg(Color::Cyan)
                .add_modifier(Modifier::BOLD),
        ),
        Span::raw(format!(
            "  {} checks  ·  {ok} OK  ·  {issues} issues",
            app.results.len()
        )),
    ]))
    .block(Block::default().borders(Borders::BOTTOM));
    frame.render_widget(header, areas[0]);

    let rows = app.results.iter().map(|result| {
        Row::new(vec![
            Cell::from(status_label(result.status)).style(status_style(result.status)),
            Cell::from(result.kind.as_str()),
            Cell::from(result.name.as_str()),
            Cell::from(result.details.as_str()),
        ])
    });
    let table = Table::new(
        rows,
        [
            Constraint::Length(9),
            Constraint::Length(9),
            Constraint::Percentage(30),
            Constraint::Fill(1),
        ],
    )
    .header(
        Row::new(["STATUS", "TYPE", "NAME", "DETAILS"])
            .style(
                Style::default()
                    .fg(Color::DarkGray)
                    .add_modifier(Modifier::BOLD),
            )
            .bottom_margin(1),
    )
    .block(Block::default().title(" Checks ").borders(Borders::ALL))
    .row_highlight_style(
        Style::default()
            .bg(Color::DarkGray)
            .add_modifier(Modifier::BOLD),
    )
    .highlight_symbol("› ");
    frame.render_stateful_widget(table, areas[1], &mut app.selected);

    let details = match app.selected() {
        Some(result) => vec![
            Line::from(vec![
                Span::styled(&result.name, Style::default().add_modifier(Modifier::BOLD)),
                Span::raw(format!("  ·  {}", status_label(result.status))),
            ]),
            Line::from(result.details.as_str()),
            Line::from(""),
            Line::from(vec![
                Span::styled("Fix: ", Style::default().fg(Color::Cyan)),
                Span::raw(result.fix.as_deref().unwrap_or("not configured")),
            ]),
        ],
        None => vec![Line::from("No checks configured.")],
    };
    frame.render_widget(
        Paragraph::new(details).wrap(Wrap { trim: false }).block(
            Block::default()
                .title(" Selected check ")
                .borders(Borders::ALL),
        ),
        areas[2],
    );
    frame.render_widget(
        Paragraph::new(vec![
            Line::from(" ↑/↓ or j/k  navigate    r  refresh    f  fix selected    q  quit"),
            Line::from(Span::styled(
                format!(" {}", app.message),
                Style::default().fg(Color::Yellow),
            )),
        ]),
        areas[3],
    );

    if app.confirming {
        let area = centered_rect(80, 9, frame.area());
        frame.render_widget(Clear, area);
        let command = app
            .selected()
            .and_then(|result| result.fix.as_deref())
            .unwrap_or("");
        let block = Block::default()
            .title(" Confirm fix ")
            .borders(Borders::ALL)
            .border_style(Style::default().fg(Color::Yellow));
        let inner = block.inner(area);
        frame.render_widget(block, area);
        let parts = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(1),
                Constraint::Min(1),
                Constraint::Length(1),
            ])
            .split(inner);
        frame.render_widget(
            Paragraph::new("Run this configured shell command?"),
            parts[0],
        );
        frame.render_widget(
            Paragraph::new(command)
                .style(Style::default().fg(Color::Yellow))
                .wrap(Wrap { trim: false })
                .scroll((app.confirm_scroll, 0)),
            parts[1],
        );
        frame.render_widget(
            Paragraph::new("↑/↓: scroll command   y: run   n / Esc: cancel"),
            parts[2],
        );
    }
}

fn centered_rect(percent: u16, height: u16, area: Rect) -> Rect {
    let vertical = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Fill(1),
            Constraint::Length(height.min(area.height)),
            Constraint::Fill(1),
        ])
        .split(area);
    Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage((100 - percent) / 2),
            Constraint::Percentage(percent),
            Constraint::Percentage((100 - percent) / 2),
        ])
        .split(vertical[1])[1]
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::backend::TestBackend;

    fn result(status: Status, fix: Option<&str>) -> CheckResult {
        CheckResult {
            kind: "tool".into(),
            name: "example".into(),
            status,
            details: "needs attention".into(),
            fix: fix.map(str::to_owned),
        }
    }

    #[test]
    fn selection_and_confirmation_require_an_actionable_issue() {
        let mut app = App::new(vec![
            result(Status::Ok, Some("echo ok")),
            result(Status::Drift, Some("echo fix")),
            result(Status::Missing, None),
        ]);
        app.request_fix();
        assert!(!app.confirming);
        app.move_selection(true);
        app.request_fix();
        assert!(app.confirming);
        app.confirming = false;
        app.move_selection(true);
        app.request_fix();
        assert!(!app.confirming);
        assert!(app.message.contains("No fix"));
    }

    #[test]
    fn dashboard_renders_selection_and_confirmation() {
        let mut app = App::new(vec![result(Status::Drift, Some("echo fix"))]);
        app.request_fix();
        let mut terminal = Terminal::new(TestBackend::new(100, 25)).unwrap();
        terminal.draw(|frame| draw(frame, &mut app)).unwrap();
        let contents: String = terminal
            .backend()
            .buffer()
            .content()
            .iter()
            .map(|cell| cell.symbol())
            .collect();
        assert!(contents.contains("Confirm fix"));
        assert!(contents.contains("echo fix"));
        assert!(contents.contains("DRIFT"));
    }

    #[test]
    fn long_commands_can_be_scrolled_without_hiding_confirmation_controls() {
        let mut app = App::new(vec![result(
            Status::Drift,
            Some("first\nsecond\nthird\nfourth\nfifth\nlast"),
        )]);
        app.request_fix();
        app.confirm_scroll = 2;
        let mut terminal = Terminal::new(TestBackend::new(100, 25)).unwrap();
        terminal.draw(|frame| draw(frame, &mut app)).unwrap();
        let contents: String = terminal
            .backend()
            .buffer()
            .content()
            .iter()
            .map(|cell| cell.symbol())
            .collect();
        assert!(contents.contains("last"));
        assert!(contents.contains("y: run"));
    }
}
