use crate::project::Project;
use std::collections::VecDeque;

/// Deep-snapshot undo/redo history with drag coalescing and bounded memory.
#[derive(Debug)]
pub struct UndoHistory {
    undo_stack: VecDeque<(String, Project)>,
    redo_stack: VecDeque<(String, Project)>,
    max_steps: usize,
    last_coalesce_tag: Option<String>,
}

impl Default for UndoHistory {
    fn default() -> Self {
        Self::new(80)
    }
}

impl UndoHistory {
    pub fn new(max_steps: usize) -> Self {
        Self {
            undo_stack: VecDeque::new(),
            redo_stack: VecDeque::new(),
            max_steps: max_steps.max(10),
            last_coalesce_tag: None,
        }
    }

    /// Record a state snapshot before mutating the project.
    pub fn push(&mut self, label: impl Into<String>, snapshot: &Project) {
        let label = label.into();
        self.redo_stack.clear();
        self.last_coalesce_tag = None;
        self.undo_stack.push_back((label, snapshot.clone()));
        while self.undo_stack.len() > self.max_steps {
            self.undo_stack.pop_front();
        }
    }

    /// Coalesce rapid slider/drag edits sharing the same tag into a single undo step.
    pub fn push_coalesced(&mut self, tag: &str, label: impl Into<String>, snapshot: &Project) {
        if self.last_coalesce_tag.as_deref() == Some(tag) {
            return;
        }
        self.redo_stack.clear();
        self.last_coalesce_tag = Some(tag.to_string());
        self.undo_stack.push_back((label.into(), snapshot.clone()));
        while self.undo_stack.len() > self.max_steps {
            self.undo_stack.pop_front();
        }
    }

    pub fn end_coalesce(&mut self) {
        self.last_coalesce_tag = None;
    }

    pub fn undo(&mut self, current: &Project) -> Option<(String, Project)> {
        let (label, prev) = self.undo_stack.pop_back()?;
        self.last_coalesce_tag = None;
        self.redo_stack.push_back((label.clone(), current.clone()));
        Some((label, prev))
    }

    pub fn redo(&mut self, current: &Project) -> Option<(String, Project)> {
        let (label, next) = self.redo_stack.pop_back()?;
        self.last_coalesce_tag = None;
        self.undo_stack.push_back((label.clone(), current.clone()));
        Some((label, next))
    }

    pub fn can_undo(&self) -> bool {
        !self.undo_stack.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo_stack.is_empty()
    }

    pub fn undo_label(&self) -> Option<&str> {
        self.undo_stack.back().map(|(l, _)| l.as_str())
    }

    pub fn redo_label(&self) -> Option<&str> {
        self.redo_stack.back().map(|(l, _)| l.as_str())
    }

    pub fn clear(&mut self) {
        self.undo_stack.clear();
        self.redo_stack.clear();
        self.last_coalesce_tag = None;
    }
}
