use crate::app::App;
use crate::layout::{char_display_width, line_visual_col, str_display_width};
use crate::theme;
use ratatui::{
    layout::Rect,
    style::{Modifier, Style},
    text::Line,
    widgets::{Block, BorderType, Borders, Clear, Paragraph},
    Frame,
};

pub fn render(frame: &mut Frame, app: &mut App) {
    let Some(contents) = app.hover.as_ref().map(|h| h.contents.clone()) else {
        return;
    };

    let t = theme::current();
    let area = frame.area();
    if area.width < 10 || area.height < 3 {
        return;
    }

    let editor_rect = app.layout.editor_text;
    let editor = app.workspace.active();
    let cursor_vis_col = editor
        .buffer
        .get_line(editor.cursor_row)
        .map(|l| line_visual_col(&l.to_string(), editor.cursor_col))
        .unwrap_or(0);

    let cursor_x = editor_rect.x
        + app.layout.gutter_width
        + cursor_vis_col.saturating_sub(editor.scroll_x) as u16;
    let cursor_y = editor_rect.y + editor.cursor_row.saturating_sub(editor.scroll_y) as u16;

    let max_width = 64u16.min(area.width.saturating_sub(4));
    if max_width < 8 {
        return;
    }
    let inner_max_w = max_width.saturating_sub(2) as usize;
    if inner_max_w == 0 {
        return;
    }

    let wrapped_lines = word_wrap_lines(&contents, inner_max_w);
    if wrapped_lines.is_empty() {
        return;
    }

    let max_visible = 12usize.min(area.height.saturating_sub(2) as usize);
    if max_visible == 0 {
        return;
    }
    let total_lines = wrapped_lines.len();
    let visible_lines = total_lines.min(max_visible);
    let max_scroll = total_lines.saturating_sub(visible_lines);
    if app.hover_scroll > max_scroll {
        app.hover_scroll = max_scroll;
    }

    let box_height = ((visible_lines as u16) + 2).min(area.height);
    let widest = wrapped_lines
        .iter()
        .skip(app.hover_scroll)
        .take(visible_lines)
        .map(|l| str_display_width(l) as u16)
        .max()
        .unwrap_or(16);
    let min_width = 22u16.min(max_width);
    let box_width = (widest + 4).clamp(min_width, max_width);

    let x = cursor_x
        .max(area.x)
        .min((area.x + area.width).saturating_sub(box_width));
    let y = if cursor_y >= area.y + box_height {
        cursor_y - box_height
    } else {
        (cursor_y + 1)
            .max(area.y)
            .min((area.y + area.height).saturating_sub(box_height))
    };

    let rect = Rect {
        x,
        y,
        width: box_width,
        height: box_height,
    };
    app.layout.hover_popup = rect;

    frame.render_widget(Clear, rect);

    let title = if total_lines > visible_lines {
        let has_above = app.hover_scroll > 0;
        let has_below = app.hover_scroll + visible_lines < total_lines;
        match (has_above, has_below) {
            (true, true) => " Hover ↑↓ PgUp/PgDn ",
            (false, true) => " Hover ↓ more (PgDn) ",
            (true, false) => " Hover ↑ (PgUp) ",
            (false, false) => " Hover ",
        }
    } else {
        " Hover "
    };

    let block = Block::default()
        .title(title)
        .title_style(Style::default().fg(t.accent).add_modifier(Modifier::BOLD))
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(t.border))
        .style(Style::default().bg(t.bg_bar));

    let inner = block.inner(rect);
    frame.render_widget(block, rect);

    let lines: Vec<Line> = wrapped_lines
        .into_iter()
        .skip(app.hover_scroll)
        .take(visible_lines)
        .map(Line::from)
        .collect();

    frame.render_widget(
        Paragraph::new(lines).style(Style::default().fg(t.text_main).bg(t.bg_bar)),
        inner,
    );
}

fn word_wrap_lines(contents: &str, max_w: usize) -> Vec<String> {
    let mut out = Vec::new();
    for raw_line in contents.lines() {
        if raw_line.is_empty() {
            out.push(String::new());
            continue;
        }
        if str_display_width(raw_line) <= max_w {
            out.push(raw_line.to_string());
            continue;
        }
        let mut cur = String::new();
        let mut cur_w = 0usize;
        for word in raw_line.split_inclusive(' ') {
            let ww = str_display_width(word);
            if cur_w + ww <= max_w {
                cur.push_str(word);
                cur_w += ww;
            } else if ww <= max_w {
                if !cur.is_empty() {
                    out.push(cur.trim_end().to_string());
                }
                cur = word.to_string();
                cur_w = ww;
            } else {
                // Single token wider than max_w: break by character
                if !cur.is_empty() {
                    out.push(cur.trim_end().to_string());
                    cur.clear();
                    cur_w = 0;
                }
                for ch in word.chars() {
                    let cw = char_display_width(ch);
                    if cur_w + cw > max_w && !cur.is_empty() {
                        out.push(std::mem::take(&mut cur));
                        cur_w = 0;
                    }
                    cur.push(ch);
                    cur_w += cw;
                }
            }
        }
        if !cur.is_empty() {
            out.push(cur.trim_end().to_string());
        }
    }
    out
}