use ratatui::style::Color;
use std::sync::atomic::{AtomicUsize, Ordering};

pub struct Theme {
    pub name: &'static str,
    pub syntax_theme: &'static str,
    pub bg_bar: Color,
    pub bg_surface: Color,
    pub bg_selection: Color,
    pub bg_match: Color,
    pub bg_match_active: Color,
    pub border: Color,
    pub indent_guide: Color,
    pub accent: Color,
    pub dir_color: Color,
    pub text_main: Color,
    pub text_muted: Color,
    pub dirty: Color,
    pub warning: Color,
    pub error: Color,
}

const THEMES: &[Theme] = &[
    Theme {
        name: "Catppuccin Mocha",
        syntax_theme: "base16-ocean.dark",
        bg_bar: Color::Rgb(24, 24, 37),
        bg_surface: Color::Rgb(42, 43, 60),
        bg_selection: Color::Rgb(69, 71, 90),
        bg_match: Color::Rgb(74, 68, 56),
        bg_match_active: Color::Rgb(138, 108, 60),
        border: Color::Rgb(69, 71, 90),
        indent_guide: Color::Rgb(55, 57, 74),
        accent: Color::Rgb(180, 190, 254),
        dir_color: Color::Rgb(137, 180, 250),
        text_main: Color::Rgb(205, 214, 244),
        text_muted: Color::Rgb(127, 132, 156),
        dirty: Color::Rgb(249, 226, 175),
        warning: Color::Rgb(249, 226, 175),
        error: Color::Rgb(243, 139, 168),
    },
    Theme {
        name: "Tokyo Night",
        syntax_theme: "base16-eighties.dark",
        bg_bar: Color::Rgb(22, 22, 30),
        bg_surface: Color::Rgb(36, 40, 59),
        bg_selection: Color::Rgb(51, 70, 124),
        bg_match: Color::Rgb(61, 89, 161),
        bg_match_active: Color::Rgb(158, 120, 62),
        border: Color::Rgb(59, 66, 97),
        indent_guide: Color::Rgb(41, 46, 66),
        accent: Color::Rgb(122, 162, 247),
        dir_color: Color::Rgb(125, 207, 255),
        text_main: Color::Rgb(192, 202, 245),
        text_muted: Color::Rgb(86, 95, 137),
        dirty: Color::Rgb(224, 175, 104),
        warning: Color::Rgb(224, 175, 104),
        error: Color::Rgb(247, 118, 142),
    },
    Theme {
        name: "Gruvbox Dark",
        syntax_theme: "base16-mocha.dark",
        bg_bar: Color::Rgb(29, 32, 33),
        bg_surface: Color::Rgb(50, 48, 47),
        bg_selection: Color::Rgb(80, 73, 69),
        bg_match: Color::Rgb(102, 92, 84),
        bg_match_active: Color::Rgb(181, 118, 20),
        border: Color::Rgb(80, 73, 69),
        indent_guide: Color::Rgb(60, 56, 54),
        accent: Color::Rgb(250, 189, 47),
        dir_color: Color::Rgb(131, 165, 152),
        text_main: Color::Rgb(235, 219, 178),
        text_muted: Color::Rgb(146, 131, 116),
        dirty: Color::Rgb(254, 128, 25),
        warning: Color::Rgb(250, 189, 47),
        error: Color::Rgb(251, 73, 52),
    },
];

static CURRENT: AtomicUsize = AtomicUsize::new(0);

pub fn current() -> &'static Theme {
    &THEMES[CURRENT.load(Ordering::Relaxed) % THEMES.len()]
}

pub fn cycle() -> &'static Theme {
    let next = (CURRENT.load(Ordering::Relaxed) + 1) % THEMES.len();
    CURRENT.store(next, Ordering::Relaxed);
    &THEMES[next]
}

pub fn rgb_tuple(color: Color) -> (u8, u8, u8) {
    match color {
        Color::Rgb(r, g, b) => (r, g, b),
        _ => (205, 214, 244),
    }
}
