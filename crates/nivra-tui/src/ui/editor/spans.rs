use crate::layout::{char_display_width, TAB_WIDTH};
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

fn has_diag_at(abs_col: usize, row_diags: &[(usize, usize, DiagnosticSeverity)]) -> bool {
    row_diags
        .iter()
        .any(|&(s, e, _)| abs_col >= s && abs_col < e)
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
        let fg = Color::Rgb(r, g, b);

        for c in token.text.chars() {
            if emitted >= view_width {
                break 'outer;
            }

            let w = char_display_width(c);
            let next_vis = vis_col + w;

            if next_vis <= scroll_x {
                vis_col = next_vis;
                char_col += 1;
                continue;
            }

            let (bg, ul) = if has_overlays {
                (
                    cell_bg(char_col, row_bg, sel_cols, row_matches),
                    has_diag_at(char_col, row_diags),
                )
            } else {
                (row_bg, false)
            };

            let mut style = Style::default().fg(fg).bg(bg);
            if ul {
                style = style.add_modifier(Modifier::UNDERLINED);
            }

            if cur_style != Some(style) {
                flush(out, &mut cur_buf, &mut cur_style);
                cur_style = Some(style);
            }

            if c == '\t' {
                let start_in_tab = scroll_x.saturating_sub(vis_col);
                let avail = TAB_WIDTH
                    .saturating_sub(start_in_tab)
                    .min(view_width - emitted);
                for _ in 0..avail {
                    cur_buf.push(' ');
                }
                emitted += avail;
            } else if w == 0 {
                if vis_col >= scroll_x && emitted > 0 {
                    cur_buf.push(c);
                }
            } else if vis_col < scroll_x {
                // Wide character partially scrolled off the left edge
                cur_buf.push(' ');
                emitted += 1;
            } else if emitted + w > view_width {
                // Wide character does not fit at the right edge
                cur_buf.push(' ');
                emitted += 1;
                break 'outer;
            } else {
                cur_buf.push(c);
                emitted += w;
            }

            vis_col = next_vis;
            char_col += 1;
        }
    }

    flush(out, &mut cur_buf, &mut cur_style);
    emitted
}
