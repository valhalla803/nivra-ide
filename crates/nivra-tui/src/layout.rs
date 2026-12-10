use ratatui::layout::Rect;

pub const TAB_WIDTH: usize = 4;

#[derive(Clone, Copy, Debug)]
pub struct TabHit {
    pub idx: usize,
    pub start_x: u16,
    pub end_x: u16,
    pub close_x: u16,
}

#[derive(Default, Clone, Debug)]
pub struct UiLayout {
    pub activity_bar: Rect,
    pub explorer_tree: Rect,
    pub search_list: Rect,
    pub tab_bar: Rect,
    pub tabs: Vec<TabHit>,
    pub editor_text: Rect,
    pub gutter_width: u16,
    pub explorer_btn_new_file: Rect,
    pub explorer_btn_new_folder: Rect,
    pub explorer_btn_refresh: Rect,
    pub terminal_area: Rect,
    pub git_list: Rect,
}

pub fn rect_contains(rect: Rect, col: u16, row: u16) -> bool {
    rect.width > 0
        && rect.height > 0
        && col >= rect.x
        && col < rect.x + rect.width
        && row >= rect.y
        && row < rect.y + rect.height
}

pub fn char_display_width(c: char) -> usize {
    if c == '\t' {
        return TAB_WIDTH;
    }
    let cp = c as u32;
    if cp < 0x20 || cp == 0x7F {
        return 0;
    }
    // Zero-width & common combining marks
    if matches!(
        cp,
        0x0300..=0x036F
            | 0x0610..=0x061A
            | 0x064B..=0x065F
            | 0x0670
            | 0x06D6..=0x06ED
            | 0x200B..=0x200F
            | 0x202A..=0x202E
            | 0xFE00..=0xFE0F
            | 0xFEFF
    ) {
        return 0;
    }
    // East Asian Wide / Fullwidth / Emoji
    if matches!(
        cp,
        0x1100..=0x115F
            | 0x2329..=0x232A
            | 0x2E80..=0x303E
            | 0x3040..=0xA4CF
            | 0xAC00..=0xD7A3
            | 0xF900..=0xFAFF
            | 0xFE10..=0xFE19
            | 0xFE30..=0xFE6F
            | 0xFF00..=0xFF60
            | 0xFFE0..=0xFFE6
            | 0x1F300..=0x1FAFF
            | 0x20000..=0x3FFFD
    ) {
        return 2;
    }
    1
}

pub fn str_display_width(s: &str) -> usize {
    s.chars().map(char_display_width).sum()
}

pub fn line_visual_col(line: &str, char_col: usize) -> usize {
    line.trim_end_matches(&['\r', '\n'][..])
        .chars()
        .take(char_col)
        .map(char_display_width)
        .sum()
}

pub fn line_char_col_at_visual(line: &str, target_visual: usize) -> usize {
    let mut vis = 0usize;
    let mut col = 0usize;
    for c in line.trim_end_matches(&['\r', '\n'][..]).chars() {
        let w = char_display_width(c);
        if vis + w > target_visual {
            break;
        }
        vis += w;
        col += 1;
    }
    col
}
