use crate::app::{App, Focus, SidebarTab};
use crate::layout::{char_display_width, str_display_width};
use crate::theme;
use ratatui::{
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::Paragraph,
    Frame,
};

pub fn render(frame: &mut Frame, app: &App, area: Rect) {
    let t = theme::current();
    let editor = app.workspace.active();
    let mode_label = if app.search.is_some() {
        " SEARCH "
    } else {
        match (app.focus, app.sidebar_tab) {
            (Focus::Editor, _) => " EDITOR ",
            (Focus::Sidebar, SidebarTab::Explorer) => " EXPLORER ",
            (Focus::Sidebar, SidebarTab::Search) => " SEARCH ",
            (Focus::Sidebar, SidebarTab::Git) => " GIT ",
            (Focus::Terminal, _) => " TERMINAL ",
        }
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
            (Focus::Editor, _) => {
                if area.width < 90 {
                    format!(
                        "{}  │  Ln {}, Col {} ",
                        editor.language,
                        editor.cursor_row + 1,
                        editor.cursor_col + 1
                    )
                } else {
                    format!(
                        "{}  │  Ln {}, Col {}  │  F1 Cmds  ^P Files  ^S Save  ^Q Quit ",
                        editor.language,
                        editor.cursor_row + 1,
                        editor.cursor_col + 1
                    )
                }
            }
            (Focus::Terminal, _) => " F4 / Ctrl+` Toggle  Alt+↑/↓ Resize ".to_string(),
        }
    };

    let max_right = (area.width * 2 / 3).max(12);
    let right_len = (str_display_width(&right_text) as u16).min(max_right);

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
    let mut left_used = 7 + str_display_width(mode_label);

    if let Some(ref branch) = app.git.branch {
        let dirty_mark = if app.git.entries.is_empty() { "" } else { "*" };
        let branch_str = format!(" \u{e725} {}{} ", branch, dirty_mark);
        left_used += str_display_width(&branch_str);
        left_spans.push(Span::styled(
            branch_str,
            Style::default().fg(t.text_main).bg(t.bg_bar),
        ));
    }

    let diag_reserve = if err_count > 0 || warn_count > 0 {
        12
    } else {
        0
    };
    let raw_path = editor
        .file_path
        .as_ref()
        .map(|p| {
            p.strip_prefix(&app.explorer.root)
                .unwrap_or(p)
                .to_string_lossy()
                .into_owned()
        })
        .unwrap_or_else(|| "[No Name]".to_string());

    let path_budget = (chunks[0].width as usize).saturating_sub(left_used + diag_reserve + 2);
    let display_path = left_elide(&raw_path, path_budget);
    if !display_path.is_empty() {
        left_spans.push(Span::styled(
            format!("  {}", display_path),
            Style::default().fg(t.text_muted),
        ));
    }

    if err_count > 0 || warn_count > 0 {
        left_spans.push(Span::styled("  ", Style::default()));
        if err_count > 0 {
            left_spans.push(Span::styled(
                format!("✕ {} ", err_count),
                Style::default()
                    .fg(t.error)
                    .add_modifier(Modifier::BOLD),
            ));
        }
        if warn_count > 0 {
            left_spans.push(Span::styled(
                format!("▲ {} ", warn_count),
                Style::default()
                    .fg(t.warning)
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

fn left_elide(s: &str, max_width: usize) -> String {
    if max_width == 0 {
        return String::new();
    }
    if str_display_width(s) <= max_width {
        return s.to_string();
    }
    if max_width == 1 {
        return "…".to_string();
    }
    let chars: Vec<char> = s.chars().collect();
    let mut w = 0usize;
    let mut start = chars.len();
    let budget = max_width - 1;
    while start > 0 {
        let cw = char_display_width(chars[start - 1]);
        if w + cw > budget {
            break;
        }
        w += cw;
        start -= 1;
    }
    let mut out = String::from("…");
    for &c in &chars[start..] {
        out.push(c);
    }
    out
}
