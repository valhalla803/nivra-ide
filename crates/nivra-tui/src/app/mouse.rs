use super::{App, Focus, SidebarTab};
use crate::layout::{line_char_col_at_visual, rect_contains};
use crossterm::event::{KeyModifiers, MouseButton, MouseEvent, MouseEventKind};

impl App {
    pub fn handle_mouse(&mut self, mouse: MouseEvent) {
        if self.palette.is_some() || self.modal.is_some() || self.finder.is_some() {
            return;
        }

        let col = mouse.column;
        let row = mouse.row;
        let shift = mouse.modifiers.contains(KeyModifiers::SHIFT);

        match mouse.kind {
            MouseEventKind::Down(MouseButton::Left) => {
                self.status_message = None;
                self.completion = None;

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
                            self.focus = Focus::Editor;
                        } else {
                            self.sidebar_visible = true;
                            self.sidebar_tab = tab;
                            self.focus = Focus::Sidebar;
                            if tab == SidebarTab::Git {
                                self.refresh_git();
                            }
                        }
                    }
                    return;
                }

                if rect_contains(self.layout.tab_bar, col, row) {
                    for hit in self.layout.tabs.clone() {
                        if col >= hit.start_x && col < hit.end_x {
                            self.flush_lsp_changes();
                            if col == hit.close_x {
                                self.workspace.close_tab(hit.idx);
                            } else {
                                self.workspace.select_tab(hit.idx);
                                self.focus = Focus::Editor;
                            }
                            self.on_active_tab_changed();
                            return;
                        }
                    }
                    return;
                }

                if self.sidebar_visible && self.sidebar_tab == SidebarTab::Explorer {
                    if rect_contains(self.layout.explorer_btn_new_file, col, row) {
                        self.open_new_file_prompt();
                        return;
                    }
                    if rect_contains(self.layout.explorer_btn_new_folder, col, row) {
                        self.open_new_folder_prompt();
                        return;
                    }
                    if rect_contains(self.layout.explorer_btn_refresh, col, row) {
                        let _ = self.explorer.rebuild();
                        self.status_message = Some("Explorer refreshed".to_string());
                        return;
                    }
                    if rect_contains(self.layout.explorer_tree, col, row) {
                        let idx = self.explorer.scroll_y
                            + row.saturating_sub(self.layout.explorer_tree.y) as usize;
                        if idx < self.explorer.nodes.len() {
                            self.focus = Focus::Sidebar;
                            self.explorer.select_index(idx);
                            if let Ok(Some(file_path)) = self.explorer.toggle_or_open() {
                                self.open_file_in_workspace(file_path);
                            }
                        }
                        return;
                    }
                }

                if self.sidebar_visible
                    && self.sidebar_tab == SidebarTab::Search
                    && rect_contains(self.layout.search_list, col, row)
                {
                    let idx = self.project_search.scroll_y
                        + (row.saturating_sub(self.layout.search_list.y) as usize / 2);
                    if idx < self.project_search.results.len() {
                        self.project_search.selected = idx;
                        if let Some(m) = self.project_search.selected_match() {
                            let (path, r, c) = (m.path.clone(), m.row, m.col);
                            self.open_file_in_workspace(path);
                            self.workspace.active_mut().jump_to(r, c);
                        }
                    }
                    return;
                }

                if self.sidebar_visible
                    && self.sidebar_tab == SidebarTab::Git
                    && rect_contains(self.layout.git_list, col, row)
                {
                    let idx = self.git_scroll_y
                        + row.saturating_sub(self.layout.git_list.y) as usize;
                    if idx < self.git.entries.len() {
                        self.focus = Focus::Sidebar;
                        self.git_editing_commit = false;
                        self.git_selected = idx;
                        let full = self.git.full_path(&self.git.entries[idx].path);
                        if full.exists() {
                            self.open_file_in_workspace(full);
                        }
                    }
                    return;
                }

                if self.terminal_visible {
                    let term = self.layout.terminal_area;
                    if term.height > 0
                        && row == term.y
                        && col >= term.x
                        && col < term.x + term.width
                    {
                        self.resizing_terminal = true;
                        self.focus = Focus::Terminal;
                        return;
                    }
                }

