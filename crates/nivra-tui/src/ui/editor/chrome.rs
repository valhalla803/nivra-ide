use crate::app::{App, SearchBar, SearchField};
use crate::icons;
use crate::layout::{str_display_width, TabHit, UiLayout};
use crate::theme;
use ratatui::{
    layout::Rect,
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::Paragraph,
    Frame,
};

pub(super) fn render_search_bar(
    frame: &mut Frame,
    bar: &mut SearchBar,
    layout: &mut UiLayout,
    area: Rect,
) {
    let t = theme::current();
    let field_width = (area.width / 3).clamp(16, 36) as usize;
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

    let (find_visible, find_cx) = bar.find_input.visible_slice(field_width.max(1));
    let find_pad = field_width.saturating_sub(str_display_width(&find_visible));

    let find_line = Line::from(vec![
        Span::styled(
            " Find    ",
            Style::default()
                .fg(if find_active { t.accent } else { t.text_muted })
                .bg(t.bg_bar),
        ),
        Span::styled(
            format!("{}{}", find_visible, " ".repeat(find_pad)),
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
                    t.error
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

    layout.search_find_input = Rect::new(area.x + 9, area.y, field_width as u16, 1);
    layout.search_case_btn = Rect::new(area.x + 9 + field_width as u16 + 2, area.y, 4, 1);

    let mut lines = vec![find_line];
    let mut replace_cx = 0u16;

    if bar.show_replace && area.height >= 2 {
        let (replace_visible, rcx) = bar.replace_input.visible_slice(field_width.max(1));
        replace_cx = rcx;
        let replace_pad = field_width.saturating_sub(str_display_width(&replace_visible));

        let replace_line = Line::from(vec![
            Span::styled(
                " Replace ",
                Style::default()
                    .fg(if replace_active {
                        t.accent
                    } else {
                        t.text_muted
                    })
                    .bg(t.bg_bar),
            ),
            Span::styled(
                format!("{}{}", replace_visible, " ".repeat(replace_pad)),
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
        layout.search_replace_input = Rect::new(area.x + 9, area.y + 1, field_width as u16, 1);
    }

    frame.render_widget(
        Paragraph::new(lines).style(Style::default().bg(t.bg_bar)),
        area,
    );

    let (cursor_y, cx_off) = match bar.active_field {
        SearchField::Find => (area.y, find_cx),
        SearchField::Replace if bar.show_replace => (area.y + 1, replace_cx),
        _ => (area.y, find_cx),
    };
    let cursor_x = area.x + 9 + cx_off;
    if cursor_x < area.x + area.width && cursor_y < area.y + area.height {
        frame.set_cursor_position((cursor_x, cursor_y));
    }
}

pub(super) fn render_tabs(frame: &mut Frame, app: &mut App, area: Rect) {
    let t = theme::current();
    if area.width == 0 || area.height == 0 {
        app.layout.tabs.clear();
        return;
    }

    let tab_count = app.workspace.buffers.len();
    if tab_count == 0 {
        app.layout.tabs.clear();
        return;
    }

    // Precompute each tab's display width
    let tab_widths: Vec<usize> = app
        .workspace
        .buffers
        .iter()
        .map(|buf| {
            let glyph = match &buf.file_path {
                Some(path) => icons::file_icon(path).0,
                None => icons::default_file_icon().0.to_string(),
            };
            let glyph_w = str_display_width(&glyph).max(1);
            let name_w = str_display_width(&buf.display_name());
            let dirty_w = if buf.is_dirty { 2 } else { 0 };
            // "▎" (1) + " g " (glyph_w + 2) + "name " (name_w + 1) + dirty + "× " (2) + "│" (1)
            1 + glyph_w + 2 + name_w + 1 + dirty_w + 2 + 1
        })
        .collect();

    let total_w: usize = tab_widths.iter().sum();
    let avail_w = area.width as usize;

    // Ensure active tab is visible by adjusting tab_scroll_x (tab index offset)
    if app.tab_scroll_x >= tab_count {
        app.tab_scroll_x = 0;
    }
    if total_w <= avail_w {
        app.tab_scroll_x = 0;
    } else {
        if app.workspace.active < app.tab_scroll_x {
            app.tab_scroll_x = app.workspace.active;
        }
        // Advance tab_scroll_x if active tab doesn't fit in the visible window
        loop {
            let left_ind = if app.tab_scroll_x > 0 { 2 } else { 0 };
            let budget = avail_w.saturating_sub(left_ind + 2); // reserve 2 for right ' ›'
            let mut used = 0usize;
            let mut active_fits = false;
            for i in app.tab_scroll_x..tab_count {
                used += tab_widths[i];
                if i == app.workspace.active {
                    active_fits = used <= budget || i == app.tab_scroll_x;
                    break;
                }
            }
            if active_fits || app.tab_scroll_x >= app.workspace.active {
                break;
            }
            app.tab_scroll_x += 1;
        }
    }

    let mut spans = Vec::new();
    let mut hits = Vec::new();
    let mut cur_x = area.x;
    let right_limit = area.x + area.width;

    if app.tab_scroll_x > 0 && cur_x + 2 <= right_limit {
        spans.push(Span::styled(
            "‹ ",
            Style::default()
                .fg(t.accent)
                .bg(t.bg_bar)
                .add_modifier(Modifier::BOLD),
        ));
        cur_x += 2;
    }

    let mut overflow_right = false;
    for (idx, buf) in app.workspace.buffers.iter().enumerate().skip(app.tab_scroll_x) {
        let tw = tab_widths[idx] as u16;
        // Reserve 2 cols for right overflow indicator if more tabs follow
        let reserve = if idx + 1 < tab_count { 2 } else { 0 };
        if cur_x + tw + reserve > right_limit && idx != app.tab_scroll_x {
            overflow_right = true;
            break;
        }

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

        let end_x = cur_x.min(right_limit);
        hits.push(TabHit {
            idx,
            start_x,
            end_x,
            close_x,
        });

        spans.push(Span::styled(
            "│",
            Style::default().fg(t.border).bg(t.bg_bar),
        ));
        cur_x = cur_x.saturating_add(1);
    }

    if overflow_right {
        spans.push(Span::styled(
            " ›",
            Style::default()
                .fg(t.accent)
                .bg(t.bg_bar)
                .add_modifier(Modifier::BOLD),
        ));
    }

    app.layout.tabs = hits;
    frame.render_widget(
        Paragraph::new(Line::from(spans)).style(Style::default().bg(t.bg_bar)),
        area,
    );
}
