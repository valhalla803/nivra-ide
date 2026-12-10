use crate::app::App;
use crate::layout::line_visual_col;
use crate::theme;
use ratatui::{
    layout::Rect,
    style::{Modifier, Style},
    text::Line,
    widgets::{Block, BorderType, Borders, Clear, Paragraph},
    Frame,
};

pub fn render(frame: &mut Frame, app: &App) {
    let Some(info) = &app.hover else {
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

    let max_width = 58u16.min(area.width.saturating_sub(4));
    if max_width < 6 {
        return;
    }
    let inner_max_w = max_width.saturating_sub(2) as usize;
    if inner_max_w == 0 {
        return;
    }

    let mut wrapped_lines: Vec<String> = Vec::new();
    for line in info.contents.lines() {
        if line.is_empty() {
            wrapped_lines.push(String::new());
            continue;
        }
        let mut cur = String::new();
        for ch in line.chars() {
            cur.push(ch);
            if cur.chars().count() >= inner_max_w {
                wrapped_lines.push(cur);
                cur = String::new();
            }
        }
        if !cur.is_empty() {
            wrapped_lines.push(cur);
        }
    }

    if wrapped_lines.is_empty() {
        return;
    }

    let max_visible = 8usize.min(area.height.saturating_sub(2) as usize);
    if max_visible == 0 {
        return;
    }
    let visible_lines = wrapped_lines.len().min(max_visible);
    let box_height = ((visible_lines as u16) + 2).min(area.height);
    let widest = wrapped_lines
        .iter()
        .take(visible_lines)
        .map(|l| l.chars().count() as u16)
        .max()
        .unwrap_or(16);
    let min_width = 18u16.min(max_width);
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

    frame.render_widget(Clear, rect);

    let block = Block::default()
        .title(" Hover ")
        .title_style(Style::default().fg(t.accent).add_modifier(Modifier::BOLD))
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(t.border))
        .style(Style::default().bg(t.bg_bar));

    let inner = block.inner(rect);
    frame.render_widget(block, rect);

    let lines: Vec<Line> = wrapped_lines
        .into_iter()
        .take(visible_lines)
        .map(Line::from)
        .collect();

    frame.render_widget(
        Paragraph::new(lines).style(Style::default().fg(t.text_main).bg(t.bg_bar)),
        inner,
    );
}