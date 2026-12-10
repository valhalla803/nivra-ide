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
    pub git_commit_box: Rect,
    pub search_find_input: Rect,
    pub search_replace_input: Rect,
    pub search_case_btn: Rect,
    pub project_search_input: Rect,
    pub project_search_case_btn: Rect,
    pub completion_popup: Rect,
    pub hover_popup: Rect,
    pub palette_popup: Rect,
    pub palette_list: Rect,
    pub lsp_manager_popup: Rect,
    pub lsp_manager_list: Rect,
    pub finder_popup: Rect,
    pub finder_list: Rect,
    pub modal_popup: Rect,
    pub scrollbar_area: Rect,
    pub outline_area: Rect,
    pub outline_lines: Vec<usize>,
}

pub fn rect_contains(rect: Rect, col: u16, row: u16) -> bool {
    rect.width > 0
        && rect.height > 0
        && col >= rect.x
        && col < rect.x + rect.width
        && row >= rect.y
        && row < rect.y + rect.height
}

pub fn tab_width_at(vis_col: usize) -> usize {
    TAB_WIDTH - (vis_col % TAB_WIDTH)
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
            | 0x061C
            | 0x064B..=0x065F
            | 0x0670
            | 0x06D6..=0x06ED
            | 0x200B..=0x200F
            | 0x202A..=0x202E
            | 0x2060..=0x206F
            | 0x20D0..=0x20FF
            | 0xFE00..=0xFE0F
            | 0xFEFF
    ) {
        return 0;
    }
    // East Asian Wide / Fullwidth / Emoji
    if matches!(
        cp,
        0x1100..=0x115F
            | 0x231A..=0x231B
            | 0x2329..=0x232A
            | 0x23E9..=0x23F3
            | 0x23F8..=0x23FA
            | 0x25FD..=0x25FE
            | 0x2614..=0x2615
            | 0x2648..=0x2653
            | 0x267F
            | 0x2693
            | 0x26A1
            | 0x26AA..=0x26AB
            | 0x26BD..=0x26BE
            | 0x26C4..=0x26C5
            | 0x26CE
            | 0x26D4
            | 0x26EA
            | 0x26F2..=0x26F3
            | 0x26F5
            | 0x26FA
            | 0x26FD
            | 0x2705
            | 0x270A..=0x270B
            | 0x2728
            | 0x274C
            | 0x274E
            | 0x2753..=0x2755
            | 0x2757
            | 0x2795..=0x2797
            | 0x27B0
            | 0x27BF
            | 0x2B1B..=0x2B1C
            | 0x2B50
            | 0x2B55
            | 0x2E80..=0x303E
            | 0x3040..=0x4DBF
            | 0x4E00..=0xA4CF
            | 0xAC00..=0xD7A3
            | 0xF900..=0xFAFF
            | 0xFE10..=0xFE19
            | 0xFE30..=0xFE6F
            | 0xFF00..=0xFF60
            | 0xFFE0..=0xFFE6
            | 0x1F000..=0x1FAFF
            | 0x20000..=0x3FFFD
    ) {
        return 2;
    }
    1
}

pub fn char_display_width_at(c: char, vis_col: usize) -> usize {
    if c == '\t' {
        tab_width_at(vis_col)
    } else {
        char_display_width(c)
    }
}

pub fn str_display_width(s: &str) -> usize {
    let mut vis = 0usize;
    for c in s.chars() {
        vis += char_display_width_at(c, vis);
    }
    vis
}

pub fn line_visual_col(line: &str, char_col: usize) -> usize {
    let mut vis = 0usize;
    for c in line.trim_end_matches(&['\r', '\n'][..]).chars().take(char_col) {
        vis += char_display_width_at(c, vis);
    }
    vis
}

pub fn line_char_col_at_visual(line: &str, target_visual: usize) -> usize {
    let mut vis = 0usize;
    let mut col = 0usize;
    for c in line.trim_end_matches(&['\r', '\n'][..]).chars() {
        let w = char_display_width_at(c, vis);
        if vis + w > target_visual {
            break;
        }
        vis += w;
        col += 1;
    }
    col
}
