use crate::app::{App, Focus, SidebarTab};
use crate::icons;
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
    let is_focused = app.focus == Focus::Sidebar && app.sidebar_tab == SidebarTab::Search;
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
            Constraint::Length(1),
            Constraint::Length(1),
            Constraint::Min(1),
        ])
        .split(inner);

    let header = Paragraph::new(Line::from(vec![
        Span::styled(
            " \u{f002} ",
            Style::default().fg(if is_focused { t.accent } else { t.text_muted }),
        ),
        Span::styled(
            "SEARCH",
            Style::default()
                .fg(t.text_main)
                .add_modifier(Modifier::BOLD),
        ),
    ]))
    .style(Style::default().bg(t.bg_bar));
    frame.render_widget(header, chunks[0]);

    let input_width = chunks[1].width.saturating_sub(7) as usize;
    let (query_visible, cursor_x_off) = app
        .project_search_input
        .visible_slice(input_width.max(1));
    let query_pad = input_width.saturating_sub(str_display_width(&query_visible));

    let case_style = if app.project_search.case_sensitive {
        Style::default()
            .bg(t.accent)
            .fg(t.bg_bar)
            .add_modifier(Modifier::BOLD)
    } else {
        Style::default().bg(t.bg_surface).fg(t.text_muted)
    };

    let input_line = Line::from(vec![
        Span::styled(" › ", Style::default().fg(t.accent).bg(t.bg_surface)),
        Span::styled(
            format!("{}{}", query_visible, " ".repeat(query_pad)),
            Style::default().fg(t.text_main).bg(t.bg_surface),
        ),
        Span::styled(" Aa ", case_style),
    ]);
    frame.render_widget(Paragraph::new(input_line), chunks[1]);

    // Record clickable hitboxes for search input and Aa toggle
    let btn_w = 4u16.min(chunks[1].width);
    app.layout.project_search_input = Rect::new(
        chunks[1].x,
        chunks[1].y,
        chunks[1].width.saturating_sub(btn_w),
        1,
    );
    app.layout.project_search_case_btn = Rect::new(
        chunks[1].x + chunks[1].width.saturating_sub(btn_w),
        chunks[1].y,
        btn_w,
        1,
    );

    let summary_text = if app.project_search.query.is_empty() {
        " Type to search workspace".to_string()
    } else if app.project_search.results.is_empty() {
        " No results found".to_string()
    } else if app.project_search.truncated {
        format!(
            " {}+ results in {} files (truncated)",
            app.project_search.results.len(),
            app.project_search.file_count
        )
    } else {
        format!(
            " {} results in {} files",
            app.project_search.results.len(),
            app.project_search.file_count
        )
    };
    frame.render_widget(
        Paragraph::new(Line::from(Span::styled(
            summary_text,
            Style::default().fg(t.text_muted),
        ))),
        chunks[2],
    );

    let list_area = chunks[3];
    app.layout.search_list = list_area;

    // Each match occupies 2 rows: file path + line preview.
    let items_per_page = (list_area.height as usize / 2).max(1);
    app.project_search.adjust_scroll(items_per_page);

    let width = list_area.width as usize;
    let mut lines = Vec::new();

    for (i, m) in app
        .project_search
        .results
        .iter()
        .enumerate()
        .skip(app.project_search.scroll_y)
        .take(items_per_page)
    {
        let is_selected = i == app.project_search.selected;
        let bg = if is_selected {
            t.bg_surface
        } else {
            Color::Reset
        };

        let (glyph, glyph_color) = icons::file_icon(&m.path);
        let loc = format!(":{}", m.row + 1);
        let avail_path = width.saturating_sub(4 + loc.len());
        let rel_short: String = m.rel_path.chars().take(avail_path).collect();
        let path_pad = avail_path.saturating_sub(str_display_width(&rel_short));

        lines.push(Line::from(vec![
            Span::styled(
                if is_selected { "▎" } else { " " },
                Style::default().fg(t.accent).bg(bg),
            ),
            Span::styled(
                format!(" {} ", glyph),
                Style::default().fg(glyph_color).bg(bg),
            ),
            Span::styled(
                rel_short,
                Style::default()
                    .fg(if is_selected && is_focused {
                        t.accent
                    } else {
                        t.text_main
                    })
                    .bg(bg)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(loc, Style::default().fg(t.text_muted).bg(bg)),
            Span::styled(" ".repeat(path_pad), Style::default().bg(bg)),
        ]));

        let preview_avail = width.saturating_sub(3);
        let mut preview_spans = vec![Span::styled("   ", Style::default().bg(bg))];
        let preview_chars: Vec<char> = m.preview.chars().take(preview_avail).collect();
        let m_start = m.preview_match_col;
        let m_end = m_start + m.match_len;

        let mut idx = 0;
        while idx < preview_chars.len() {
            let hit = idx >= m_start && idx < m_end;
            let start_i = idx;
            idx += 1;
            while idx < preview_chars.len() && (idx >= m_start && idx < m_end) == hit {
                idx += 1;
            }
            let chunk: String = preview_chars[start_i..idx].iter().collect();
            let style = if hit {
                Style::default()
                    .fg(t.text_main)
                    .bg(t.bg_match_active)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(t.text_muted).bg(bg)
            };
            preview_spans.push(Span::styled(chunk, style));
        }

        let preview_w: usize = preview_chars
            .iter()
            .map(|&c| crate::layout::char_display_width(c))
            .sum();
        let preview_pad = preview_avail.saturating_sub(preview_w);
        if preview_pad > 0 {
            preview_spans.push(Span::styled(" ".repeat(preview_pad), Style::default().bg(bg)));
        }
        lines.push(Line::from(preview_spans));
    }

    frame.render_widget(Paragraph::new(lines), list_area);

    if is_focused && !app.has_overlay() && app.search.is_none() {
        let cursor_x = chunks[1].x + 3 + cursor_x_off;
        let cursor_y = chunks[1].y;
        frame.set_cursor_position((cursor_x, cursor_y));
    }
}
