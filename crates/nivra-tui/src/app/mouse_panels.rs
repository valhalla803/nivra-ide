use super::mouse::DOUBLE_CLICK_MS;
use super::{App, Focus, SearchField, SidebarTab};
use crate::layout::{line_char_col_at_visual, rect_contains};
use crossterm::event::MouseEventKind;
use std::time::{Duration, Instant};

impl App {
    pub(super) fn handle_chrome_and_sidebar_click(&mut self, col: u16, row: u16) -> bool {
        // Click inside completion popup selects and accepts item
        if self.completion.is_some() {
            if rect_contains(self.layout.completion_popup, col, row) {
                let inner_y = self.layout.completion_popup.y + 1;
                let inner_h = self.layout.completion_popup.height.saturating_sub(2);
                if row >= inner_y && row < inner_y + inner_h {
                    let rel = (row - inner_y) as usize;
                    let mut accept = false;
                    if let Some(p) = self.completion.as_mut() {
                        let idx = p.scroll_y + rel;
                        if idx < p.filtered.len() {
                            p.selected = idx;
                            accept = true;
                        }
                    }
                    if accept {
                        self.accept_completion();
                        return true;
                    }
                }
                return true;
            } else {
                self.completion = None;
            }
        }

        // Dismiss hover when clicking outside hover popup
        if self.hover.is_some() && !rect_contains(self.layout.hover_popup, col, row) {
            self.hover = None;
            self.hover_scroll = 0;
        }

        // In-file Search/Replace bar clickables
        if self.search.is_some() {
            if rect_contains(self.layout.search_case_btn, col, row) {
                if let Some(bar) = self.search.as_mut() {
                    bar.state.case_sensitive = !bar.state.case_sensitive;
                }
                self.refresh_search();
                return true;
            }
            if rect_contains(self.layout.search_find_input, col, row) {
                if let Some(bar) = self.search.as_mut() {
                    bar.active_field = SearchField::Find;
                }
                return true;
            }
            if rect_contains(self.layout.search_replace_input, col, row) {
                if let Some(bar) = self.search.as_mut() {
                    bar.active_field = SearchField::Replace;
                }
                return true;
            }
        }

        if rect_contains(self.layout.activity_bar, col, row) {
            let rel_y = row.saturating_sub(self.layout.activity_bar.y);
            let clicked_tab = match rel_y {
                0..=1 => Some(SidebarTab::Explorer),
                2..=3 => Some(SidebarTab::Search),
                4..=5 => Some(SidebarTab::Git),
                _ => None,
            };
            if let Some(tab) = clicked_tab {
                if self.sidebar_visible && self.sidebar_tab == tab {
                    self.sidebar_visible = false;
                    if self.focus == Focus::Sidebar {
                        self.set_focus(Focus::Editor);
                    }
                } else {
                    self.sidebar_visible = true;
                    self.sidebar_tab = tab;
                    self.set_focus(Focus::Sidebar);
                    if tab == SidebarTab::Git {
                        self.refresh_git();
                    }
                }
            }
            return true;
        }

        if rect_contains(self.layout.tab_bar, col, row) {
            for hit in self.layout.tabs.clone() {
                if col >= hit.start_x && col < hit.end_x {
                    // 2-cell close button hitbox
                    if col >= hit.close_x.saturating_sub(1) && col <= hit.close_x {
                        self.request_close_tab(hit.idx);
                    } else {
                        self.flush_lsp_changes();
                        self.workspace.select_tab(hit.idx);
                        self.set_focus(Focus::Editor);
                        self.on_active_tab_changed();
                    }
                    return true;
                }
            }
            return true;
        }

        if self.sidebar_visible && self.sidebar_tab == SidebarTab::Explorer {
            if rect_contains(self.layout.explorer_btn_new_file, col, row) {
                self.open_new_file_prompt();
                return true;
            }
            if rect_contains(self.layout.explorer_btn_new_folder, col, row) {
                self.open_new_folder_prompt();
                return true;
            }
            if rect_contains(self.layout.explorer_btn_refresh, col, row) {
                let _ = self.explorer.rebuild();
                self.status_message = Some("Explorer refreshed".to_string());
                return true;
            }
            if rect_contains(self.layout.explorer_tree, col, row) {
                let idx = self.explorer.scroll_y
                    + row.saturating_sub(self.layout.explorer_tree.y) as usize;
                if idx < self.explorer.nodes.len() {
                    self.set_focus(Focus::Sidebar);
                    self.explorer.follow_selected = true;
                    self.explorer.select_index(idx);
                    if let Ok(Some(file_path)) = self.explorer.toggle_or_open() {
                        self.open_file_in_workspace(file_path);
                    }
                }
                return true;
            }
        }

        if self.sidebar_visible && self.sidebar_tab == SidebarTab::Search {
            if rect_contains(self.layout.project_search_case_btn, col, row) {
                self.set_focus(Focus::Sidebar);
                self.project_search.case_sensitive = !self.project_search.case_sensitive;
                self.project_search.search(&self.explorer.root);
                return true;
            }
            if rect_contains(self.layout.project_search_input, col, row) {
                self.set_focus(Focus::Sidebar);
                return true;
            }
            if rect_contains(self.layout.search_list, col, row) {
                let rel = row.saturating_sub(self.layout.search_list.y) as usize;
                let visible_items = (self.layout.search_list.height as usize) / 2;
                let item_offset = rel / 2;
                if item_offset < visible_items {
                    let idx = self.project_search.scroll_y + item_offset;
                    if idx < self.project_search.results.len() {
                        self.project_search.follow_selected = true;
                        self.project_search.selected = idx;
                        if let Some(m) = self.project_search.selected_match() {
                            let (path, r, c) = (m.path.clone(), m.row, m.col);
                            self.open_file_in_workspace(path);
                            self.workspace.active_mut().jump_to(r, c);
                        }
                    }
                }
                return true;
            }
        }

        if self.sidebar_visible && self.sidebar_tab == SidebarTab::Git {
            if rect_contains(self.layout.git_commit_box, col, row) {
                self.set_focus(Focus::Sidebar);
                self.git_editing_commit = true;
                return true;
            }
            if rect_contains(self.layout.git_list, col, row) {
                let idx = self.git_scroll_y
                    + row.saturating_sub(self.layout.git_list.y) as usize;
                if idx < self.git.entries.len() {
                    self.set_focus(Focus::Sidebar);
                    self.git_editing_commit = false;
                    self.git_follow_selected = true;
                    self.git_selected = idx;

                    let now = Instant::now();
                    let is_double = self.last_git_click_idx == Some(idx)
                        && self.last_git_click_time.is_some_and(|t| {
                            now.duration_since(t) <= Duration::from_millis(DOUBLE_CLICK_MS)
                        });
                    self.last_git_click_idx = Some(idx);
                    self.last_git_click_time = Some(now);

                    if is_double {
                        let full = self.git.full_path(&self.git.entries[idx].path);
                        if full.exists() {
                            self.open_file_in_workspace(full);
                        }
                    }
                }
                return true;
            }
        }

        false
    }

