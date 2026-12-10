use crate::app::{App, Focus, SidebarTab};
use crate::layout::str_display_width;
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

    let msg_rows = app.git_commit_input.line_count().clamp(1, 4) as u16;
    let commit_height = 1 + msg_rows;

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1),
            Constraint::Length(commit_height),
            Constraint::Min(1),
            Constraint::Length(1),
        ])
        .split(inner);

    let branch_label = app.git.branch.as_deref().unwrap_or("no-repo");
    let header = Paragraph::new(Line::from(vec![
        Span::styled(
            " \u{e725} GIT ",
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

    app.layout.git_commit_box = chunks[1];

    let input_bg = if app.git_editing_commit {
        t.bg_surface
    } else {
        t.bg_bar
    };
    let input_w = chunks[1].width.saturating_sub(3) as usize;

    let header_label = if app.git_editing_commit {
        " Commit (Enter=ok, Shift+Enter=nl)"
    } else {
        " Commit Message"
    };

    let mut commit_lines = vec![Line::from(Span::styled(
        header_label,
        Style::default().fg(if app.git_editing_commit {
            t.accent
        } else {
            t.text_muted
        }),
    ))];

    let mut cursor_pos: Option<(u16, u16)> = None;

    if app.git_commit_input.is_empty() && !app.git_editing_commit {
        let placeholder = "Press 'c' or click to commit...";
        let vis: String = placeholder.chars().take(input_w).collect();
        let pad = input_w.saturating_sub(str_display_width(&vis));
        commit_lines.push(Line::from(vec![
            Span::styled(" › ", Style::default().fg(t.accent).bg(input_bg)),
            Span::styled(
                format!("{}{}", vis, " ".repeat(pad)),
                Style::default().fg(t.text_muted).bg(input_bg),
            ),
        ]));
    } else {
        let (vis_lines, cx, cy) = app
            .git_commit_input
            .visible_lines(input_w.max(1), msg_rows as usize);
        for (row_i, text) in vis_lines.iter().enumerate() {
            let prefix = if row_i == 0 { " › " } else { "   " };
            let pad = input_w.saturating_sub(str_display_width(text));
            commit_lines.push(Line::from(vec![
                Span::styled(prefix, Style::default().fg(t.accent).bg(input_bg)),
                Span::styled(
                    format!("{}{}", text, " ".repeat(pad)),
                    Style::default().fg(t.text_main).bg(input_bg),
                ),
            ]));
        }
        if is_focused && app.git_editing_commit && !app.has_overlay() && app.search.is_none() {
            cursor_pos = Some((chunks[1].x + 3 + cx, chunks[1].y + 1 + cy));
        }
    }

    frame.render_widget(Paragraph::new(commit_lines), chunks[1]);

    if let Some((cx, cy)) = cursor_pos {
        if cx < chunks[1].x + chunks[1].width && cy < chunks[1].y + chunks[1].height {
            frame.set_cursor_position((cx, cy));
        }
    }

    let list_area = chunks[2];
    app.layout.git_list = list_area;
    let view_height = list_area.height as usize;

    if view_height > 0 && app.git_follow_selected {
        if app.git_selected < app.git_scroll_y {
            app.git_scroll_y = app.git_selected;
        } else if app.git_selected >= app.git_scroll_y + view_height {
            app.git_scroll_y = app.git_selected + 1 - view_height;
        }
    }
    let max_scroll = app.git.entries.len().saturating_sub(view_height.max(1));
    if app.git_scroll_y > max_scroll {
        app.git_scroll_y = max_scroll;
    }

    if !app.git.is_repo {
        frame.render_widget(
            Paragraph::new(" Not a Git repository").style(Style::default().fg(t.text_muted)),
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
                let pad = max_name.saturating_sub(str_display_width(&label));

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
