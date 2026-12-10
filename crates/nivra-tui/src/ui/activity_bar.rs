use crate::app::{App, Focus, SidebarTab};
use crate::theme;
use ratatui::{
    layout::Rect,
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Paragraph},
    Frame,
};

pub fn render(frame: &mut Frame, app: &App, area: Rect) {
    let t = theme::current();
    let block = Block::default()
        .borders(Borders::RIGHT)
        .border_style(Style::default().fg(t.border))
        .style(Style::default().bg(t.bg_bar));

    let inner = block.inner(area);
    frame.render_widget(block, area);

    let items = [
        (SidebarTab::Explorer, "\u{f07b}"),
        (SidebarTab::Search, "\u{f002}"),
        (SidebarTab::Git, "\u{e725}"),
    ];

    let mut lines = Vec::new();
    for (tab, icon) in items {
        let is_active = app.sidebar_visible && app.sidebar_tab == tab;
        let is_focused = is_active && app.focus == Focus::Sidebar;

        let indicator = if is_active { "▎" } else { " " };
        let fg = if is_focused {
            t.accent
        } else if is_active {
            t.text_main
        } else {
            t.text_muted
        };

        lines.push(Line::from(Span::styled(" ", Style::default().bg(t.bg_bar))));
        lines.push(Line::from(vec![
            Span::styled(
                indicator,
                Style::default()
                    .fg(if is_active { t.accent } else { t.bg_bar })
                    .bg(t.bg_bar),
            ),
            Span::styled(
                format!("{} ", icon),
                Style::default()
                    .fg(fg)
                    .bg(t.bg_bar)
                    .add_modifier(if is_active {
                        Modifier::BOLD
                    } else {
                        Modifier::empty()
                    }),
            ),
        ]));
    }

    frame.render_widget(
        Paragraph::new(lines).style(Style::default().bg(t.bg_bar)),
        inner,
    );
}
