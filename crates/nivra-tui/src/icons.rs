use crate::theme;
use devicons::{icon_for_file, Theme};
use ratatui::style::Color;
use std::path::Path;

pub fn file_icon(path: &Path) -> (String, Color) {
    let icon = icon_for_file(path, &Some(Theme::Dark));
    let color = parse_hex(icon.color).unwrap_or(theme::current().text_muted);
    (icon.icon.to_string(), color)
}

pub fn default_file_icon() -> (&'static str, Color) {
    ("\u{f15b}", theme::current().text_muted)
}

pub fn folder_icon(is_expanded: bool) -> (&'static str, Color) {
    let color = theme::current().dir_color;
    if is_expanded {
        ("\u{f07c}", color)
    } else {
        ("\u{f07b}", color)
    }
}

pub fn chevron(is_expanded: bool) -> &'static str {
    if is_expanded {
        "\u{f47c}"
    } else {
        "\u{f460}"
    }
}

fn parse_hex(hex: &str) -> Option<Color> {
    let hex = hex.strip_prefix('#')?;
    if hex.len() != 6 {
        return None;
    }
    let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
    let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
    let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
    Some(Color::Rgb(r, g, b))
}

pub fn new_file_icon() -> &'static str {
    "\u{ea7f}"
}

pub fn new_folder_icon() -> &'static str {
    "\u{ea80}"
}

pub fn refresh_icon() -> &'static str {
    "\u{f021}"
}