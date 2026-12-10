use crate::app::{App, Focus, SidebarTab};
use crate::theme;
use ratatui::{
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Paragraph},
    Frame,
};

pub fn render(frame: &mut Frame, app: &mut App, area: Rect) {
    let t = theme::current();
    let is_focused = app.focus == Focus::Sidebar && app.sidebar_tab == SidebarTab::Git;
    let border_color = if is_focused { t.accent } else { t.border };

    let outer = Block::default()
        .borders(Borders::RIGHT)
        .border_style(Style::default().fg(border_color));
    let inner = outer.inner(area);
    frame.render_widget(outer, area);

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1),
            Constraint::Length(2),
            Constraint::Min(1),
            Constraint::Length(1),
        ])
        .split(inner);

    let branch_label = app.git.branch.as_deref().unwrap_or("no-repo");
    let header = Paragraph::new(Line::from(vec![
        Span::styled(
            " \u{e725} SOURCE CONTROL ",
            Style::default()
                .fg(t.text_main)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            format!("({})", branch_label),
            Style::default().fg(t.accent),
        ),
    ]))
    .style(Style::default().bg(t.bg_bar));
    frame.render_widget(header, chunks[0]);

    let input_bg = if app.git_editing_commit {
        t.bg_surface
    } else {
        t.bg_bar
    };
    let placeholder = if app.git_commit_input.is_empty() && !app.git_editing_commit {
        "Press 'c' to write commit..."
    } else {
        app.git_commit_input.as_str()
    };
    let input_fg = if app.git_commit_input.is_empty() && !app.git_editing_commit {
        t.text_muted
    } else {
        t.text_main
    };

    let commit_lines = vec![
        Line::from(Span::styled(
            " Commit Message",
            Style::default().fg(t.text_muted),
        )),
        Line::from(vec![
            Span::styled(" › ", Style::default().fg(t.accent).bg(input_bg)),
            Span::styled(
                format!(
                    "{:<width$}",
                    placeholder,
                    width = chunks[1].width.saturating_sub(3) as usize
                ),
                Style::default().fg(input_fg).bg(input_bg),
            ),
        ]),
    ];
    frame.render_widget(Paragraph::new(commit_lines), chunks[1]);

    if is_focused && app.git_editing_commit {
        let cursor_x = chunks[1].x
            + 3
            + (app.git_commit_input.chars().count() as u16)
                .min(chunks[1].width.saturating_sub(4));
        frame.set_cursor_position((cursor_x, chunks[1].y + 1));
    }

    let list_area = chunks[2];
    app.layout.git_list = list_area;
    let view_height = list_area.height as usize;

    if view_height > 0 {
        if app.git_selected < app.git_scroll_y {
            app.git_scroll_y = app.git_selected;
        } else if app.git_selected >= app.git_scroll_y + view_height {
            app.git_scroll_y = app.git_selected + 1 - view_height;
        }
    }

    if !app.git.is_repo {
        frame.render_widget(
            Paragraph::new(" Not a Git repository")
                .style(Style::default().fg(t.text_muted)),
            list_area,
        );
    } else if app.git.entries.is_empty() {
        frame.render_widget(
            Paragraph::new(" Working tree clean")
                .style(Style::default().fg(Color::Rgb(166, 227, 161))),
            list_area,
        );
    } else {
        let width = list_area.width as usize;
        let lines: Vec<Line> = app
            .git
            .entries
            .iter()
            .enumerate()
            .skip(app.git_scroll_y)
            .take(view_height)
            .map(|(i, entry)| {
                let is_selected = i == app.git_selected;
                let bg = if is_selected {
                    t.bg_surface
                } else {
                    Color::Reset
                };

                let badge = entry.badge();
                let badge_color = match badge {
                    'M' => Color::Rgb(249, 226, 175),
                    'U' | 'A' => Color::Rgb(166, 227, 161),
                    'D' => Color::Rgb(243, 139, 168),
                    _ => t.accent,
                };

                let stage_mark = if entry.is_staged() && !entry.has_unstaged() {
                    "●"
                } else if entry.is_staged() {
                    "◐"
                } else {
                    " "
                };

                let max_name = width.saturating_sub(6);
                let label: String = entry.path.chars().take(max_name).collect();
                let pad = max_name.saturating_sub(label.chars().count());

                Line::from(vec![
                    Span::styled(
                        format!(" {} ", stage_mark),
                        Style::default().fg(Color::Rgb(166, 227, 161)).bg(bg),
                    ),
                    Span::styled(
                        label,
                        Style::default()
                            .fg(if is_selected && is_focused {
                                t.accent
                            } else {
                                t.text_main
                            })
                            .bg(bg),
                    ),
                    Span::styled(" ".repeat(pad), Style::default().bg(bg)),
                    Span::styled(
                        format!(" {} ", badge),
                        Style::default()
                            .fg(badge_color)
                            .bg(bg)
                            .add_modifier(Modifier::BOLD),
                    ),
                ])
            })
            .collect();

        frame.render_widget(Paragraph::new(lines), list_area);
    }

    frame.render_widget(
        Paragraph::new(" s:stage a:all u:undo c:commit")
            .style(Style::default().fg(t.text_muted).bg(t.bg_bar)),
        chunks[3],
    );
}
