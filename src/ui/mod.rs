pub mod overlay;
pub mod pr_list;
pub mod review;

use ratatui::layout::{Alignment, Constraint, Direction, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Clear, List, ListItem, Paragraph, Wrap};
use ratatui::Frame;

use crate::app::{App, Screen};
use crate::diff::LineKind;
use crate::ui::overlay::Overlay;

pub fn render(frame: &mut Frame<'_>, app: &App) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(1), Constraint::Length(1)])
        .split(frame.area());

    frame.render_widget(Clear, chunks[0]);
    frame.render_widget(Clear, chunks[1]);

    match &app.screen {
        Screen::PrList(state) => render_pr_list(frame, chunks[0], state),
        Screen::Review(state) => render_review(frame, chunks[0], state),
    }
    render_status(frame, chunks[1], app);

    if let Some(overlay) = &app.overlay {
        render_overlay(frame, overlay);
    }
}

fn render_pr_list(frame: &mut Frame<'_>, area: Rect, state: &pr_list::PrListState) {
    if state.loading {
        let p = Paragraph::new("Loading pull requests...")
            .block(Block::default().title("PR List").borders(Borders::ALL));
        frame.render_widget(p, area);
        return;
    }
    if let Some(err) = &state.error {
        let p = Paragraph::new(format!("{err}\n\nPress q to quit."))
            .style(Style::default().fg(Color::Red))
            .wrap(Wrap { trim: true })
            .block(
                Block::default()
                    .title("PR List Error")
                    .borders(Borders::ALL),
            );
        frame.render_widget(p, area);
        return;
    }
    if state.prs.is_empty() {
        let p = Paragraph::new("No open pull requests")
            .block(Block::default().title("PR List").borders(Borders::ALL));
        frame.render_widget(p, area);
        return;
    }

    let items: Vec<ListItem> = state
        .prs
        .iter()
        .map(|pr| {
            let draft = if pr.is_draft { " [DRAFT]" } else { "" };
            ListItem::new(format!(
                "#{} {} ({}) {}{}",
                pr.number, pr.title, pr.author.login, pr.head_ref_name, draft
            ))
        })
        .collect();
    let list = List::new(items)
        .block(Block::default().title("PR List").borders(Borders::ALL))
        .highlight_style(Style::default().add_modifier(Modifier::REVERSED));
    let mut list_state = state.list_state.clone();
    frame.render_stateful_widget(list, area, &mut list_state);
}

fn render_review(frame: &mut Frame<'_>, area: Rect, state: &review::ReviewState) {
    let cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(25), Constraint::Percentage(75)])
        .split(area);

    let file_items: Vec<ListItem> = state
        .files
        .iter()
        .map(|f| {
            let binary = if f.is_binary { " (binary)" } else { "" };
            ListItem::new(format!("{}{}", f.path, binary))
        })
        .collect();
    let file_list = List::new(file_items)
        .block(Block::default().title("Files").borders(Borders::ALL))
        .highlight_style(Style::default().add_modifier(Modifier::REVERSED));
    let mut stateful = ratatui::widgets::ListState::default();
    stateful.select(Some(state.selected_file));
    frame.render_stateful_widget(file_list, cols[0], &mut stateful);

    let lines = state.active_lines();
    let rendered: Vec<Line> = lines
        .iter()
        .enumerate()
        .skip(state.scroll)
        .take(cols[1].height.saturating_sub(2) as usize)
        .map(|(idx, dl)| {
            let fg = match dl.kind {
                LineKind::Addition => Color::Green,
                LineKind::Deletion => Color::Red,
                LineKind::HunkHeader => Color::Cyan,
                LineKind::Context => Color::Reset,
            };
            let old = dl.old_line.map_or("".to_string(), |n| n.to_string());
            let new = dl.new_line.map_or("".to_string(), |n| n.to_string());
            let content = format!("{:>5} {:>5} {}", old, new, sanitize_for_tui(&dl.content));
            let mut style = Style::default().fg(fg);
            if idx == state.cursor {
                style = style.bg(Color::DarkGray);
            }
            if let Some(anchor) = state.visual.anchor {
                let (lo, hi) = if anchor <= state.cursor {
                    (anchor, state.cursor)
                } else {
                    (state.cursor, anchor)
                };
                if idx >= lo && idx <= hi {
                    style = style.bg(Color::Blue);
                }
            }
            if state
                .pending_comments
                .iter()
                .any(|c| dl.new_line == Some(c.line) || dl.old_line == Some(c.line))
            {
                style = style.add_modifier(Modifier::BOLD);
            }
            Line::from(Span::styled(content, style))
        })
        .collect();

    let title = if state.loading {
        "Review (loading)"
    } else {
        "Review"
    };
    let diff_p = Paragraph::new(rendered)
        .block(Block::default().title(title).borders(Borders::ALL))
        .wrap(Wrap { trim: false });
    frame.render_widget(Clear, cols[1]);
    frame.render_widget(diff_p, cols[1]);
}

