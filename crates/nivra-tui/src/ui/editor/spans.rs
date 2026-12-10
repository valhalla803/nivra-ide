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
    let mut col = 0;
    let mut emitted = 0;
    let has_overlays = sel_cols.is_some() || !row_matches.is_empty() || !row_diags.is_empty();

    for token in tokens {
        let seg_len = token.text.chars().count();
        let seg_end = col + seg_len;

        if seg_end <= scroll_x {
            col = seg_end;
            continue;
        }
        if emitted >= view_width {
            break;
        }

        let skip = scroll_x.saturating_sub(col);
        let take = view_width - emitted;
        let vis_start = col + skip;
        let (r, g, b) = token.rgb;
        let fg = Color::Rgb(r, g, b);

        let slice: Vec<char> = token.text.chars().skip(skip).take(take).collect();
        let slice_len = slice.len();

        if slice_len == 0 {
            col = seg_end;
            continue;
        }

        if has_overlays {
            let mut i = 0;
            while i < slice_len {
                let bg = cell_bg(vis_start + i, row_bg, sel_cols, row_matches);
                let ul = has_diag_at(vis_start + i, row_diags);
                let start_i = i;
                i += 1;
                while i < slice_len
                    && cell_bg(vis_start + i, row_bg, sel_cols, row_matches) == bg
                    && has_diag_at(vis_start + i, row_diags) == ul
                {
                    i += 1;
                }
                let chunk: String = slice[start_i..i].iter().collect();
                let mut style = Style::default().fg(fg).bg(bg);
                if ul {
                    style = style.add_modifier(Modifier::UNDERLINED);
                }
                out.push(Span::styled(chunk, style));
            }
        } else {
            let chunk: String = slice.into_iter().collect();
            out.push(Span::styled(chunk, Style::default().fg(fg).bg(row_bg)));
        }

        emitted += slice_len;
        col = seg_end;
    }

    emitted
}
