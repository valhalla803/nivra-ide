use crate::app::{App, Focus};
use crate::theme;
use ratatui::{
    layout::Rect,
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Paragraph},
    Frame,
};

pub fn render(frame: &mut Frame, app: &mut App, area: Rect) {
    let t = theme::current();
    let is_focused = app.focus == Focus::Terminal;
    let has_overlay = app.has_overlay();
    let border_color = if is_focused { t.accent } else { t.border };

    let scroll_offset = app
        .terminal
        .as_ref()
        .map(|term| term.scroll_offset())
        .unwrap_or(0);
    let exited = app
        .terminal
        .as_ref()
        .map(|term| term.is_exited())
        .unwrap_or(true);

    let mut title_spans = vec![
        Span::styled(
            " \u{f120} TERMINAL ",
            Style::default()
                .fg(if is_focused { t.accent } else { t.text_muted })
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(" F4 / Ctrl+` Toggle ", Style::default().fg(t.text_muted)),
    ];
    if scroll_offset > 0 {
        title_spans.push(Span::styled(
            format!(" [Scrolled +{}] ", scroll_offset),
            Style::default().fg(t.warning).add_modifier(Modifier::BOLD),
        ));
    }
    if exited {
        title_spans.push(Span::styled(
            " [Exited — Enter to restart] ",
            Style::default().fg(t.error).add_modifier(Modifier::BOLD),
        ));
    }

    let block = Block::default()
        .borders(Borders::TOP)
        .border_style(Style::default().fg(border_color))
        .title(Line::from(title_spans));

    let inner = block.inner(area);
    frame.render_widget(block, area);
    app.layout.terminal_area = area;

    let Some(term) = app.terminal.as_mut() else {
        let msg = Paragraph::new(Line::from(Span::styled(
            " Terminal closed. Press Enter to start a new shell.",
            Style::default().fg(t.text_muted),
        )));
        frame.render_widget(msg, inner);
        return;
    };

    term.resize(inner.height, inner.width);

    let snapshot = term.with_screen(|screen| {
        let mut lines = Vec::with_capacity(inner.height as usize);
        for row in 0..inner.height {
            let mut spans = Vec::with_capacity(inner.width as usize);
            for col in 0..inner.width {
                if let Some(cell) = screen.cell(row, col) {
                    if cell.is_wide_continuation() {
                        continue;
                    }
                    let fg = map_color(cell.fgcolor(), Color::Reset);
                    let bg = map_color(cell.bgcolor(), Color::Reset);
                    let mut style = Style::default().fg(fg).bg(bg);
                    if cell.inverse() {
                        style = style.add_modifier(Modifier::REVERSED);
                    }
                    if cell.bold() {
                        style = style.add_modifier(Modifier::BOLD);
                    }
                    if cell.italic() {
                        style = style.add_modifier(Modifier::ITALIC);
                    }
                    if cell.underline() {
                        style = style.add_modifier(Modifier::UNDERLINED);
                    }
                    let text = cell.contents();
                    let ch = if text.is_empty() { " " } else { &text };
                    spans.push(Span::styled(ch.to_string(), style));
                } else {
                    spans.push(Span::raw(" "));
                }
            }
            lines.push(Line::from(spans));
        }
        (lines, screen.cursor_position(), screen.hide_cursor())
    });

    if let Some((lines, (cur_row, cur_col), hide_cursor)) = snapshot {
        frame.render_widget(Paragraph::new(lines), inner);
        if is_focused
            && !has_overlay
            && !exited
            && scroll_offset == 0
            && !hide_cursor
            && cur_row < inner.height
            && cur_col < inner.width
        {
            frame.set_cursor_position((inner.x + cur_col, inner.y + cur_row));
        }
    }
}

fn map_color(color: vt100::Color, default: Color) -> Color {
    match color {
        vt100::Color::Default => default,
        vt100::Color::Idx(i) => Color::Indexed(i),
        vt100::Color::Rgb(r, g, b) => Color::Rgb(r, g, b),
    }
}
