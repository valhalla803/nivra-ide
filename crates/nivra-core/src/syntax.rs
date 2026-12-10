use ropey::Rope;
use std::path::Path;
use syntect::easy::HighlightLines;
use syntect::highlighting::{Theme, ThemeSet};
use syntect::parsing::{SyntaxReference, SyntaxSet};

const MAX_HIGHLIGHT_LINES: usize = 15_000;
const MAX_HIGHLIGHT_LINE_BYTES: usize = 4_096;
const FALLBACK_RGB: (u8, u8, u8) = (205, 214, 244);

#[derive(Clone, Debug)]
pub struct HighlightSpan {
    pub text: String,
    pub rgb: (u8, u8, u8),
}

pub struct SyntaxHighlighter {
    syntax_set: SyntaxSet,
    theme: Theme,
}

impl SyntaxHighlighter {
    pub fn new() -> Self {
        let syntax_set = SyntaxSet::load_defaults_newlines();
        let theme_set = ThemeSet::load_defaults();
        let theme = theme_set.themes["base16-ocean.dark"].clone();

        Self { syntax_set, theme }
    }

    pub fn highlight(&self, buffer: &Rope, path: Option<&Path>) -> (String, Vec<Vec<HighlightSpan>>) {
        let first_line = if buffer.len_lines() > 0 {
            buffer.line(0).to_string()
        } else {
            String::new()
        };

        let syntax = self.detect_syntax(path, &first_line);

        // Skip expensive full-buffer highlighting on very large files to keep editing responsive.
        if buffer.len_lines() > MAX_HIGHLIGHT_LINES {
            return (syntax.name.clone(), Vec::new());
        }

        let mut h = HighlightLines::new(syntax, &self.theme);
        let mut lines = Vec::with_capacity(buffer.len_lines());

        for line in buffer.lines() {
            let line_str = line.to_string();
            let clean = line_str.trim_end_matches(&['\r', '\n'][..]);
            let fallback_spans = || {
                if clean.is_empty() {
                    Vec::new()
                } else {
                    vec![HighlightSpan {
                        text: clean.to_string(),
                        rgb: FALLBACK_RGB,
                    }]
                }
            };

            if line_str.len() > MAX_HIGHLIGHT_LINE_BYTES {
                lines.push(fallback_spans());
                continue;
            }

            let spans = match h.highlight_line(&line_str, &self.syntax_set) {
                Ok(ranges) => ranges
                    .into_iter()
                    .filter_map(|(style, text)| {
                        let clean_seg = text.trim_end_matches(&['\r', '\n'][..]);
                        if clean_seg.is_empty() {
                            return None;
                        }
                        let fg = style.foreground;
                        Some(HighlightSpan {
                            text: clean_seg.to_string(),
                            rgb: (fg.r, fg.g, fg.b),
                        })
                    })
                    .collect(),
                Err(_) => fallback_spans(),
            };
            lines.push(spans);
        }

        (syntax.name.clone(), lines)
    }

    fn detect_syntax(&self, path: Option<&Path>, first_line: &str) -> &SyntaxReference {
        if let Some(p) = path {
            if let Some(ext) = p.extension().and_then(|e| e.to_str()) {
                if let Some(syntax) = self.syntax_set.find_syntax_by_extension(ext) {
                    return syntax;
                }
            }
            // Fallback to full filename for extensionless files like Makefile or Dockerfile.
            if let Some(name) = p.file_name().and_then(|n| n.to_str()) {
                if let Some(syntax) = self.syntax_set.find_syntax_by_extension(name) {
                    return syntax;
                }
            }
        }

        if let Some(syntax) = self.syntax_set.find_syntax_by_first_line(first_line) {
            return syntax;
        }

        self.syntax_set.find_syntax_plain_text()
    }

    pub fn set_theme(&mut self, theme_name: &str) {
        let theme_set = ThemeSet::load_defaults();
        if let Some(theme) = theme_set.themes.get(theme_name) {
            self.theme = theme.clone();
        }
    }
}