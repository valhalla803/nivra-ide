mod activity_bar;
mod completion;
mod editor;
mod explorer;
mod finder;
mod hover;
mod modal;
mod palette;
mod project_search;
mod status_bar;
mod terminal;
mod git;

use crate::app::{App, SidebarTab};
use ratatui::{
    layout::{Constraint, Direction, Layout},
    Frame,
};

pub fn render(frame: &mut Frame, app: &mut App) {
    let main_layout = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(1), Constraint::Length(1)])
        .split(frame.area());

    let (activity_area, sidebar_area, editor_area) = if app.sidebar_visible {
        let cols = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([
                Constraint::Length(4),
                Constraint::Length(32),
                Constraint::Min(1),
            ])
            .split(main_layout[0]);
        (cols[0], Some(cols[1]), cols[2])
    } else {
        let cols = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Length(4), Constraint::Min(1)])
            .split(main_layout[0]);
        (cols[0], None, cols[1])
    };

    app.layout.activity_bar = activity_area;
    app.layout.explorer_tree = Default::default();
    app.layout.search_list = Default::default();
    app.layout.explorer_tree = Default::default();
    app.layout.explorer_btn_new_file = Default::default();
    app.layout.explorer_btn_new_folder = Default::default();
    app.layout.explorer_btn_refresh = Default::default();
    app.layout.terminal_area = Default::default();
    app.layout.git_list = Default::default();

    activity_bar::render(frame, app, activity_area);

    if let Some(area) = sidebar_area {
        match app.sidebar_tab {
            SidebarTab::Explorer => explorer::render(frame, app, area),
            SidebarTab::Search => project_search::render(frame, app, area),
            SidebarTab::Git => git::render(frame, app, area),
        }
    }

    if app.terminal_visible {
        let term_h = app
            .terminal_height
            .min(editor_area.height.saturating_sub(5))
            .max(4);
        let split = Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Min(4), Constraint::Length(term_h)])
            .split(editor_area);
        editor::render(frame, app, split[0]);
        terminal::render(frame, app, split[1]);
    } else {
        editor::render(frame, app, editor_area);
    }
    completion::render(frame, app);
    hover::render(frame, app);
    status_bar::render(frame, app, main_layout[1]);


    if app.finder.is_some() {
        finder::render(frame, app);
    }
    if app.palette.is_some() {
        palette::render(frame, app);
    }
    if app.modal.is_some() {
        modal::render(frame, app);
    }
}
