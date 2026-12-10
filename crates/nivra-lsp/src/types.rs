use crate::registry::LspLanguage;
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum DiagnosticSeverity {
    Error = 1,
    Warning = 2,
    Information = 3,
    Hint = 4,
}

impl DiagnosticSeverity {
    pub fn from_lsp(value: u64) -> Self {
        match value {
            1 => Self::Error,
            2 => Self::Warning,
            3 => Self::Information,
            _ => Self::Hint,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Diagnostic {
    pub start_line: usize,
    pub start_col: usize,
    pub end_line: usize,
    pub end_col: usize,
    pub severity: DiagnosticSeverity,
    pub message: String,
    pub source: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CompletionKind {
    Method,
    Function,
    Field,
    Variable,
    Struct,
    Module,
    Keyword,
    Constant,
    Enum,
    Trait,
    Other,
}

impl CompletionKind {
    pub fn from_lsp(value: u64) -> Self {
        match value {
            2 | 4 => Self::Method,
            3 => Self::Function,
            5 | 10 => Self::Field,
            6 => Self::Variable,
            7 | 22 => Self::Struct,
            8 => Self::Trait,
            9 => Self::Module,
            13 | 20 => Self::Enum,
            14 => Self::Keyword,
            21 => Self::Constant,
            _ => Self::Other,
        }
    }
}

#[derive(Clone, Debug)]
pub struct CompletionItem {
    pub label: String,
    pub insert_text: String,
    pub filter_text: String,
    pub detail: Option<String>,
    pub kind: CompletionKind,
    /// Optional single/multi-line LSP textEdit range: `(start_line, start_col_utf16, end_line, end_col_utf16)`.
    pub replace_range: Option<(usize, usize, usize, usize)>,
}

#[derive(Clone, Debug)]
pub struct LocationTarget {
    pub path: PathBuf,
    pub line: usize,
    pub col: usize,
}

#[derive(Clone, Debug)]
pub struct HoverInfo {
    pub contents: String,
    pub line: usize,
    pub col: usize,
}

#[derive(Clone, Debug)]
pub enum LspEvent {
    ServerStarted { lang: LspLanguage },
    ServerError { lang: LspLanguage, message: String },
    Progress { lang: LspLanguage, message: Option<String> },
    Diagnostics { path: PathBuf, items: Vec<Diagnostic> },
    PullDiagnostics { path: PathBuf, items: Vec<Diagnostic> },
    DiagnosticRefresh { lang: LspLanguage },
    Completions { path: PathBuf, seq: u64, items: Vec<CompletionItem> },
    Definition { seq: u64, target: Option<LocationTarget> },
    Hover { seq: u64, info: Option<HoverInfo> },
}