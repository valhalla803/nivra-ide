use ratatui::layout::Rect;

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
