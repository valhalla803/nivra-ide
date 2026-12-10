use crate::app::App;
use crate::icons;
use crate::layout::{char_display_width, str_display_width};
use crate::theme;
use ratatui::{
    layout::{Constraint, Direction, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Clear, Paragraph},
    Frame,
};

pub fn render(frame: &mut Frame, app: &mut App) {
    let Some(finder) = app.finder.as_mut() else {
        return;
    };
    let t = theme::current();

    let area = frame.area();
    let popup_width = (area.width * 60 / 100)
        .clamp(44, 80)
        .min(area.width.saturating_sub(4));
    let popup_height = (area.height * 60 / 100)
        .clamp(10, 22)
        .min(area.height.saturating_sub(4));

    let popup = Rect {
        x: area.x + (area.width.saturating_sub(popup_width)) / 2,
        y: area.y + (area.height.saturating_sub(popup_height)) / 4,
        width: popup_width,
        height: popup_height,
    };
    app.layout.finder_popup = popup;

    frame.render_widget(Clear, popup);

    let title = format!(" Find File ({}/{}) ", finder.matches.len(), finder.entries.len());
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
        ])
        .split(inner);

    let input_width = chunks[0].width.saturating_sub(3) as usize;
    let (visible_query, cursor_x_off) = app.finder_input.visible_slice(input_width.max(1));
    let pad = input_width.saturating_sub(str_display_width(&visible_query));

    let input_line = Line::from(vec![
        Span::styled(" \u{f002} ", Style::default().fg(t.accent).bg(t.bg_surface)),
        Span::styled(
            format!("{}{}", visible_query, " ".repeat(pad)),
            Style::default().fg(t.text_main).bg(t.bg_surface),
        ),
    ]);
    frame.render_widget(Paragraph::new(input_line), chunks[0]);

    let separator = "─".repeat(chunks[1].width as usize);
    frame.render_widget(
        Paragraph::new(separator).style(Style::default().fg(t.border).bg(t.bg_bar)),
        chunks[1],
    );

    let list_area = chunks[2];
    app.layout.finder_list = list_area;
    let view_height = list_area.height as usize;
    finder.adjust_scroll(view_height);

    let width = list_area.width as usize;
    let lines: Vec<Line> = if finder.matches.is_empty() {
        vec![Line::from(Span::styled(
            "   No matching files",
            Style::default().fg(t.text_muted),
        ))]
    } else {
        finder
            .matches
            .iter()
            .enumerate()
            .skip(finder.scroll_y)
            .take(view_height)
            .map(|(i, m)| {
                let entry = &finder.entries[m.entry_idx];
                let is_selected = i == finder.selected;
                let bg = if is_selected { t.bg_surface } else { t.bg_bar };

                let (glyph, glyph_color) = icons::file_icon(&entry.abs_path);
                let mut spans = vec![
                    Span::styled(
                        if is_selected { "▎ " } else { "  " },
                        Style::default().fg(t.accent).bg(bg),
                    ),
                    Span::styled(
                        format!("{} ", glyph),
                        Style::default().fg(glyph_color).bg(bg),
                    ),
                ];

                let available = width.saturating_sub(4);
                let path_chars: Vec<char> = entry.rel_path.chars().collect();
                let total_w = str_display_width(&entry.rel_path);

                // Left-elide long paths so the filename is always visible
                let (start_idx, elided) = if total_w > available && available > 1 {
                    let mut tail_w = 0usize;
                    let mut idx = path_chars.len();
                    let budget = available - 1; // reserve 1 col for '…'
                    while idx > 0 {
                        let cw = char_display_width(path_chars[idx - 1]);
                        if tail_w + cw > budget {
                            break;
                        }
                        tail_w += cw;
                        idx -= 1;
                    }
                    (idx, true)
                } else {
                    (0, false)
                };

                let mut shown = 0usize;
                if elided {
                    spans.push(Span::styled("…", Style::default().fg(t.text_muted).bg(bg)));
                    shown += 1;
                }

                for (ci, &ch) in path_chars.iter().enumerate().skip(start_idx) {
                    let cw = char_display_width(ch);
                    if shown + cw > available {
                        break;
                    }
                    let is_hit = m.matched_indices.contains(&ci);
                    let mut style = Style::default()
                        .fg(if is_hit {
                            t.accent
                        } else if is_selected {
                            t.text_main
                        } else {
                            t.text_muted
                        })
                        .bg(bg);

                    if is_hit || is_selected {
                        style = style.add_modifier(Modifier::BOLD);
                    }

                    spans.push(Span::styled(ch.to_string(), style));
                    shown += cw;
                }

                let pad = available.saturating_sub(shown);
                if pad > 0 {
                    spans.push(Span::styled(" ".repeat(pad), Style::default().bg(bg)));
                }

                Line::from(spans)
            })
            .collect()
    };

    frame.render_widget(Paragraph::new(lines), list_area);

    let cursor_x = chunks[0].x + 3 + cursor_x_off;
    let cursor_y = chunks[0].y;
    frame.set_cursor_position((cursor_x, cursor_y));
}