    pub(super) fn handle_mouse_drag(&mut self, col: u16, row: u16) {
        if self.resizing_terminal {
            let bottom = self.layout.terminal_area.y + self.layout.terminal_area.height;
            let max_h = bottom.saturating_sub(6).max(4);
            let new_h = bottom.saturating_sub(row).clamp(4, max_h);
            self.terminal_height = new_h;
            return;
        }
        if self.dragging_scrollbar {
            self.scroll_editor_from_scrollbar(row);
            return;
        }
        if self.dragging_editor {
            let rect = self.layout.editor_text;
            let text_start_x = rect.x + self.layout.gutter_width;
            let editor = self.workspace.active_mut();
            if row < rect.y {
                editor.scroll_lines(-1);
            } else if row >= rect.y + rect.height {
                editor.scroll_lines(1);
            }
            let clamped_y = row.clamp(rect.y, rect.y + rect.height.saturating_sub(1));
            let target_row = editor.scroll_y + clamped_y.saturating_sub(rect.y) as usize;
            let target_col = if col < text_start_x {
                0
            } else {
                let target_visual =
                    editor.scroll_x + col.saturating_sub(text_start_x) as usize;
                editor
                    .buffer
                    .get_line(target_row)
                    .map(|l| line_char_col_at_visual(&l.to_string(), target_visual))
                    .unwrap_or(0)
            };
            editor.set_cursor_from_click(target_row, target_col, true);
        }
    }

