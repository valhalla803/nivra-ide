use crate::app::App;
use crate::layout::str_display_width;
use crate::theme;
use ratatui::{
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Clear, Paragraph},
    Frame,
};
use std::collections::HashSet;

pub fn render(frame: &mut Frame, app: &mut App) {
    let installing: HashSet<String> = match app.lsp_manager.as_ref() {
        Some(mgr) => mgr
            .servers
            .iter()
            .filter(|s| app.is_lsp_installing(&s.id))
            .map(|s| s.id.clone())
            .collect(),
        None => return,
    };

    let t = theme::current();
    let green = Color::Rgb(166, 227, 161);

    let Some(mgr) = app.lsp_manager.as_mut() else {
        return;
    };

    let area = frame.area();
    let popup_width = (area.width * 76 / 100)
        .clamp(60, 92)
        .min(area.width.saturating_sub(4));
    let popup_height = (mgr.filtered.len() as u16 + 7)
        .clamp(10, 22)
        .min(area.height.saturating_sub(4));

    let popup = Rect {
        x: area.x + (area.width.saturating_sub(popup_width)) / 2,
        y: area.y + (area.height.saturating_sub(popup_height)) / 5,
        width: popup_width,
        height: popup_height,
    };
    app.layout.lsp_manager_popup = popup;

    frame.render_widget(Clear, popup);

    let installed_count = mgr.source_cache.values().filter(|v| v.is_some()).count();
    let title = format!(
        " LSP Manager — {}/{} installed (Mason + Custom) ",
        installed_count,
        mgr.servers.len()
    );

    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(t.accent))
        .style(Style::default().bg(t.bg_bar))
        .title(Span::styled(
            title,
            Style::default().fg(t.accent).add_modifier(Modifier::BOLD),
        ));

    let inner = block.inner(popup);
    frame.render_widget(block, popup);

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1),
            Constraint::Length(1),
            Constraint::Min(1),
            Constraint::Length(1),
            Constraint::Length(1),
        ])
        .split(inner);

    app.layout.lsp_manager_list = chunks[2];

    let input_width = chunks[0].width.saturating_sub(3) as usize;
    let (visible_query, cursor_x_off) = mgr.query.visible_slice(input_width.max(1));
    let input_line = if mgr.query.is_empty() {
        let placeholder = "Filter servers (crystal, zig, ts, go, html...) or Ctrl+E to add custom";
        let shown: String = placeholder.chars().take(input_width).collect();
        let pad = input_width.saturating_sub(str_display_width(&shown));
        Line::from(vec![
            Span::styled(" > ", Style::default().fg(t.accent).bg(t.bg_surface)),
            Span::styled(
                format!("{}{}", shown, " ".repeat(pad)),
                Style::default().fg(t.text_muted).bg(t.bg_surface),
            ),
        ])
    } else {
        let pad = input_width.saturating_sub(str_display_width(&visible_query));
        Line::from(vec![
            Span::styled(" > ", Style::default().fg(t.accent).bg(t.bg_surface)),
            Span::styled(
                format!("{}{}", visible_query, " ".repeat(pad)),
                Style::default().fg(t.text_main).bg(t.bg_surface),
            ),
        ])
    };
    frame.render_widget(Paragraph::new(input_line), chunks[0]);

    frame.render_widget(
        Paragraph::new("─".repeat(chunks[1].width as usize))
            .style(Style::default().fg(t.border).bg(t.bg_bar)),
        chunks[1],
    );

    let width = chunks[2].width as usize;
    let view_height = chunks[2].height as usize;
    mgr.adjust_scroll(view_height);

    let lines: Vec<Line> = mgr
        .filtered
        .iter()
        .enumerate()
        .skip(mgr.scroll_y)
        .take(view_height)
        .filter_map(|(i, &spec_idx)| {
            let spec = mgr.servers.get(spec_idx)?;
            let is_selected = i == mgr.selected;
            let bg = if is_selected { t.bg_surface } else { t.bg_bar };
            let is_busy = installing.contains(&spec.id);
            let source = mgr.source_cache.get(&spec.id).copied().flatten();

            let (badge, badge_color) = if is_busy {
                ("⟳ ", t.warning)
            } else if source.is_some() {
                ("● ", green)
            } else {
                ("○ ", t.text_muted)
            };

            let name_col = format!("{:<16}", spec.name);
            let server_col = if spec.is_custom {
                format!("{} [custom]", spec.server)
            } else {
                spec.server.clone()
            };
            let right_tag = if is_busy {
                "installing...".to_string()
            } else if let Some(src) = source {
                format!("installed ({})", src)
            } else {
                spec.install_method_label().to_string()
            };

            let left_len = 2
                + str_display_width(badge)
                + str_display_width(&name_col)
                + 1
                + str_display_width(&server_col);
            let right_len = str_display_width(&right_tag) + 1;
            let gap = width.saturating_sub(left_len + right_len);

            let name_style = Style::default()
                .fg(if is_selected { t.accent } else { t.text_main })
                .bg(bg)
                .add_modifier(if is_selected {
                    Modifier::BOLD
                } else {
                    Modifier::empty()
                });

            Some(Line::from(vec![
                Span::styled(
                    if is_selected { "▎ " } else { "  " },
                    Style::default().fg(t.accent).bg(bg),
                ),
                Span::styled(badge, Style::default().fg(badge_color).bg(bg)),
                Span::styled(name_col, name_style),
                Span::styled(" ", Style::default().bg(bg)),
                Span::styled(server_col, Style::default().fg(t.text_muted).bg(bg)),
                Span::styled(" ".repeat(gap), Style::default().bg(bg)),
                Span::styled(
                    format!("{} ", right_tag),
                    Style::default()
                        .fg(if is_busy {
                            t.warning
                        } else if source.is_some() {
                            green
                        } else {
                            t.text_muted
                        })
                        .bg(bg),
                ),
            ]))
        })
        .collect();
    frame.render_widget(Paragraph::new(lines), chunks[2]);

    frame.render_widget(
        Paragraph::new("─".repeat(chunks[3].width as usize))
            .style(Style::default().fg(t.border).bg(t.bg_bar)),
        chunks[3],
    );

    let footer_text = if let Some(spec) = mgr.selected_spec() {
        if let Some(msg) = mgr.status_by_id.get(&spec.id) {
            format!(" {} ", msg)
        } else {
            format!(
                " {}  │  Enter: Install  Ctrl+E: lsp.json  Ctrl+D: Remove  Ctrl+R: Reload",
                spec.extensions_label()
            )
        }
    } else {
        " No matching servers  │  Ctrl+E: Add custom server in lsp.json  │  Esc: Close".to_string()
    };
    let clipped: String = footer_text.chars().take(chunks[4].width as usize).collect();
    frame.render_widget(
        Paragraph::new(clipped).style(Style::default().fg(t.text_muted).bg(t.bg_bar)),
        chunks[4],
    );

    let cursor_x = chunks[0].x + 3 + cursor_x_off;
    frame.set_cursor_position((cursor_x, chunks[0].y));
}
