#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditKind {
    Insert,
    Delete,
}

#[derive(Clone, Debug)]
pub struct EditOp {
    pub kind: EditKind,
    pub idx: usize,
    pub text: String,
    pub cursor_before: (usize, usize),
    pub cursor_after: (usize, usize),
}

pub struct History {
    undo_stack: Vec<EditOp>,
    redo_stack: Vec<EditOp>,
    saved_depth: Option<usize>,
    max_entries: usize,
}

impl History {
    pub fn new() -> Self {
        Self {
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            saved_depth: Some(0),
            max_entries: 500,
        }
    }

    pub fn push(&mut self, op: EditOp) {
        // Any new edit after undoing past the last save invalidates that save point.
        if let Some(saved) = self.saved_depth {
            if self.undo_stack.len() < saved {
                self.saved_depth = None;
            }
        }

        if self.undo_stack.len() >= self.max_entries {
            self.undo_stack.remove(0);
            self.saved_depth = self.saved_depth.and_then(|d| d.checked_sub(1));
        }

        self.undo_stack.push(op);
        self.redo_stack.clear();
    }

    pub fn pop_undo(&mut self) -> Option<EditOp> {
        let op = self.undo_stack.pop()?;
        self.redo_stack.push(op.clone());
        Some(op)
    }

    pub fn pop_redo(&mut self) -> Option<EditOp> {
        let op = self.redo_stack.pop()?;
        self.undo_stack.push(op.clone());
        Some(op)
    }

    pub fn mark_saved(&mut self) {
        self.saved_depth = Some(self.undo_stack.len());
    }

    pub fn is_at_saved(&self) -> bool {
        self.saved_depth == Some(self.undo_stack.len())
    }
}
