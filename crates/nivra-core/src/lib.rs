pub mod editor;
pub mod explorer;
pub mod finder;
pub mod history;
pub mod syntax;
pub mod workspace;
pub mod smart_edit;
pub mod search;
pub mod project_search;
pub mod git;

pub use git::{GitEntry, GitState};
pub use editor::Editor;
pub use explorer::{FileExplorer, TreeNode};
pub use finder::{FinderEntry, FinderMatch, QuickFinder};
pub use syntax::{HighlightSpan, SyntaxHighlighter};
pub use workspace::Workspace;
pub use search::{SearchMatch, SearchState};
pub use project_search::{ProjectMatch, ProjectSearch};