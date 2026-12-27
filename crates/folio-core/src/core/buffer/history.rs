use super::selection::Selection;

/// Reversible edit operation recorded by `TextBuffer`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EditTransaction {
    pub range_start: usize,
    pub deleted: String,
    pub inserted: String,
    pub before: Selection,
    pub after: Selection,
    pub prev_revision: usize,
    pub next_revision: usize,
}

/// Undo/redo stack with simple single-character typing coalescing.
#[derive(Clone, Debug, Default)]
pub struct History {
    undo_stack: Vec<EditTransaction>,
    redo_stack: Vec<EditTransaction>,
    next_revision: usize,
}

impl History {
    pub fn new() -> Self {
        Self {
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            next_revision: 1,
        }
    }

    pub fn record(
        &mut self,
        range_start: usize,
        deleted: String,
        inserted: String,
        before: Selection,
        after: Selection,
        current_revision: usize,
    ) -> usize {
        self.redo_stack.clear();

        if let Some(last) = self.undo_stack.last_mut()
            && Self::can_coalesce(last, range_start, &deleted, &inserted)
        {
            last.inserted.push_str(&inserted);
            last.after = after;
            return last.next_revision;
        }

        let new_rev = self.next_revision;
        self.next_revision += 1;
        self.undo_stack.push(EditTransaction {
            range_start,
            deleted,
            inserted,
            before,
            after,
            prev_revision: current_revision,
            next_revision: new_rev,
        });
        new_rev
    }

    pub fn pop_undo(&mut self) -> Option<EditTransaction> {
        self.undo_stack.pop()
    }

    pub fn push_redo(&mut self, tx: EditTransaction) {
        self.redo_stack.push(tx);
    }

    pub fn pop_redo(&mut self) -> Option<EditTransaction> {
        self.redo_stack.pop()
    }

    pub fn push_undo(&mut self, tx: EditTransaction) {
        self.undo_stack.push(tx);
    }

    fn can_coalesce(
        last: &EditTransaction,
        range_start: usize,
        deleted: &str,
        inserted: &str,
    ) -> bool {
        if !last.deleted.is_empty() || !deleted.is_empty() {
            return false;
        }
        let mut chars = inserted.chars();
        let Some(ch) = chars.next() else {
            return false;
        };
        if chars.next().is_some() || ch.is_whitespace() {
            return false;
        }
        last.after.is_empty()
            && last.after.head == range_start
            && !last.inserted.ends_with(char::is_whitespace)
    }
}
