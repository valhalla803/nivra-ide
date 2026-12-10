use super::{App, Focus};
use crate::layout::{line_char_col_at_visual, rect_contains};
use crossterm::event::{KeyModifiers, MouseButton, MouseEvent, MouseEventKind};
use std::time::{Duration, Instant};

pub(super) const DOUBLE_CLICK_MS: u64 = 400;

impl App {
    pub fn handle_mouse(&mut self, mouse: MouseEvent) {
        if self.handle_overlay_mouse(mouse) {
            return;
        }

        let col = mouse.column;
        let row = mouse.row;
        let shift = mouse.modifiers.contains(KeyModifiers::SHIFT);

        match mouse.kind {
            MouseEventKind::Down(MouseButton::Left) => {
                self.status_message = None;
                if self.handle_chrome_and_sidebar_click(col, row) {
                    return;
                }
                self.handle_editor_click(col, row, shift);
            }
            MouseEventKind::Down(MouseButton::Middle) => {
                if rect_contains(self.layout.tab_bar, col, row) {
                    for hit in self.layout.tabs.clone() {
                        if col >= hit.start_x && col < hit.end_x {
                            self.request_close_tab(hit.idx);
                            return;
                        }
                    }
                }
            }
            MouseEventKind::Drag(MouseButton::Left) => {
                self.handle_mouse_drag(col, row);
            }
            MouseEventKind::Up(MouseButton::Left) => {
                self.dragging_editor = false;
                self.dragging_scrollbar = false;
                self.resizing_terminal = false;
            }
            MouseEventKind::ScrollUp
            | MouseEventKind::ScrollDown
            | MouseEventKind::ScrollLeft
            | MouseEventKind::ScrollRight => {
                self.handle_mouse_scroll(mouse.kind, col, row);
            }
            _ => {}
        }
    }

    fn handle_overlay_mouse(&mut self, mouse: MouseEvent) -> bool {
        let col = mouse.column;
        let row = mouse.row;

        if self.palette.is_some() {
            match mouse.kind {
                MouseEventKind::Down(MouseButton::Left) => {
                    if rect_contains(self.layout.palette_list, col, row) {
                        let rel = row.saturating_sub(self.layout.palette_list.y) as usize;
                        let cmd = self.palette.as_mut().and_then(|p| {
                            let idx = p.scroll_y + rel;
                            if idx < p.filtered.len() {
                                p.selected = idx;
                                p.selected_command()
                            } else {
                                None
                            }
                        });
                        if let Some(id) = cmd {
                            self.palette = None;
                            self.execute_command(id);
                        }
                    } else if !rect_contains(self.layout.palette_popup, col, row) {
                        self.palette = None;
                    }
                }
                MouseEventKind::ScrollUp => {
                    if let Some(p) = self.palette.as_mut() {
                        p.move_up();
                    }
                }
                MouseEventKind::ScrollDown => {
                    if let Some(p) = self.palette.as_mut() {
                        p.move_down();
                    }
                }
                _ => {}
            }
            return true;
        }

        if self.lsp_manager.is_some() {
            match mouse.kind {
                MouseEventKind::Down(MouseButton::Left) => {
                    if rect_contains(self.layout.lsp_manager_list, col, row) {
                        let rel = row.saturating_sub(self.layout.lsp_manager_list.y) as usize;
                        let clicked_spec = self.lsp_manager.as_mut().and_then(|mgr| {
                            let idx = mgr.scroll_y + rel;
                            if idx < mgr.filtered.len() {
                                let already_selected = mgr.selected == idx;
                                mgr.selected = idx;
                                if already_selected {
                                    mgr.selected_spec()
                                } else {
                                    None
                                }
                            } else {
                                None
                            }
                        });
                        if let Some(spec) = clicked_spec {
                            self.install_lsp_server(spec);
                        }
                    } else if !rect_contains(self.layout.lsp_manager_popup, col, row) {
                        self.lsp_manager = None;
                    }
                }
                MouseEventKind::ScrollUp => {
                    if let Some(mgr) = self.lsp_manager.as_mut() {
                        mgr.move_up();
                    }
                }
                MouseEventKind::ScrollDown => {
                    if let Some(mgr) = self.lsp_manager.as_mut() {
                        mgr.move_down();
                    }
                }
                _ => {}
            }
            return true;
        }

        if self.finder.is_some() {
            match mouse.kind {
                MouseEventKind::Down(MouseButton::Left) => {
                    if rect_contains(self.layout.finder_list, col, row) {
                        let rel = row.saturating_sub(self.layout.finder_list.y) as usize;
                        let selected = self.finder.as_mut().and_then(|f| {
                            let idx = f.scroll_y + rel;
                            if idx < f.matches.len() {
                                f.selected = idx;
                                f.selected_path()
                            } else {
                                None
                            }
                        });
                        if let Some(path) = selected {
                            self.finder = None;
                            self.open_file_in_workspace(path);
                        }
                    } else if !rect_contains(self.layout.finder_popup, col, row) {
                        self.finder = None;
                    }
                }
                MouseEventKind::ScrollUp => {
                    if let Some(f) = self.finder.as_mut() {
                        f.move_up();
                    }
                }
                MouseEventKind::ScrollDown => {
                    if let Some(f) = self.finder.as_mut() {
                        f.move_down();
                    }
                }
                _ => {}
            }
            return true;
        }

        if self.modal.is_some() {
            if let MouseEventKind::Down(MouseButton::Left) = mouse.kind {
                if !rect_contains(self.layout.modal_popup, col, row) {
                    self.modal = None;
                }
            }
            return true;
        }

        // Block background clicks while an Explorer prompt is open
        self.prompt.is_some()
    }