                if self.terminal_visible && rect_contains(self.layout.terminal_area, col, row) {
                    self.focus = Focus::Terminal;
                    return;
                }

                if rect_contains(self.layout.editor_text, col, row) {
                    self.focus = Focus::Editor;
                    self.dragging_editor = true;
                    let rect = self.layout.editor_text;
                    let editor = self.workspace.active_mut();
                    let target_row = editor.scroll_y + row.saturating_sub(rect.y) as usize;
                    let target_visual = editor.scroll_x
                        + col.saturating_sub(rect.x + self.layout.gutter_width) as usize;
                    let target_col = editor
                        .buffer
                        .get_line(target_row)
                        .map(|l| line_char_col_at_visual(&l.to_string(), target_visual))
                        .unwrap_or(0);
                    editor.set_cursor_from_click(target_row, target_col, shift);
                }
            }
            MouseEventKind::Down(MouseButton::Middle) => {
                if rect_contains(self.layout.tab_bar, col, row) {
                    for hit in self.layout.tabs.clone() {
                        if col >= hit.start_x && col < hit.end_x {
                            self.flush_lsp_changes();
                            self.workspace.close_tab(hit.idx);
                            self.on_active_tab_changed();
                            return;
                        }
                    }
                }
            }
            MouseEventKind::Drag(MouseButton::Left) => {
                if self.resizing_terminal {
                    let bottom = self.layout.terminal_area.y + self.layout.terminal_area.height;
                    let max_h = bottom.saturating_sub(6).max(4);
                    let new_h = bottom.saturating_sub(row).clamp(4, max_h);
                    self.terminal_height = new_h;
                    return;
                }
                if self.dragging_editor {
                    let rect = self.layout.editor_text;
                    let editor = self.workspace.active_mut();
                    let clamped_y = row.clamp(rect.y, rect.y + rect.height.saturating_sub(1));
                    let target_row = editor.scroll_y + clamped_y.saturating_sub(rect.y) as usize;
                    let target_visual = editor.scroll_x
                        + col.saturating_sub(rect.x + self.layout.gutter_width) as usize;
                    let target_col = editor
                        .buffer
                        .get_line(target_row)
                        .map(|l| line_char_col_at_visual(&l.to_string(), target_visual))
                        .unwrap_or(0);
                    editor.set_cursor_from_click(target_row, target_col, true);
                }
            }
            MouseEventKind::Up(MouseButton::Left) => {
                self.dragging_editor = false;
                self.resizing_terminal = false;
            }
            MouseEventKind::ScrollUp => {
                if self.sidebar_visible
                    && self.sidebar_tab == SidebarTab::Explorer
                    && rect_contains(self.layout.explorer_tree, col, row)
                {
                    self.explorer.scroll_lines(-3);
                } else if self.sidebar_visible
                    && self.sidebar_tab == SidebarTab::Search
                    && rect_contains(self.layout.search_list, col, row)
                {
                    self.project_search.move_up();
                } else if self.sidebar_visible
                    && self.sidebar_tab == SidebarTab::Git
                    && rect_contains(self.layout.git_list, col, row)
                {
                    self.git_selected = self.git_selected.saturating_sub(1);
                } else if rect_contains(self.layout.editor_text, col, row) {
                    self.workspace.active_mut().scroll_lines(-3);
                }
            }
            MouseEventKind::ScrollDown => {
                if self.sidebar_visible
                    && self.sidebar_tab == SidebarTab::Explorer
                    && rect_contains(self.layout.explorer_tree, col, row)
                {
                    self.explorer.scroll_lines(3);
                } else if self.sidebar_visible
                    && self.sidebar_tab == SidebarTab::Search
                    && rect_contains(self.layout.search_list, col, row)
                {
                    self.project_search.move_down();
                } else if self.sidebar_visible
                    && self.sidebar_tab == SidebarTab::Git
                    && rect_contains(self.layout.git_list, col, row)
                {
                    if self.git_selected + 1 < self.git.entries.len() {
                        self.git_selected += 1;
                    }
                } else if rect_contains(self.layout.editor_text, col, row) {
                    self.workspace.active_mut().scroll_lines(3);
                }
            }
            _ => {}
        }
    }
}
