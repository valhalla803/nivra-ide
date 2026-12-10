use crate::app::App;
use crate::theme;
use nivra_lsp::DiagnosticSeverity;
use ratatui::{
    layout::Rect,
    style::{Color, Style},
    text::{Line, Span},
    widgets::Paragraph,
    Frame,
};

/// Sleek 1-column VS Code-style scrollbar with overview ruler markers
/// (errors, warnings, search matches, and cursor position).
pub const SCROLLBAR_WIDTH: u16 = 1;

pub(super) fn render(
    frame: &mut Frame,
    app: &mut App,
    area: Rect,
    view_height: usize,
    search_matches: &[(usize, usize, usize, bool)],
) {
    if area.width == 0 || area.height == 0 {
        return;
    }

    let t = theme::current();
    let file_diags = app.active_diagnostics().to_vec();
    let (total_lines, scroll_y, cursor_row) = {
        let ed = app.workspace.active();
        (ed.buffer.len_lines().max(1), ed.scroll_y, ed.cursor_row)
    };

    app.layout.scrollbar_area = area;

    let rows = area.height as usize;
    let scrollable = total_lines > view_height;

    // Compute proportional thumb range [thumb_start, thumb_end) in track rows
    let (thumb_start, thumb_end) = if !scrollable {
        (0, 0)
    } else {
        let thumb_len = ((view_height * rows) / total_lines).clamp(1, rows);
        let max_scroll = total_lines.saturating_sub(view_height).max(1);
        let max_start = rows.saturating_sub(thumb_len);
        let start = ((scroll_y.min(max_scroll) * max_start) + max_scroll / 2) / max_scroll;
        (start, (start + thumb_len).min(rows))
    };

    let mut out_lines = Vec::with_capacity(rows);

    for r in 0..rows {
        let line_start = (r * total_lines) / rows;
        let line_end = (((r + 1) * total_lines) / rows).max(line_start + 1);
        let in_thumb = scrollable && r >= thumb_start && r < thumb_end;

        let has_error = file_diags.iter().any(|d| {
            d.severity == DiagnosticSeverity::Error
                && d.start_line < line_end
                && d.end_line >= line_start
        });
        let has_warning = !has_error
            && file_diags.iter().any(|d| {
                d.severity == DiagnosticSeverity::Warning
                    && d.start_line < line_end
                    && d.end_line >= line_start
            });
        let has_match = !has_error
            && !has_warning
            && search_matches
                .iter()
                .any(|&(row, _, _, _)| row >= line_start && row < line_end);
        let has_cursor = cursor_row >= line_start && cursor_row < line_end;

        let bg = if in_thumb { t.bg_surface } else { Color::Reset };

        let (glyph, fg) = if has_error {
            ("▪", t.error)
        } else if has_warning {
            ("▪", t.warning)
        } else if has_match {
            ("▪", t.bg_match_active)
        } else if has_cursor {
            ("─", t.accent)
        } else if in_thumb {
            ("┃", t.text_muted)
        } else {
            (" ", Color::Reset)
        };

        out_lines.push(Line::from(Span::styled(
            glyph,
            Style::default().fg(fg).bg(bg),
        )));
    }

    frame.render_widget(Paragraph::new(out_lines), area);
}
