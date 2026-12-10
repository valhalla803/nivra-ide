use crate::app::{App, ModalKind};
use crate::theme;
use ratatui::{
    layout::Rect,
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Clear, Paragraph},
    Frame,
};

pub fn render(frame: &mut Frame, app: &App) {
    let Some(modal) = &app.modal else {
        return;
    };
    let t = theme::current();

    let (title, hint) = match &modal.kind {
        ModalKind::GoToLine => (" Go to Line ", "Enter line number  ·  Esc cancel".to_string()),
        ModalKind::RenameSymbol { old_word } => (
            " Rename Symbol ",
            format!("Renaming '{}' in current file  ·  Enter apply", old_word),
        ),
    };

    let area = frame.area();
    let popup_width = 48u16.min(area.width.saturating_sub(4));
    let popup_height = (if modal.error.is_some() { 5u16 } else { 4u16 }).min(area.height);
    if popup_width < 4 || popup_height < 3 {
        return;
    }

    let popup = Rect {
        x: area.x + (area.width.saturating_sub(popup_width)) / 2,
        y: area.y + (area.height.saturating_sub(popup_height)) / 4,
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
            title,
            Style::default().fg(t.accent).add_modifier(Modifier::BOLD),
        ));

    let inner = block.inner(popup);
    frame.render_widget(block, popup);

    let input_width = inner.width.saturating_sub(3) as usize;
    let mut lines = vec![
        Line::from(vec![
            Span::styled(" › ", Style::default().fg(t.accent).bg(t.bg_surface)),
            Span::styled(
                format!("{:<width$}", modal.input, width = input_width),
                Style::default().fg(t.text_main).bg(t.bg_surface),
            ),
        ]),
        Line::from(Span::styled(
            format!(" {}", hint),
            Style::default().fg(t.text_muted).bg(t.bg_bar),
        )),
    ];

    if let Some(err) = &modal.error {
        lines.push(Line::from(Span::styled(
            format!(" {}", err),
            Style::default().fg(Color::Rgb(243, 139, 168)).bg(t.bg_bar),
        )));
    }

    frame.render_widget(Paragraph::new(lines), inner);

    if inner.width > 3 && inner.height > 0 {
        let cursor_x =
            inner.x + 3 + (modal.input.chars().count() as u16).min(inner.width.saturating_sub(4));
        frame.set_cursor_position((cursor_x, inner.y));
    }
}
