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
    pub group: u64,
}

pub struct History {
    undo_stack: Vec<EditOp>,
    redo_stack: Vec<EditOp>,
    saved_depth: Option<usize>,
    max_entries: usize,
    next_group: u64,
    active_group: Option<u64>,
    group_depth: usize,
}

impl History {
    pub fn new() -> Self {
        Self {
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            saved_depth: Some(0),
            max_entries: 2000,
            next_group: 1,
            active_group: None,
            group_depth: 0,
        }
    }

    pub fn begin_group(&mut self) {
        self.group_depth += 1;
        if self.active_group.is_none() {
            let id = self.next_group;
            self.next_group = self.next_group.wrapping_add(1).max(1);
            self.active_group = Some(id);
        }
    }

    pub fn end_group(&mut self) {
        if self.group_depth > 0 {
            self.group_depth -= 1;
            if self.group_depth == 0 {
                self.active_group = None;
            }
        } else {
            self.active_group = None;
        }
    }

    pub fn push(&mut self, mut op: EditOp) {
        if op.group == 0 {
            op.group = match self.active_group {
                Some(g) => g,
                None => {
                    let id = self.next_group;
                    self.next_group = self.next_group.wrapping_add(1).max(1);
                    id
                }
            };
        }

        // Any new edit after undoing past the last save invalidates that save point.
        if let Some(saved) = self.saved_depth {
            if self.undo_stack.len() < saved {
                self.saved_depth = None;
            }
        }

        if self.undo_stack.len() >= self.max_entries {
            let oldest_group = self.undo_stack[0].group;
            while self
                .undo_stack
                .first()
                .is_some_and(|first| first.group == oldest_group)
            {
                self.undo_stack.remove(0);
                self.saved_depth = self.saved_depth.and_then(|d| d.checked_sub(1));
                if oldest_group == 0 {
                    break;
                }
            }
        }

        self.undo_stack.push(op);
        self.redo_stack.clear();
    }

    pub fn pop_undo_group(&mut self) -> Vec<EditOp> {
        let Some(first) = self.undo_stack.pop() else {
            return Vec::new();
        };
        let group = first.group;
        self.redo_stack.push(first.clone());
        let mut ops = vec![first];

        while let Some(next) = self.undo_stack.last() {
            if next.group == group {
                let op = self.undo_stack.pop().unwrap();
                self.redo_stack.push(op.clone());
                ops.push(op);
            } else {
                break;
            }
        }
        ops
    }

    pub fn pop_redo_group(&mut self) -> Vec<EditOp> {
        let Some(first) = self.redo_stack.pop() else {
            return Vec::new();
        };
        let group = first.group;
        self.undo_stack.push(first.clone());
        let mut ops = vec![first];

        while let Some(next) = self.redo_stack.last() {
            if next.group == group {
                let op = self.redo_stack.pop().unwrap();
                self.undo_stack.push(op.clone());
                ops.push(op);
            } else {
                break;
            }
        }
        ops
    }

    pub fn mark_saved(&mut self) {
        self.saved_depth = Some(self.undo_stack.len());
    }

    pub fn is_at_saved(&self) -> bool {
        self.saved_depth == Some(self.undo_stack.len())
    }
}
