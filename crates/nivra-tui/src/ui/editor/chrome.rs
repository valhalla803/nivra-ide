use crate::app::{App, SearchBar, SearchField};
use crate::icons;
use crate::layout::{str_display_width, TabHit};
use crate::theme;
use ratatui::{
    layout::Rect,
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::Paragraph,
    Frame,
};

pub(super) fn render_search_bar(frame: &mut Frame, bar: &SearchBar, area: Rect) {
    let t = theme::current();
    let field_width = (area.width / 3).clamp(18, 36) as usize;
    let find_active = bar.active_field == SearchField::Find;
    let replace_active = bar.active_field == SearchField::Replace;

    let count_text = if bar.state.query.is_empty() {
        String::new()
    } else if bar.state.matches.is_empty() {
        "No results".to_string()
    } else {
        format!(
            "{}/{}",
            bar.state.current.unwrap_or(0) + 1,
            bar.state.matches.len()
        )
    };

    let case_style = if bar.state.case_sensitive {
        Style::default()
            .bg(t.accent)
            .fg(t.bg_bar)
            .add_modifier(Modifier::BOLD)
    } else {
        Style::default().bg(t.bg_bar).fg(t.text_muted)
    };

    let find_input: String = bar.state.query.chars().take(field_width).collect();
    let find_line = Line::from(vec![
        Span::styled(
            " Find    ",
            Style::default()
                .fg(if find_active { t.accent } else { t.text_muted })
                .bg(t.bg_bar),
        ),
        Span::styled(
            format!("{:<width$}", find_input, width = field_width),
            Style::default()
                .fg(t.text_main)
                .bg(if find_active { t.bg_surface } else { t.bg_bar }),
        ),
        Span::styled("  ", Style::default().bg(t.bg_bar)),
        Span::styled(" Aa ", case_style),
        Span::styled(
            format!("  {:>10}", count_text),
            Style::default()
                .fg(if !bar.state.query.is_empty() && bar.state.matches.is_empty() {
                    Color::Rgb(243, 139, 168)
                } else {
                    t.text_muted
                })
                .bg(t.bg_bar),
        ),
        Span::styled(
            "   Tab Replace  Alt+C Case  Esc Close",
            Style::default().fg(t.text_muted).bg(t.bg_bar),
        ),
    ]);

    let mut lines = vec![find_line];

    if bar.show_replace {
        let replace_input: String = bar.state.replace.chars().take(field_width).collect();
        let replace_line = Line::from(vec![
            Span::styled(
                " Replace ",
                Style::default()
                    .fg(if replace_active { t.accent } else { t.text_muted })
                    .bg(t.bg_bar),
            ),
            Span::styled(
                format!("{:<width$}", replace_input, width = field_width),
                Style::default()
                    .fg(t.text_main)
                    .bg(if replace_active {
                        t.bg_surface
                    } else {
                        t.bg_bar
                    }),
            ),
            Span::styled(
                "  Enter Replace  Alt+A Replace All",
                Style::default().fg(t.text_muted).bg(t.bg_bar),
            ),
        ]);
        lines.push(replace_line);
    }

    frame.render_widget(
        Paragraph::new(lines).style(Style::default().bg(t.bg_bar)),
        area,
    );

    let (cursor_y, text_len) = match bar.active_field {
        SearchField::Find => (area.y, str_display_width(&bar.state.query)),
        SearchField::Replace if bar.show_replace => {
            (area.y + 1, str_display_width(&bar.state.replace))
        }
        _ => (area.y, str_display_width(&bar.state.query)),
    };
    let cursor_x = area.x + 9 + (text_len.min(field_width.saturating_sub(1))) as u16;
    if cursor_x < area.x + area.width && cursor_y < area.y + area.height {
        frame.set_cursor_position((cursor_x, cursor_y));
    }
}

pub(super) fn render_tabs(frame: &mut Frame, app: &mut App, area: Rect) {
    let t = theme::current();
    let mut spans = Vec::new();
    let mut hits = Vec::new();
    let mut cur_x = area.x;

    for (idx, buf) in app.workspace.buffers.iter().enumerate() {
        let is_active = idx == app.workspace.active;
        let bg = if is_active { t.bg_surface } else { t.bg_bar };
        let fg = if is_active { t.text_main } else { t.text_muted };

        let mut label_style = Style::default().fg(fg).bg(bg);
        if is_active {
            label_style = label_style.add_modifier(Modifier::BOLD);
        }

        let start_x = cur_x;

        spans.push(Span::styled(
            if is_active { "▎" } else { " " },
            Style::default().fg(t.accent).bg(bg),
        ));
        cur_x = cur_x.saturating_add(1);

        let (glyph, glyph_color) = match &buf.file_path {
            Some(path) => icons::file_icon(path),
            None => {
                let (g, c) = icons::default_file_icon();
                (g.to_string(), c)
            }
        };

        let glyph_w = str_display_width(&glyph).max(1) as u16;
        spans.push(Span::styled(
            format!(" {} ", glyph),
            Style::default().fg(glyph_color).bg(bg),
        ));
        cur_x = cur_x.saturating_add(glyph_w + 2);

        let name = buf.display_name();
        let name_len = str_display_width(&name) as u16;
        spans.push(Span::styled(format!("{} ", name), label_style));
        cur_x = cur_x.saturating_add(name_len + 1);

        if buf.is_dirty {
            spans.push(Span::styled("● ", Style::default().fg(t.dirty).bg(bg)));
            cur_x = cur_x.saturating_add(2);
        }

        let close_x = cur_x;
        spans.push(Span::styled("× ", Style::default().fg(t.text_muted).bg(bg)));
        cur_x = cur_x.saturating_add(2);

        let end_x = cur_x;
        hits.push(TabHit {
            idx,
            start_x,
            end_x,
            close_x,
        });

        spans.push(Span::styled("│", Style::default().fg(t.border).bg(t.bg_bar)));
        cur_x = cur_x.saturating_add(1);
    }

    app.layout.tabs = hits;
    frame.render_widget(
        Paragraph::new(Line::from(spans)).style(Style::default().bg(t.bg_bar)),
        area,
    );
}