    pub(super) fn handle_mouse_scroll(&mut self, kind: MouseEventKind, col: u16, row: u16) {
        match kind {
            MouseEventKind::ScrollUp => {
                if self.hover.is_some() && rect_contains(self.layout.hover_popup, col, row) {
                    self.hover_scroll = self.hover_scroll.saturating_sub(2);
                } else if self.completion.is_some()
                    && rect_contains(self.layout.completion_popup, col, row)
                {
                    if let Some(p) = self.completion.as_mut() {
                        p.move_up();
                    }
                } else if self.terminal_visible
                    && rect_contains(self.layout.terminal_area, col, row)
                {
                    if let Some(term) = self.terminal.as_mut() {
                        term.scroll_up(3);
                    }
                } else if self.sidebar_visible
                    && self.sidebar_tab == SidebarTab::Explorer
                    && rect_contains(self.layout.explorer_tree, col, row)
                {
                    self.explorer.scroll_lines(-3);
                } else if self.sidebar_visible
                    && self.sidebar_tab == SidebarTab::Search
                    && rect_contains(self.layout.search_list, col, row)
                {
                    self.project_search.scroll_lines(-2);
                } else if self.sidebar_visible
                    && self.sidebar_tab == SidebarTab::Git
                    && rect_contains(self.layout.git_list, col, row)
                {
                    self.git_follow_selected = false;
                    self.git_scroll_y = self.git_scroll_y.saturating_sub(3);
                } else if rect_contains(self.layout.scrollbar_area, col, row) {
                    self.workspace.active_mut().scroll_lines(-5);
                } else if rect_contains(self.layout.editor_text, col, row) {
                    self.workspace.active_mut().scroll_lines(-3);
                }
            }
            MouseEventKind::ScrollDown => {
                if self.hover.is_some() && rect_contains(self.layout.hover_popup, col, row) {
                    self.hover_scroll = self.hover_scroll.saturating_add(2);
                } else if self.completion.is_some()
                    && rect_contains(self.layout.completion_popup, col, row)
                {
                    if let Some(p) = self.completion.as_mut() {
                        p.move_down();
                    }
                } else if self.terminal_visible
                    && rect_contains(self.layout.terminal_area, col, row)
                {
                    if let Some(term) = self.terminal.as_mut() {
                        term.scroll_down(3);
                    }
                } else if self.sidebar_visible
                    && self.sidebar_tab == SidebarTab::Explorer
                    && rect_contains(self.layout.explorer_tree, col, row)
                {
                    self.explorer.scroll_lines(3);
                } else if self.sidebar_visible
                    && self.sidebar_tab == SidebarTab::Search
                    && rect_contains(self.layout.search_list, col, row)
                {
                    self.project_search.scroll_lines(2);
                } else if self.sidebar_visible
                    && self.sidebar_tab == SidebarTab::Git
                    && rect_contains(self.layout.git_list, col, row)
                {
                    self.git_follow_selected = false;
                    let max_scroll = self.git.entries.len().saturating_sub(1);
                    self.git_scroll_y = (self.git_scroll_y + 3).min(max_scroll);
                } else if rect_contains(self.layout.scrollbar_area, col, row) {
                    self.workspace.active_mut().scroll_lines(5);
                } else if rect_contains(self.layout.editor_text, col, row) {
                    self.workspace.active_mut().scroll_lines(3);
                }
            }
            MouseEventKind::ScrollLeft => {
                if rect_contains(self.layout.editor_text, col, row) {
                    self.workspace.active_mut().scroll_cols(-4);
                }
            }
            MouseEventKind::ScrollRight => {
                if rect_contains(self.layout.editor_text, col, row) {
                    self.workspace.active_mut().scroll_cols(4);
                }
            }
            _ => {}
        }
    }
}
