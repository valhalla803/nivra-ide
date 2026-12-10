mod chrome;
mod outline;
mod scrollbar;
mod spans;

use chrome::{render_search_bar, render_tabs};
use spans::push_highlighted_spans;

use crate::app::{App, Focus};
use crate::layout::line_visual_col;
use crate::theme;
use nivra_core::HighlightSpan;
use nivra_lsp::{Diagnostic, DiagnosticSeverity};
use ratatui::{
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::Paragraph,
    Frame,
};

pub fn render(frame: &mut Frame, app: &mut App, area: Rect) {
    let t = theme::current();
    let search_height = match &app.search {
        Some(bar) if bar.show_replace => 2,
        Some(_) => 1,
        None => 0,
    };

    let cursor_diag = app
        .diagnostic_at_cursor_with_index()
        .map(|(d, idx, total)| (d.clone(), idx, total));
    let diag_bar_height: u16 = if cursor_diag.is_some() { 1 } else { 0 };

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1),
            Constraint::Length(search_height),
            Constraint::Min(1),
            Constraint::Length(diag_bar_height),
        ])
        .split(area);

    app.layout.tab_bar = chunks[0];
    render_tabs(frame, app, chunks[0]);

    if let Some(bar) = app.search.as_mut() {
        render_search_bar(frame, bar, &mut app.layout, chunks[1]);
    }

    let (text_area, scrollbar_area, outline_area) = if app.outline_visible && chunks[2].width >= 60
    {
        let hsplit = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([
                Constraint::Min(1),
                Constraint::Length(scrollbar::SCROLLBAR_WIDTH),
                Constraint::Length(outline::OUTLINE_WIDTH),
            ])
            .split(chunks[2]);
        (hsplit[0], Some(hsplit[1]), Some(hsplit[2]))
    } else if chunks[2].width >= 12 {
        let hsplit = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([
                Constraint::Min(1),
                Constraint::Length(scrollbar::SCROLLBAR_WIDTH),
            ])
            .split(chunks[2]);
        (hsplit[0], Some(hsplit[1]), None)
    } else {
        (chunks[2], None, None)
    };
    let total_lines_pre = app.workspace.active().buffer.len_lines();
    let num_width = total_lines_pre.max(1).to_string().len().max(4);
    let gutter_width: u16 = (num_width + 2) as u16;
    app.layout.editor_text = text_area;
    app.layout.gutter_width = gutter_width;

    let view_height = text_area.height as usize;
    let view_width = text_area.width.saturating_sub(gutter_width) as usize;
    app.last_view_height = view_height.max(1);

    let search_matches: Vec<(usize, usize, usize, bool)> = app
        .search
        .as_ref()
        .map(|bar| {
            bar.state
                .matches
                .iter()
                .enumerate()
                .map(|(i, m)| (m.row, m.start_col, m.end_col, bar.state.current == Some(i)))
                .collect()
        })
        .unwrap_or_default();

    let file_diags = app.active_diagnostics().to_vec();

    let has_overlay = app.has_overlay();
    let editor = app.workspace.active_mut();
    editor.adjust_scroll(view_height, view_width);

    let cursor_vis_col = editor
        .buffer
        .get_line(editor.cursor_row)
        .map(|l| line_visual_col(&l.to_string(), editor.cursor_col))
        .unwrap_or(0);

    // Only auto-follow cursor horizontally when follow_cursor is enabled
    if editor.follow_cursor
        && view_width > 0
        && editor.cursor_row >= editor.scroll_y
        && editor.cursor_row < editor.scroll_y + view_height
    {
        if cursor_vis_col < editor.scroll_x {
            editor.scroll_x = cursor_vis_col;
        } else if cursor_vis_col >= editor.scroll_x + view_width {
            editor.scroll_x = cursor_vis_col + 1 - view_width;
        }
    }

    let selection = editor.selection_range();
    let total_lines = editor.buffer.len_lines();
    let end_row = (editor.scroll_y + view_height).min(total_lines);
    let fallback_rgb = theme::rgb_tuple(t.text_main);

    let mut lines = Vec::with_capacity(view_height);

    for row in editor.scroll_y..end_row {
        let is_current = row == editor.cursor_row;
        let row_bg = if is_current && selection.is_none() {
            t.bg_surface
        } else {
            Color::Reset
        };

        let sel_cols = selection.and_then(|((sr, sc), (er, ec))| {
            if row < sr || row > er {
                None
            } else if row == sr && row == er {
                Some((sc, ec))
            } else if row == sr {
                Some((sc, usize::MAX))
            } else if row == er {
                Some((0, ec))
            } else {
                Some((0, usize::MAX))
            }
        });

        let row_matches: Vec<(usize, usize, bool)> = search_matches
            .iter()
            .filter(|(r, _, _, _)| *r == row)
            .map(|(_, s, e, active)| (*s, *e, *active))
            .collect();

        let row_diags: Vec<(usize, usize, DiagnosticSeverity)> = file_diags
            .iter()
            .filter(|d| row >= d.start_line && row <= d.end_line)
            .map(|d| {
                let s = if row == d.start_line { d.start_col } else { 0 };
                let e = if row == d.end_line {
                    d.end_col.max(s + 1)
                } else {
                    usize::MAX
                };
                (s, e, d.severity)
            })
            .collect();

        let worst_severity = row_diags.iter().map(|(_, _, sev)| *sev).min();
        let (marker, marker_color) = match worst_severity {
            Some(DiagnosticSeverity::Error) => ("● ", t.error),
            Some(DiagnosticSeverity::Warning) => ("● ", t.warning),
            Some(DiagnosticSeverity::Information | DiagnosticSeverity::Hint) => {
                ("● ", Color::Rgb(137, 180, 250))
            }
            None => ("  ", t.text_muted),
        };

        let mut spans = vec![
            Span::styled(
                format!("{:>width$}", row + 1, width = num_width),
                Style::default()
                    .fg(if is_current { t.accent } else { t.text_muted })
                    .bg(row_bg),
            ),
            Span::styled(marker, Style::default().fg(marker_color).bg(row_bg)),
        ];

        let mut emitted = if let Some(hl_line) = editor.highlighted_lines.get(row) {
            push_highlighted_spans(
                &mut spans,
                hl_line,
                editor.scroll_x,
                view_width,
                row_bg,
                sel_cols,
                &row_matches,
                &row_diags,
            )
        } else {
            let raw = editor.buffer.line(row).to_string();
            let clean = raw.trim_end_matches(&['\r', '\n'][..]).to_string();
            let fallback = [HighlightSpan {
                text: clean,
                rgb: fallback_rgb,
            }];
            push_highlighted_spans(
                &mut spans,
                &fallback,
                editor.scroll_x,
                view_width,
                row_bg,
                sel_cols,
                &row_matches,
                &row_diags,
            )
        };

        // Highlight newline/empty-line selection cell when selection spans past EOL
        if let Some((_, sel_end)) = sel_cols {
            if sel_end == usize::MAX && emitted < view_width {
                spans.push(Span::styled(" ", Style::default().bg(t.bg_selection)));
                emitted += 1;
            }
        }

        if is_current && selection.is_none() && emitted < view_width {
            spans.push(Span::styled(
                " ".repeat(view_width - emitted),
                Style::default().bg(row_bg),
            ));
        }

        lines.push(Line::from(spans));
    }

    frame.render_widget(Paragraph::new(lines), text_area);

    if let Some((diag, idx, total)) = cursor_diag {
        render_diagnostic_bar(frame, &diag, idx, total, chunks[3]);
    }

    if app.focus == Focus::Editor
        && !has_overlay
        && app.search.is_none()
        && editor.cursor_row >= editor.scroll_y
        && editor.cursor_row < editor.scroll_y + view_height
        && cursor_vis_col >= editor.scroll_x
    {
        let rel_x = (cursor_vis_col - editor.scroll_x) as u16;
        let cursor_x = text_area.x + gutter_width + rel_x;
        let cursor_y = text_area.y + (editor.cursor_row - editor.scroll_y) as u16;
        if cursor_x < text_area.x + text_area.width && cursor_y < text_area.y + text_area.height {
            frame.set_cursor_position((cursor_x, cursor_y));
        }
    }

    if let Some(sb_area) = scrollbar_area {
        scrollbar::render(frame, app, sb_area, view_height, &search_matches);
    }
    if let Some(ol_area) = outline_area {
        outline::render(frame, app, ol_area);
    }
}

