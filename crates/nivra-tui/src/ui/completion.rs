use crate::app::App;
use crate::layout::{char_display_width, line_visual_col, str_display_width};
use crate::theme;
use nivra_lsp::CompletionKind;
use ratatui::{
    layout::Rect,
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Clear, Paragraph},
    Frame,
};

pub fn render(frame: &mut Frame, app: &mut App) {
    let Some(popup) = app.completion.as_mut() else {
        return;
    };
    if popup.filtered.is_empty() {
        return;
    }

    let t = theme::current();
    let area = frame.area();
    if area.width < 6 || area.height < 3 {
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

    let max_visible = 8usize.min(area.height.saturating_sub(2) as usize);
    if max_visible == 0 {
        return;
    }
    let visible_rows = popup.filtered.len().min(max_visible);
    popup.adjust_scroll(visible_rows);

    let box_height = ((visible_rows as u16) + 2).min(area.height);
    let box_width = 46u16.min(area.width.saturating_sub(2));
    if box_width < 4 || box_height < 3 {
        return;
    }

    let x = cursor_x
        .max(area.x)
        .min(area.x + area.width.saturating_sub(box_width));
    let space_below = (area.y + area.height).saturating_sub(cursor_y + 1);
    let y = if space_below >= box_height {
        cursor_y + 1
    } else {
        cursor_y
            .saturating_sub(box_height)
            .max(area.y)
            .min(area.y + area.height.saturating_sub(box_height))
    };

    let rect = Rect {
        x,
        y,
        width: box_width,
        height: box_height,
    };
    app.layout.completion_popup = rect;

    frame.render_widget(Clear, rect);

    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(t.accent))
        .style(Style::default().bg(t.bg_bar));

    let inner = block.inner(rect);
    frame.render_widget(block, rect);

    let inner_width = inner.width as usize;
    let lines: Vec<Line> = popup
        .filtered
        .iter()
        .enumerate()
        .skip(popup.scroll_y)
        .take(visible_rows)
        .map(|(vis_idx, &item_idx)| {
            let item = &popup.items[item_idx];
            let is_selected = vis_idx == popup.selected;
            let bg = if is_selected { t.bg_surface } else { t.bg_bar };
            let (icon, icon_color) = kind_icon(item.kind);

            let mut label_style = Style::default()
                .fg(if is_selected { t.accent } else { t.text_main })
                .bg(bg);
            if is_selected {
                label_style = label_style.add_modifier(Modifier::BOLD);
            }

            let prefix_cols = 3; // "▎" (1) + icon (1) + " " (1)
            let avail = inner_width.saturating_sub(prefix_cols);
            let label = truncate_to_width(&item.label, avail);
            let label_w = str_display_width(&label);

            let mut spans = vec![
                Span::styled(
                    if is_selected { "▎" } else { " " },
                    Style::default().fg(t.accent).bg(bg),
                ),
                Span::styled(format!("{} ", icon), Style::default().fg(icon_color).bg(bg)),
                Span::styled(label, label_style),
            ];

            let rem = avail.saturating_sub(label_w);
            if let Some(detail) = &item.detail {
                if rem > 3 {
                    let detail_max = rem - 2;
                    let detail_short = truncate_to_width(detail, detail_max);
                    let detail_w = str_display_width(&detail_short);
                    let gap = rem.saturating_sub(detail_w);
                    spans.push(Span::styled(" ".repeat(gap), Style::default().bg(bg)));
                    spans.push(Span::styled(
                        detail_short,
                        Style::default().fg(t.text_muted).bg(bg),
                    ));
                } else if rem > 0 {
                    spans.push(Span::styled(" ".repeat(rem), Style::default().bg(bg)));
                }
            } else if rem > 0 {
                spans.push(Span::styled(" ".repeat(rem), Style::default().bg(bg)));
            }

            Line::from(spans)
        })
        .collect();

    frame.render_widget(Paragraph::new(lines), inner);
}

fn truncate_to_width(s: &str, max_width: usize) -> String {
    let mut out = String::new();
    let mut w = 0usize;
    for c in s.chars() {
        let cw = char_display_width(c);
        if w + cw > max_width {
            break;
        }
        out.push(c);
        w += cw;
    }
    out
}

fn kind_icon(kind: CompletionKind) -> (&'static str, Color) {
    match kind {
        CompletionKind::Method | CompletionKind::Function => ("ƒ", Color::Rgb(137, 180, 250)),
        CompletionKind::Field => ("●", Color::Rgb(148, 226, 213)),
        CompletionKind::Variable => ("v", Color::Rgb(205, 214, 244)),
        CompletionKind::Struct => ("S", Color::Rgb(249, 226, 175)),
        CompletionKind::Enum => ("E", Color::Rgb(250, 179, 135)),
        CompletionKind::Trait => ("T", Color::Rgb(203, 166, 247)),
        CompletionKind::Module => ("M", Color::Rgb(166, 227, 161)),
        CompletionKind::Keyword => ("k", Color::Rgb(243, 139, 168)),
        CompletionKind::Constant => ("C", Color::Rgb(250, 179, 135)),
        CompletionKind::Other => ("·", Color::Rgb(166, 173, 200)),
    }
}
