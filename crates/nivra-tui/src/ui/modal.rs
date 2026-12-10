use crate::app::{App, ModalKind};
use crate::layout::str_display_width;
use crate::theme;
use ratatui::{
    layout::Rect,
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Clear, Paragraph},
    Frame,
};

pub fn render(frame: &mut Frame, app: &mut App) {
    let Some(modal) = app.modal.as_mut() else {
        return;
    };
    let t = theme::current();

    let is_confirm = matches!(
        modal.kind,
        ModalKind::ConfirmQuit | ModalKind::ConfirmCloseTab { .. }
    );

    let (title, hint) = match &modal.kind {
        ModalKind::GoToLine => (" Go to Line ", "Enter line number · Esc cancel".to_string()),
        ModalKind::RenameSymbol { old_word } => {
            let short: String = old_word.chars().take(16).collect();
            (
                " Rename Symbol ",
                format!("'{}' -> Enter apply · Esc cancel", short),
            )
        }
        ModalKind::SaveAs => (" Save As ", "Path relative to workspace · Enter save".to_string()),
        ModalKind::ConfirmQuit => (
            " Unsaved Changes ",
            "[y/Enter] Discard & Quit · [s] Save All · [n/Esc] Cancel".to_string(),
        ),
        ModalKind::ConfirmCloseTab { .. } => (
            " Unsaved Changes ",
            "[y/Enter] Discard & Close · [n/Esc] Cancel".to_string(),
        ),
    };

    let area = frame.area();
    let popup_width = if is_confirm {
        62u16.min(area.width.saturating_sub(4))
    } else {
        50u16.min(area.width.saturating_sub(4))
    };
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
    app.layout.modal_popup = popup;

    frame.render_widget(Clear, popup);

    let border_fg = if is_confirm { t.warning } else { t.accent };
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(border_fg))
        .style(Style::default().bg(t.bg_bar))
        .title(Span::styled(
            title,
            Style::default().fg(border_fg).add_modifier(Modifier::BOLD),
        ));

    let inner = block.inner(popup);
    frame.render_widget(block, popup);

    if is_confirm {
        let prompt_msg = match modal.kind {
            ModalKind::ConfirmQuit => " You have unsaved changes. Quit anyway?",
            ModalKind::ConfirmCloseTab { .. } => " This tab has unsaved changes. Close anyway?",
            _ => "",
        };
        let lines = vec![
            Line::from(Span::styled(
                prompt_msg,
                Style::default().fg(t.text_main).bg(t.bg_bar),
            )),
            Line::from(Span::styled(
                format!(" {}", hint),
                Style::default().fg(t.text_muted).bg(t.bg_bar),
            )),
        ];
        frame.render_widget(Paragraph::new(lines), inner);
        return;
    }

    let input_width = inner.width.saturating_sub(3) as usize;
    let (visible, cursor_x_off) = modal.input.visible_slice(input_width.max(1));
    let pad = input_width.saturating_sub(str_display_width(&visible));

    let mut lines = vec![
        Line::from(vec![
            Span::styled(" › ", Style::default().fg(t.accent).bg(t.bg_surface)),
            Span::styled(
                format!("{}{}", visible, " ".repeat(pad)),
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
        let cursor_x = inner.x + 3 + cursor_x_off;
        frame.set_cursor_position((cursor_x, inner.y));
    }
}
