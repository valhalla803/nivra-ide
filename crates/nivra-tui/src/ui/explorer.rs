use crate::app::{App, ExplorerPrompt, Focus, PromptKind, SidebarTab};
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
    let is_focused = app.focus == Focus::Sidebar && app.sidebar_tab == SidebarTab::Explorer;
    let border_color = if is_focused { t.accent } else { t.border };

    let outer = Block::default()
        .borders(Borders::RIGHT)
        .border_style(Style::default().fg(border_color));
    let inner = outer.inner(area);
    frame.render_widget(outer, area);

    let prompt_height = match &app.prompt {
        Some(p) if p.error.is_some() => 3,
        Some(_) => 2,
        None => 0,
    };

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1),
            Constraint::Length(prompt_height),
            Constraint::Min(1),
        ])
        .split(inner);

    let root_name = app
        .explorer
        .root
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("WORKSPACE")
        .to_uppercase();

    // Header bar with clickable action buttons (+F, +D, ↻) on the right
    let header_area = chunks[0];
    let buttons_w: u16 = 9; // "+F +D ↻ "
    if header_area.width > buttons_w + 4 {
        let title_budget = (header_area.width - buttons_w).saturating_sub(3) as usize;
        let short_root: String = root_name.chars().take(title_budget).collect();
        let pad = title_budget.saturating_sub(str_display_width(&short_root));

        let header = Paragraph::new(Line::from(vec![
            Span::styled(
                format!(" {} ", icons::chevron(true)),
                Style::default().fg(if is_focused { t.accent } else { t.text_muted }),
            ),
            Span::styled(
                short_root,
                Style::default()
                    .fg(t.text_main)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::raw(" ".repeat(pad)),
            Span::styled("+F ", Style::default().fg(t.text_muted)),
            Span::styled("+D ", Style::default().fg(t.text_muted)),
            Span::styled("↻ ", Style::default().fg(t.text_muted)),
        ]))
        .style(Style::default().bg(t.bg_bar));
        frame.render_widget(header, header_area);

        let bx = header_area.x + header_area.width - buttons_w;
        app.layout.explorer_btn_new_file = Rect::new(bx, header_area.y, 3, 1);
        app.layout.explorer_btn_new_folder = Rect::new(bx + 3, header_area.y, 3, 1);
        app.layout.explorer_btn_refresh = Rect::new(bx + 6, header_area.y, 3, 1);
    } else {
        let header = Paragraph::new(Line::from(vec![
            Span::styled(
                format!(" {} ", icons::chevron(true)),
                Style::default().fg(if is_focused { t.accent } else { t.text_muted }),
            ),
            Span::styled(
                root_name,
                Style::default()
                    .fg(t.text_main)
                    .add_modifier(Modifier::BOLD),
            ),
        ]))
        .style(Style::default().bg(t.bg_bar));
        frame.render_widget(header, header_area);
    }

    if let Some(prompt) = app.prompt.as_mut() {
        render_prompt(frame, prompt, chunks[1]);
    }

    let tree_area = chunks[2];
    app.layout.explorer_tree = tree_area;
    let view_height = tree_area.height as usize;
    app.explorer.adjust_scroll(view_height);

    let active_file = app
        .workspace
        .active()
        .file_path
        .as_ref()
        .and_then(|p| p.canonicalize().ok());
    let width = tree_area.width as usize;

    let lines: Vec<Line> = app
        .explorer
        .nodes
        .iter()
        .enumerate()
        .skip(app.explorer.scroll_y)
        .take(view_height)
        .map(|(i, node)| {
            let is_selected = i == app.explorer.selected;
            let is_open_file = active_file.as_ref().is_some_and(|p| p == &node.path);
            let bg = if is_selected {
                t.bg_surface
            } else {
                Color::Reset
            };

            let mut spans = Vec::new();
            let mut used_cols = 0;

            spans.push(Span::styled(" ", Style::default().bg(bg)));
            used_cols += 1;

            for _ in 0..node.depth {
                spans.push(Span::styled(
                    "│ ",
                    Style::default().fg(t.indent_guide).bg(bg),
                ));
                used_cols += 2;
            }

            if node.is_dir {
                let (folder_glyph, folder_color) = icons::folder_icon(node.is_expanded);
                spans.push(Span::styled(
                    format!("{} ", icons::chevron(node.is_expanded)),
                    Style::default().fg(t.text_muted).bg(bg),
                ));
                spans.push(Span::styled(
                    format!("{} ", folder_glyph),
                    Style::default().fg(folder_color).bg(bg),
                ));
                used_cols += 4;
            } else {
                let (file_glyph, file_color) = icons::file_icon(&node.path);
                spans.push(Span::styled("  ", Style::default().bg(bg)));
                spans.push(Span::styled(
                    format!("{} ", file_glyph),
                    Style::default().fg(file_color).bg(bg),
                ));
                used_cols += 4;
            }

            let name_fg = if is_selected && is_focused {
                t.accent
            } else if node.is_dir {
                t.dir_color
            } else if is_open_file {
                t.dirty
            } else {
                t.text_main
            };

            let mut name_style = Style::default().fg(name_fg).bg(bg);
            if is_selected || is_open_file {
                name_style = name_style.add_modifier(Modifier::BOLD);
            }

            let available = width.saturating_sub(used_cols);
            let label: String = node.name.chars().take(available).collect();
            let label_w = str_display_width(&label);
            spans.push(Span::styled(label, name_style));

            let pad = available.saturating_sub(label_w);
            if pad > 0 {
                spans.push(Span::styled(" ".repeat(pad), Style::default().bg(bg)));
            }

            Line::from(spans)
        })
        .collect();

    frame.render_widget(Paragraph::new(lines), tree_area);
}

