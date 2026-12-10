use ropey::Rope;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SearchMatch {
    pub row: usize,
    pub start_col: usize,
    pub end_col: usize,
    pub start_char: usize,
    pub end_char: usize,
}

pub struct SearchState {
    pub query: String,
    pub replace: String,
    pub case_sensitive: bool,
    pub matches: Vec<SearchMatch>,
    pub current: Option<usize>,
}

impl SearchState {
    pub fn new(initial_query: String) -> Self {
        Self {
            query: initial_query,
            replace: String::new(),
            case_sensitive: false,
            matches: Vec::new(),
            current: None,
        }
    }

    pub fn update(&mut self, buffer: &Rope, cursor: (usize, usize)) {
        self.matches = find_in_buffer(buffer, &self.query, self.case_sensitive);
        if self.matches.is_empty() {
            self.current = None;
            return;
        }

        // Jump to the first match at or after the cursor, wrapping around if needed.
        self.current = self
            .matches
            .iter()
            .position(|m| (m.row, m.start_col) >= cursor)
            .or(Some(0));
    }

    pub fn current_match(&self) -> Option<&SearchMatch> {
        self.current.and_then(|idx| self.matches.get(idx))
    }

    pub fn next_match(&mut self) -> Option<&SearchMatch> {
        if self.matches.is_empty() {
            self.current = None;
            return None;
        }
        let next = match self.current {
            Some(idx) => (idx + 1) % self.matches.len(),
            None => 0,
        };
        self.current = Some(next);
        self.matches.get(next)
    }

    pub fn prev_match(&mut self) -> Option<&SearchMatch> {
        if self.matches.is_empty() {
            self.current = None;
            return None;
        }
        let prev = match self.current {
            Some(0) | None => self.matches.len() - 1,
            Some(idx) => idx - 1,
        };
        self.current = Some(prev);
        self.matches.get(prev)
    }
}

/// Build a folded string alongside a map from folded byte offset -> original char index.
fn build_folded(text: &str, case_sensitive: bool) -> (String, Vec<usize>) {
    if case_sensitive {
        let mut map = Vec::with_capacity(text.len() + 1);
        for (char_idx, c) in text.chars().enumerate() {
            for _ in 0..c.len_utf8() {
                map.push(char_idx);
            }
        }
        map.push(text.chars().count());
        (text.to_string(), map)
    } else {
        let mut folded = String::with_capacity(text.len());
        let mut map = Vec::with_capacity(text.len() + 1);
        let mut total_chars = 0usize;
        for (char_idx, c) in text.chars().enumerate() {
            total_chars = char_idx + 1;
            for lc in c.to_lowercase() {
                let mut buf = [0u8; 4];
                let s = lc.encode_utf8(&mut buf);
                folded.push_str(s);
                for _ in 0..s.len() {
                    map.push(char_idx);
                }
            }
        }
        map.push(total_chars);
        (folded, map)
    }
}

fn find_in_buffer(buffer: &Rope, query: &str, case_sensitive: bool) -> Vec<SearchMatch> {
    if query.is_empty() {
        return Vec::new();
    }

    // Multi-line query: search across the whole buffer text.
    if query.contains('\n') || query.contains('\r') {
        let norm_query = query.replace("\r\n", "\n").replace('\r', "\n");
        let needle = if case_sensitive {
            norm_query
        } else {
            norm_query.to_lowercase()
        };
        if needle.is_empty() {
            return Vec::new();
        }

        let full = buffer.to_string();
        let (haystack, byte_to_char) = build_folded(&full, case_sensitive);
        let mut matches = Vec::new();
        let mut offset = 0usize;
        while offset <= haystack.len() {
            let Some(rel) = haystack[offset..].find(&needle) else {
                break;
            };
            let start_byte = offset + rel;
            let end_byte = start_byte + needle.len();
            let start_char = byte_to_char[start_byte];
            let end_char = byte_to_char[end_byte];
            let row = buffer.char_to_line(start_char);
            let line_start = buffer.line_to_char(row);
            let start_col = start_char - line_start;
            let line_end_col = buffer
                .line(row)
                .to_string()
                .trim_end_matches(&['\r', '\n'][..])
                .chars()
                .count();
            let end_row = buffer.char_to_line(end_char.saturating_sub(1).max(start_char));
            let end_col = if end_row == row {
                end_char - line_start
            } else {
                line_end_col
            };
            matches.push(SearchMatch {
                row,
                start_col,
                end_col,
                start_char,
                end_char,
            });
            offset = end_byte.max(start_byte + 1);
        }
        return matches;
    }

    let needle = if case_sensitive {
        query.to_string()
    } else {
        query.to_lowercase()
    };
    if needle.is_empty() {
        return Vec::new();
    }

    let mut matches = Vec::new();

    for (row, line) in buffer.lines().enumerate() {
        let line_str = line.to_string();
        let trimmed = line_str.trim_end_matches(&['\r', '\n'][..]);
        if trimmed.is_empty() {
            continue;
        }

        let (haystack, byte_to_char) = build_folded(trimmed, case_sensitive);
        let line_start_char = buffer.line_to_char(row);
        let mut offset = 0usize;

        while offset <= haystack.len() {
            let Some(rel) = haystack[offset..].find(&needle) else {
                break;
            };
            let start_byte = offset + rel;
            let end_byte = start_byte + needle.len();
            let start_col = byte_to_char[start_byte];
            let end_col = byte_to_char[end_byte];
            if end_col > start_col {
                matches.push(SearchMatch {
                    row,
                    start_col,
                    end_col,
                    start_char: line_start_char + start_col,
                    end_char: line_start_char + end_col,
                });
            }
            offset = end_byte.max(start_byte + 1);
        }
    }

    matches
}
