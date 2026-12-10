use crate::app::{App, Focus, SidebarTab};
use crate::theme;
use ratatui::{
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::Paragraph,
    Frame,
};

pub fn render(frame: &mut Frame, app: &App, area: Rect) {
    let t = theme::current();
    let editor = app.workspace.active();
    let mode_label = match (app.focus, app.sidebar_tab) {
        (Focus::Editor, _) => " EDITOR ",
        (Focus::Sidebar, SidebarTab::Explorer) => " EXPLORER ",
        (Focus::Sidebar, SidebarTab::Search) => " SEARCH ",
        (Focus::Sidebar, SidebarTab::Git) => " GIT ",
        (Focus::Terminal, _) => " TERMINAL ",
    };

    let right_text = if let Some(msg) = &app.status_message {
        format!("{}  │  F1 Commands ", msg)
    } else {
        match (app.focus, app.sidebar_tab) {
            (Focus::Sidebar, SidebarTab::Explorer) => {
                "n File  N Folder  F2 Rename  Del Delete  Esc Back ".to_string()
            }
            (Focus::Sidebar, SidebarTab::Search) => {
                "Enter Open  ↑/↓ Navigate  Alt+C Case  Esc Back ".to_string()
            }
            (Focus::Sidebar, SidebarTab::Git) => {
                "Space/s Stage  a All  u Restore  c Commit  r Refresh ".to_string()
            }
            (Focus::Editor, _) => format!(
                "{}  │  Ln {}, Col {}  │  F1 Commands  ^P Files  ^S Save  ^Q Quit ",
                editor.language,
                editor.cursor_row + 1,
                editor.cursor_col + 1
            ),
            (Focus::Terminal, _) => {
                " F4 / Ctrl+` Close Terminal   Alt+↑/↓ Resize ".to_string()
            }
        }
    };

    let right_len = right_text.chars().count() as u16;

    let chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Min(1), Constraint::Length(right_len)])
        .split(area);

    let (err_count, warn_count) = app.active_diagnostic_counts();
    let mut left_spans = vec![
        Span::styled(
            " NIVRA ",
            Style::default()
                .bg(t.accent)
                .fg(t.bg_bar)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(mode_label, Style::default().bg(t.bg_surface).fg(t.accent)),
    ];

    if let Some(ref branch) = app.git.branch {
        let dirty_mark = if app.git.entries.is_empty() { "" } else { "*" };
        left_spans.push(Span::styled(
            format!(" \u{e725} {}{} ", branch, dirty_mark),
            Style::default().fg(t.text_main).bg(t.bg_bar),
        ));
    }

    left_spans.push(Span::styled(
        format!(
            "  {}",
            editor
                .file_path
                .as_ref()
                .and_then(|p| p.to_str())
                .unwrap_or("[No Name]")
        ),
        Style::default().fg(t.text_muted),
    ));

    if err_count > 0 || warn_count > 0 {
        left_spans.push(Span::styled("  ", Style::default()));
        if err_count > 0 {
            left_spans.push(Span::styled(
                format!("✕ {} ", err_count),
                Style::default()
                    .fg(Color::Rgb(243, 139, 168))
                    .add_modifier(Modifier::BOLD),
            ));
        }
        if warn_count > 0 {
            left_spans.push(Span::styled(
                format!("▲ {} ", warn_count),
                Style::default()
                    .fg(Color::Rgb(249, 226, 175))
                    .add_modifier(Modifier::BOLD),
            ));
        }
    }

    frame.render_widget(
        Paragraph::new(Line::from(left_spans)).style(Style::default().bg(t.bg_bar)),
        chunks[0],
    );

    frame.render_widget(
        Paragraph::new(right_text)
            .alignment(Alignment::Right)
            .style(Style::default().bg(t.bg_bar).fg(t.text_muted)),
        chunks[1],
    );
}