fn render_prompt(frame: &mut Frame, prompt: &mut ExplorerPrompt, area: Rect) {
    let t = theme::current();
    let danger = Color::Rgb(243, 139, 168);

    if let PromptKind::DeleteConfirm { name, is_dir } = &prompt.kind {
        let label = if *is_dir {
            "Delete Folder"
        } else {
            "Delete File"
        };
        let mut lines = vec![
            Line::from(vec![
                Span::styled(
                    format!(" \u{f1f8} {}: ", label),
                    Style::default().fg(danger).add_modifier(Modifier::BOLD),
                ),
                Span::styled(name.clone(), Style::default().fg(t.text_main)),
            ]),
            Line::from(Span::styled(
                "   [Enter/y] Delete   [Esc] Cancel",
                Style::default().fg(t.text_muted).bg(t.bg_surface),
            )),
        ];

        if let Some(err) = &prompt.error {
            lines.push(Line::from(Span::styled(
                format!(" {}", err),
                Style::default().fg(danger),
            )));
        }

        frame.render_widget(Paragraph::new(lines), area);
        return;
    }

    let (title, icon) = match prompt.kind {
        PromptKind::NewFile => ("New File", "\u{f15b}"),
        PromptKind::NewFolder => ("New Folder", "\u{f07b}"),
        PromptKind::Rename => ("Rename", "\u{f044}"),
        PromptKind::DeleteConfirm { .. } => unreachable!(),
    };

    let input_width = area.width.saturating_sub(3) as usize;
    let (visible, cursor_x_off) = prompt.input.visible_slice(input_width.max(1));
    let pad = input_width.saturating_sub(str_display_width(&visible));

    let mut lines = vec![
        Line::from(Span::styled(
            format!(" {} {}", icon, title),
            Style::default().fg(t.accent).add_modifier(Modifier::BOLD),
        )),
        Line::from(vec![
            Span::styled(" › ", Style::default().fg(t.accent).bg(t.bg_surface)),
            Span::styled(
                format!("{}{}", visible, " ".repeat(pad)),
                Style::default().fg(t.text_main).bg(t.bg_surface),
            ),
        ]),
    ];

    if let Some(err) = &prompt.error {
        lines.push(Line::from(Span::styled(
            format!(" {}", err),
            Style::default().fg(danger),
        )));
    }

    frame.render_widget(Paragraph::new(lines), area);

    let cursor_x = area.x + 3 + cursor_x_off;
    let cursor_y = area.y + 1;
    frame.set_cursor_position((cursor_x, cursor_y));
}
