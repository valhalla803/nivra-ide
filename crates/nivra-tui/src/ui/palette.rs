use crate::app::App;
use crate::commands::COMMANDS;
use crate::theme;
use ratatui::{
    layout::{Constraint, Direction, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Clear, Paragraph},
    Frame,
};

pub fn render(frame: &mut Frame, app: &mut App) {
    let Some(palette) = app.palette.as_mut() else {
        return;
    };
    let t = theme::current();

    let area = frame.area();
    let popup_width = (area.width * 55 / 100)
        .clamp(44, 72)
        .min(area.width.saturating_sub(4));
    let popup_height = (palette.filtered.len() as u16 + 5)
        .clamp(6, 16)
        .min(area.height.saturating_sub(4));

    let popup = Rect {
        x: area.x + (area.width.saturating_sub(popup_width)) / 2,
        y: area.y + (area.height.saturating_sub(popup_height)) / 5,
        width: popup_width,
        height: popup_height,
    };

    frame.render_widget(Clear, popup);

    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(t.accent))
        .style(Style::default().bg(t.bg_bar))
        .title(Span::styled(
            " Command Palette ",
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

    let input_line = Line::from(vec![
        Span::styled(" > ", Style::default().fg(t.accent).bg(t.bg_surface)),
        Span::styled(
            format!(
                "{:<width$}",
                palette.query,
                width = chunks[0].width.saturating_sub(3) as usize
            ),
            Style::default().fg(t.text_main).bg(t.bg_surface),
        ),
    ]);
    frame.render_widget(Paragraph::new(input_line), chunks[0]);

    frame.render_widget(
        Paragraph::new("─".repeat(chunks[1].width as usize))
            .style(Style::default().fg(t.border).bg(t.bg_bar)),
        chunks[1],
    );

    let width = chunks[2].width as usize;
    let view_height = chunks[2].height as usize;
    palette.adjust_scroll(view_height);

    let lines: Vec<Line> = palette
        .filtered
        .iter()
        .enumerate()
        .skip(palette.scroll_y)
        .take(view_height)
        .map(|(i, &cmd_idx)| {
            let cmd = &COMMANDS[cmd_idx];
            let is_selected = i == palette.selected;
            let bg = if is_selected { t.bg_surface } else { t.bg_bar };
            let fg = if is_selected { t.accent } else { t.text_main };

            let shortcut_len = cmd.shortcut.len();
            let left_len = 2 + cmd.label.len();
            let gap = width.saturating_sub(left_len + shortcut_len + 1);

            Line::from(vec![
                Span::styled(
                    if is_selected { "▎ " } else { "  " },
                    Style::default().fg(t.accent).bg(bg),
                ),
                Span::styled(
                    cmd.label,
                    Style::default()
                        .fg(fg)
                        .bg(bg)
                        .add_modifier(if is_selected {
                            Modifier::BOLD
                        } else {
                            Modifier::empty()
                        }),
                ),
                Span::styled(" ".repeat(gap), Style::default().bg(bg)),
                Span::styled(
                    format!("{} ", cmd.shortcut),
                    Style::default().fg(t.text_muted).bg(bg),
                ),
            ])
        })
        .collect();

    frame.render_widget(Paragraph::new(lines), chunks[2]);

    let cursor_x = chunks[0].x
        + 3
        + (palette.query.chars().count() as u16).min(chunks[0].width.saturating_sub(4));
    frame.set_cursor_position((cursor_x, chunks[0].y));
}
