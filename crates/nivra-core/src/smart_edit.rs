pub const INDENT_SIZE: usize = 4;

pub fn closing_pair(open: char) -> Option<char> {
    match open {
        '(' => Some(')'),
        '[' => Some(']'),
        '{' => Some('}'),
        '"' => Some('"'),
        '\'' => Some('\''),
        '`' => Some('`'),
        _ => None,
    }
}

pub fn is_closing_char(c: char) -> bool {
    matches!(c, ')' | ']' | '}' | '"' | '\'' | '`')
}

pub fn is_matching_pair(open: char, close: char) -> bool {
    closing_pair(open) == Some(close)
}

pub fn should_auto_close(c: char, prev: Option<char>, next: Option<char>) -> bool {
    // Avoid auto-closing when the cursor is immediately before a word character.
    if let Some(n) = next {
        if n.is_alphanumeric() || n == '_' {
            return false;
        }
    }

    // For quotes, also skip if directly after an identifier (e.g. Rust lifetimes or contractions).
    if matches!(c, '"' | '\'' | '`') {
        if let Some(p) = prev {
            if p.is_alphanumeric() || p == '_' || p == '\\' {
                return false;
            }
        }
    }

    true
}

pub fn leading_whitespace(line: &str) -> String {
    line.chars()
        .take_while(|c| *c == ' ' || *c == '\t')
        .collect()
}

pub fn should_increase_indent(before_cursor: &str) -> bool {
    let trimmed = before_cursor.trim_end();
    if trimmed.is_empty() {
        return false;
    }

    if trimmed.ends_with([':', '{', '(', '[']) {
        return true;
    }

    // Common block-opening keywords in Lua, Ruby, Shell, etc.
    let last_word = trimmed
        .rsplit(|c: char| !c.is_alphanumeric() && c != '_')
        .next()
        .unwrap_or("");
    matches!(last_word, "do" | "then")
}

pub fn is_between_brackets(prev: Option<char>, next: Option<char>) -> bool {
    matches!(
        (prev, next),
        (Some('{'), Some('}')) | (Some('('), Some(')')) | (Some('['), Some(']'))
    )
}

pub fn comment_prefix(ext: &str) -> &'static str {
    match ext.to_lowercase().as_str() {
        "py" | "sh" | "bash" | "zsh" | "rb" | "yaml" | "yml" | "toml" | "r" | "pl" | "conf" => {
            "#"
        }
        "lua" | "sql" | "hs" => "--",
        "lisp" | "clj" | "asm" | "ini" => ";",
        _ => "//",
    }
}