fn render_diagnostic_bar(
    frame: &mut Frame,
    diag: &Diagnostic,
    idx: usize,
    total: usize,
    area: Rect,
) {
    let t = theme::current();
    let (icon, color) = match diag.severity {
        DiagnosticSeverity::Error => ("✕", t.error),
        DiagnosticSeverity::Warning => ("▲", t.warning),
        DiagnosticSeverity::Information | DiagnosticSeverity::Hint => {
            ("ℹ", Color::Rgb(137, 180, 250))
        }
    };
    let count_badge = if total > 1 {
        format!("({}/{}) ", idx, total)
    } else {
        String::new()
    };
    let src = diag
        .source
        .as_deref()
        .map(|s| format!("[{}] ", s))
        .unwrap_or_default();
    let diag_line = Line::from(vec![
        Span::styled(
            format!(" {} ", icon),
            Style::default()
                .fg(color)
                .bg(t.bg_surface)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            count_badge,
            Style::default().fg(t.text_muted).bg(t.bg_surface),
        ),
        Span::styled(
            format!("{}{}", src, diag.message),
            Style::default().fg(t.text_main).bg(t.bg_surface),
        ),
    ]);
    frame.render_widget(
        Paragraph::new(diag_line).style(Style::default().bg(t.bg_surface)),
        area,
    );
}
