use crate::app::App;
use crate::layout::str_display_width;
use crate::theme;
use ratatui::{
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Paragraph},
    Frame,
};

pub const OUTLINE_WIDTH: u16 = 26;

#[derive(Clone)]
struct OutlineItem {
    line: usize,
    icon: &'static str,
    color: Color,
    name: String,
    indent: usize,
}

pub(super) fn render(frame: &mut Frame, app: &mut App, area: Rect) {
    if area.width < 10 || area.height < 2 {
        return;
    }

    let t = theme::current();
    let block = Block::default()
        .borders(Borders::LEFT)
        .border_style(Style::default().fg(t.border));
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(1), Constraint::Min(1)])
        .split(inner);

    let header = Paragraph::new(Line::from(vec![
        Span::styled(
            " OUTLINE ",
            Style::default()
                .fg(t.text_main)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled("Alt+O", Style::default().fg(t.text_muted)),
    ]))
    .style(Style::default().bg(t.bg_bar));
    frame.render_widget(header, chunks[0]);

    let (items, cursor_row) = {
        let ed = app.workspace.active();
        (extract_symbols(ed), ed.cursor_row)
    };

    let list_area = chunks[1];
    app.layout.outline_area = list_area;
    app.layout.outline_lines.clear();

    if items.is_empty() {
        frame.render_widget(
            Paragraph::new(" No symbols found").style(Style::default().fg(t.text_muted)),
            list_area,
        );
        return;
    }

    // Find the symbol active at or immediately above the cursor
    let active_idx = items
        .iter()
        .rposition(|it| it.line <= cursor_row)
        .unwrap_or(0);

    let view_height = list_area.height as usize;
    let scroll_y = if active_idx >= view_height {
        active_idx + 1 - view_height
    } else {
        0
    };

    let width = list_area.width as usize;
    let mut lines = Vec::with_capacity(view_height);

    for (idx, item) in items.iter().enumerate().skip(scroll_y).take(view_height) {
        app.layout.outline_lines.push(item.line);

        let is_active = idx == active_idx;
        let bg = if is_active {
            t.bg_surface
        } else {
            Color::Reset
        };
        let pad_indent = " ".repeat(item.indent.min(4));
        let line_num = format!(" {}", item.line + 1);
        let prefix_w = 1 + pad_indent.len() + 2; // marker + indent + "ƒ "
        let avail_name = width.saturating_sub(prefix_w + line_num.len() + 1);
        let short_name: String = item.name.chars().take(avail_name).collect();
        let name_w = str_display_width(&short_name);
        let gap = avail_name.saturating_sub(name_w);

        lines.push(Line::from(vec![
            Span::styled(
                if is_active { "▎" } else { " " },
                Style::default().fg(t.accent).bg(bg),
            ),
            Span::styled(pad_indent, Style::default().bg(bg)),
            Span::styled(
                format!("{} ", item.icon),
                Style::default().fg(item.color).bg(bg),
            ),
            Span::styled(
                short_name,
                Style::default()
                    .fg(if is_active { t.accent } else { t.text_main })
                    .bg(bg)
                    .add_modifier(if is_active {
                        Modifier::BOLD
                    } else {
                        Modifier::empty()
                    }),
            ),
            Span::styled(" ".repeat(gap), Style::default().bg(bg)),
            Span::styled(
                format!("{} ", line_num),
                Style::default().fg(t.text_muted).bg(bg),
            ),
        ]));
    }

    frame.render_widget(Paragraph::new(lines), list_area);
}

fn extract_symbols(editor: &nivra_core::Editor) -> Vec<OutlineItem> {
    let mut out = Vec::new();
    let total = editor.buffer.len_lines();

    for row in 0..total {
        let raw = editor.buffer.line(row).to_string();
        let leading_ws = raw.chars().take_while(|c| *c == ' ' || *c == '\t').count();
        let trimmed = raw.trim();
        if trimmed.is_empty() || trimmed.starts_with("//") || trimmed.starts_with('#') && !trimmed.starts_with("# ") && !trimmed.starts_with("##") {
            continue;
        }

        // Markdown headings
        if trimmed.starts_with("# ") || trimmed.starts_with("## ") || trimmed.starts_with("### ") {
            let level = trimmed.chars().take_while(|&c| c == '#').count();
            let title = trimmed[level..].trim();
            if !title.is_empty() {
                out.push(OutlineItem {
                    line: row,
                    icon: "#",
                    color: Color::Rgb(137, 180, 250),
                    name: title.to_string(),
                    indent: level.saturating_sub(1),
                });
            }
            continue;
        }

        // Strip common visibility / async / export prefixes
        let mut s = trimmed;
        for prefix in [
            "pub(crate) ",
            "pub(super) ",
            "pub ",
            "export default ",
            "export ",
            "async ",
            "unsafe ",
            "const ",
            "default ",
        ] {
            if let Some(rest) = s.strip_prefix(prefix) {
                s = rest.trim_start();
            }
        }

        let matched = if let Some(rest) = s.strip_prefix("fn ") {
            extract_ident(rest).map(|n| ("ƒ", Color::Rgb(137, 180, 250), n))
        } else if let Some(rest) = s.strip_prefix("def ") {
            extract_ident(rest).map(|n| ("ƒ", Color::Rgb(137, 180, 250), n))
        } else if let Some(rest) = s.strip_prefix("function ") {
            extract_ident(rest).map(|n| ("ƒ", Color::Rgb(137, 180, 250), n))
        } else if let Some(rest) = s.strip_prefix("struct ") {
            extract_ident(rest).map(|n| ("S", Color::Rgb(249, 226, 175), n))
        } else if let Some(rest) = s.strip_prefix("class ") {
            extract_ident(rest).map(|n| ("C", Color::Rgb(249, 226, 175), n))
        } else if let Some(rest) = s.strip_prefix("enum ") {
            extract_ident(rest).map(|n| ("E", Color::Rgb(250, 179, 135), n))
        } else if let Some(rest) = s.strip_prefix("trait ") {
            extract_ident(rest).map(|n| ("T", Color::Rgb(203, 166, 247), n))
        } else if let Some(rest) = s.strip_prefix("interface ") {
            extract_ident(rest).map(|n| ("I", Color::Rgb(203, 166, 247), n))
        } else if let Some(rest) = s.strip_prefix("impl ") {
            let sig = rest.split('{').next().unwrap_or(rest).trim();
            if !sig.is_empty() {
                Some(("M", Color::Rgb(166, 227, 161), format!("impl {}", sig)))
            } else {
                None
            }
        } else if let Some(rest) = s.strip_prefix("mod ") {
            extract_ident(rest).map(|n| ("M", Color::Rgb(166, 227, 161), n))
        } else {
            None
        };

        if let Some((icon, color, name)) = matched {
            let indent = if leading_ws >= 4 { 2 } else { 0 };
            out.push(OutlineItem {
                line: row,
                icon,
                color,
                name,
                indent,
            });
        }
    }

    out
}

fn extract_ident(s: &str) -> Option<String> {
    let ident: String = s
        .chars()
        .take_while(|c| c.is_alphanumeric() || *c == '_')
        .collect();
    if ident.is_empty() {
        None
    } else {
        Some(ident)
    }
}
