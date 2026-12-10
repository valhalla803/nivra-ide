use crate::layout::char_display_width_at;
use crate::theme;
use nivra_core::HighlightSpan;
use nivra_lsp::DiagnosticSeverity;
use ratatui::{
    style::{Color, Modifier, Style},
    text::Span,
};

fn cell_bg(
    abs_col: usize,
    row_bg: Color,
    sel_cols: Option<(usize, usize)>,
    row_matches: &[(usize, usize, bool)],
) -> Color {
    let t = theme::current();
    if let Some((sel_start, sel_end)) = sel_cols {
        if abs_col >= sel_start && abs_col < sel_end {
            return t.bg_selection;
        }
    }
    for &(start, end, is_active) in row_matches {
        if abs_col >= start && abs_col < end {
            return if is_active {
                t.bg_match_active
            } else {
                t.bg_match
            };
        }
    }
    row_bg
}

fn diag_severity_at(
    abs_col: usize,
    row_diags: &[(usize, usize, DiagnosticSeverity)],
) -> Option<DiagnosticSeverity> {
    row_diags
        .iter()
        .filter(|&&(s, e, _)| abs_col >= s && abs_col < e)
        .map(|&(_, _, sev)| sev)
        .min()
}

pub(super) fn push_highlighted_spans(
    out: &mut Vec<Span<'static>>,
    tokens: &[HighlightSpan],
    scroll_x: usize,
    view_width: usize,
    row_bg: Color,
    sel_cols: Option<(usize, usize)>,
    row_matches: &[(usize, usize, bool)],
    row_diags: &[(usize, usize, DiagnosticSeverity)],
) -> usize {
    if view_width == 0 {
        return 0;
    }

    let t = theme::current();
    let mut char_col = 0usize;
    let mut vis_col = 0usize;
    let mut emitted = 0usize;
    let has_overlays = sel_cols.is_some() || !row_matches.is_empty() || !row_diags.is_empty();

    let mut cur_buf = String::new();
    let mut cur_style: Option<Style> = None;

    let flush = |out: &mut Vec<Span<'static>>, buf: &mut String, style: &mut Option<Style>| {
        if !buf.is_empty() {
            if let Some(st) = style.take() {
                out.push(Span::styled(std::mem::take(buf), st));
            } else {
                buf.clear();
            }
        }
    };

    'outer: for token in tokens {
        let (r, g, b) = token.rgb;
        let base_fg = Color::Rgb(r, g, b);

        for c in token.text.chars() {
            if emitted >= view_width {
                break 'outer;
            }

            // Sanitize stray control characters (except tab) so terminal cells aren't corrupted
            let cp = c as u32;
            let render_c = if (cp < 0x20 && c != '\t') || cp == 0x7F {
                '·'
            } else {
                c
            };

            let w = char_display_width_at(render_c, vis_col);
            let next_vis = vis_col + w;

            if next_vis <= scroll_x {
                vis_col = next_vis;
                char_col += 1;
                continue;
            }

            let (bg, diag_sev) = if has_overlays {
                (
                    cell_bg(char_col, row_bg, sel_cols, row_matches),
                    diag_severity_at(char_col, row_diags),
                )
            } else {
                (row_bg, None)
            };

            let mut fg = base_fg;
            let mut style = Style::default().bg(bg);
            if let Some(sev) = diag_sev {
                style = style.add_modifier(Modifier::UNDERLINED);
                fg = match sev {
                    DiagnosticSeverity::Error => t.error,
                    DiagnosticSeverity::Warning => t.warning,
                    DiagnosticSeverity::Information | DiagnosticSeverity::Hint => base_fg,
                };
            }
            style = style.fg(fg);

            if cur_style != Some(style) {
                flush(out, &mut cur_buf, &mut cur_style);
                cur_style = Some(style);
            }

            if render_c == '\t' {
                let start_in_tab = scroll_x.saturating_sub(vis_col);
                let avail = w.saturating_sub(start_in_tab).min(view_width - emitted);
                for _ in 0..avail {
                    cur_buf.push(' ');
                }
                emitted += avail;
            } else if w == 0 {
                if vis_col >= scroll_x && emitted > 0 {
                    cur_buf.push(render_c);
                }
            } else if vis_col < scroll_x {
                // Wide character partially scrolled off the left edge
                let pad = (next_vis - scroll_x).min(view_width - emitted);
                for _ in 0..pad {
                    cur_buf.push(' ');
                }
                emitted += pad;
            } else if emitted + w > view_width {
                // Wide character does not fit at the right edge
                cur_buf.push(' ');
                emitted += 1;
                break 'outer;
            } else {
                cur_buf.push(render_c);
                emitted += w;
            }

            vis_col = next_vis;
            char_col += 1;
        }
    }

    flush(out, &mut cur_buf, &mut cur_style);
    emitted
}