    fn handle_editor_click(&mut self, col: u16, row: u16, shift: bool) {
        if self.terminal_visible {
            let term = self.layout.terminal_area;
            if term.height > 0
                && row == term.y
                && col >= term.x
                && col < term.x + term.width
            {
                self.resizing_terminal = true;
                self.set_focus(Focus::Terminal);
                return;
            }
        }

        if self.terminal_visible && rect_contains(self.layout.terminal_area, col, row) {
            self.set_focus(Focus::Terminal);
            return;
        }

        if rect_contains(self.layout.scrollbar_area, col, row) {
            self.set_focus(Focus::Editor);
            self.dragging_scrollbar = true;
            self.scroll_editor_from_scrollbar(row);
            return;
        }

        if self.outline_visible && rect_contains(self.layout.outline_area, col, row) {
            let rel = row.saturating_sub(self.layout.outline_area.y) as usize;
            if let Some(&target_line) = self.layout.outline_lines.get(rel) {
                self.set_focus(Focus::Editor);
                self.workspace.active_mut().jump_to(target_line, 0);
            }
            return;
        }

        if rect_contains(self.layout.editor_text, col, row) {
            // Clicking into the editor closes the search bar so typing edits immediately
            self.search = None;
            self.set_focus(Focus::Editor);
            self.dragging_editor = true;

            let now = Instant::now();
            let same_spot = self.last_click_pos == (col, row)
                && self.last_click_time.is_some_and(|t| {
                    now.duration_since(t) <= Duration::from_millis(DOUBLE_CLICK_MS)
                });
            if same_spot {
                self.click_streak = (self.click_streak % 3) + 1;
            } else {
                self.click_streak = 1;
            }
            self.last_click_pos = (col, row);
            self.last_click_time = Some(now);

            let rect = self.layout.editor_text;
            let text_start_x = rect.x + self.layout.gutter_width;
            let editor = self.workspace.active_mut();
            let target_row = editor.scroll_y + row.saturating_sub(rect.y) as usize;
            let target_col = if col < text_start_x {
                // Gutter click places cursor at column 0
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

            editor.set_cursor_from_click(target_row, target_col, shift);
            if !shift {
                match self.click_streak {
                    2 => editor.select_word_at_cursor(),
                    3 => editor.select_line_at_cursor(),
                    _ => {}
                }
            }
        }
    }

    pub(super) fn scroll_editor_from_scrollbar(&mut self, row: u16) {
        let area = self.layout.scrollbar_area;
        if area.height == 0 {
            return;
        }
        let clamped_y = row.clamp(area.y, area.y + area.height.saturating_sub(1));
        let rel_row = clamped_y.saturating_sub(area.y) as usize;
        let rows = area.height as usize;
        let view_h = self.last_view_height;
        let editor = self.workspace.active_mut();
        let total = editor.buffer.len_lines().max(1);
        let max_scroll = total.saturating_sub(view_h);
        editor.follow_cursor = false;
        if rows <= 1 || max_scroll == 0 {
            editor.scroll_y = 0;
        } else {
            editor.scroll_y = (rel_row * max_scroll) / (rows - 1);
        }
    }
}
