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

fn find_in_buffer(buffer: &Rope, query: &str, case_sensitive: bool) -> Vec<SearchMatch> {
    if query.is_empty() {
        return Vec::new();
    }

    let query_chars: Vec<char> = if case_sensitive {
        query.chars().collect()
    } else {
        query.chars().flat_map(|c| c.to_lowercase()).collect()
    };
    let q_len = query_chars.len();
    if q_len == 0 {
        return Vec::new();
    }

    let mut matches = Vec::new();

    for (row, line) in buffer.lines().enumerate() {
        let line_str = line.to_string();
        let trimmed = line_str.trim_end_matches(&['\r', '\n'][..]);
        let line_chars: Vec<char> = trimmed.chars().collect();
        if line_chars.len() < q_len {
            continue;
        }

        let line_start_char = buffer.line_to_char(row);
        let mut col = 0;

        while col + q_len <= line_chars.len() {
            let is_match = (0..q_len).all(|i| {
                let lc = line_chars[col + i];
                if case_sensitive {
                    lc == query_chars[i]
                } else {
                    lc.to_lowercase().next() == Some(query_chars[i])
                }
            });

            if is_match {
                matches.push(SearchMatch {
                    row,
                    start_col: col,
                    end_col: col + q_len,
                    start_char: line_start_char + col,
                    end_char: line_start_char + col + q_len,
                });
                col += q_len;
            } else {
                col += 1;
            }
        }
    }

    matches
}