fn render_status(frame: &mut Frame<'_>, area: Rect, app: &App) {
    let mut status = app.status_message.clone().unwrap_or_else(|| {
        "q: quit | j/k: move | C-d/C-u: page | Enter: open PR | c/a/r/C/p in review".to_string()
    });
    if matches!(app.screen, Screen::Review(_))
        && app
            .screen
            .as_review()
            .and_then(|r| r.visual.anchor)
            .is_some()
    {
        status.push_str(" | -- VISUAL LINE --");
    }
    let p = Paragraph::new(status)
        .style(Style::default().fg(Color::Black).bg(Color::Gray))
        .alignment(Alignment::Left);
    frame.render_widget(p, area);
}

fn render_overlay(frame: &mut Frame<'_>, overlay: &Overlay) {
    let popup = centered_rect(80, 70, frame.area());
    frame.render_widget(Clear, popup);
    match overlay {
        Overlay::CommentInput {
            textarea,
            path,
            line,
            side,
            ..
        } => {
            let text = format!(
                "Comment on {path}:{line} ({side})\n\n{}\n\nCtrl+s: save, Esc: close",
                textarea.lines().join("\n")
            );
            frame.render_widget(
                Paragraph::new(text)
                    .block(Block::default().title("Comment").borders(Borders::ALL))
                    .wrap(Wrap { trim: false }),
                popup,
            );
        }
        Overlay::ReviewSubmit {
            textarea, label, ..
        } => {
            let text = format!(
                "{label}\n\n{}\n\nCtrl+s: submit, Esc: close",
                textarea.lines().join("\n")
            );
            frame.render_widget(
                Paragraph::new(text)
                    .block(
                        Block::default()
                            .title("Submit Review")
                            .borders(Borders::ALL),
                    )
                    .wrap(Wrap { trim: false }),
                popup,
            );
        }
        Overlay::ExistingComments {
            comments,
            scroll,
            empty_hint,
        } => {
            if *empty_hint {
                frame.render_widget(
                    Paragraph::new("No comments on this file\n\nPress any key to close")
                        .block(Block::default().title("Comments").borders(Borders::ALL)),
                    popup,
                );
            } else {
                let body = comments
                    .iter()
                    .skip(*scroll)
                    .take(20)
                    .map(|c| {
                        format!(
                            "@{} [{}:{}-{:?}]\n{}\n",
                            c.user.login,
                            c.side.clone().unwrap_or_else(|| "?".to_string()),
                            c.line.unwrap_or(0),
                            c.start_line,
                            c.body
                        )
                    })
                    .collect::<Vec<_>>()
                    .join("\n");
                frame.render_widget(
                    Paragraph::new(body)
                        .block(Block::default().title("Comments").borders(Borders::ALL))
                        .wrap(Wrap { trim: false }),
                    popup,
                );
            }
        }
        Overlay::ConfirmDiscard { .. } => {
            frame.render_widget(
                Paragraph::new("Discard comment? (y/n)")
                    .block(Block::default().title("Confirm").borders(Borders::ALL))
                    .alignment(Alignment::Center),
                popup,
            );
        }
    }
}

fn centered_rect(percent_x: u16, percent_y: u16, r: Rect) -> Rect {
    let popup_layout = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Percentage((100 - percent_y) / 2),
            Constraint::Percentage(percent_y),
            Constraint::Percentage((100 - percent_y) / 2),
        ])
        .split(r);
    Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage((100 - percent_x) / 2),
            Constraint::Percentage(percent_x),
            Constraint::Percentage((100 - percent_x) / 2),
        ])
        .split(popup_layout[1])[1]
}

fn sanitize_for_tui(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        if ch == '\t' {
            out.push_str("    ");
            continue;
        }
        if ch.is_control() {
            out.push(' ');
            continue;
        }
        out.push(ch);
    }
    out
}
