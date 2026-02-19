use crate::diff::{DiffLine, FileDiff, LineKind};
use crate::gh::{PendingComment, PrMeta, PullRequest, ReviewComment};

#[derive(Debug, Clone, Default)]
pub struct VisualSelection {
    pub anchor: Option<usize>,
}

#[derive(Debug, Clone, Default)]
pub struct ReviewState {
    pub pr: Option<PullRequest>,
    pub pr_meta: Option<PrMeta>,
    pub files: Vec<FileDiff>,
    pub selected_file: usize,
    pub cursor: usize,
    pub scroll: usize,
    pub visual: VisualSelection,
    pub pending_comments: Vec<PendingComment>,
    pub comments: Vec<ReviewComment>,
    pub loading: bool,
}

impl ReviewState {
    pub fn active_file(&self) -> Option<&FileDiff> {
        self.files.get(self.selected_file)
    }

    pub fn active_lines(&self) -> &[DiffLine] {
        if let Some(file) = self.active_file() {
            if let Some(h) = file.hunks.first() {
                return &h.lines;
            }
        }
        &[]
    }

    pub fn move_down(&mut self) {
        let len = self.active_lines().len();
        if len == 0 {
            self.cursor = 0;
            return;
        }
        self.cursor = (self.cursor + 1).min(len.saturating_sub(1));
        self.keep_cursor_visible(20);
    }

    pub fn move_up(&mut self) {
        self.cursor = self.cursor.saturating_sub(1);
        self.keep_cursor_visible(20);
    }

    pub fn page_down(&mut self) {
        let len = self.active_lines().len();
        if len == 0 {
            return;
        }
        self.cursor = (self.cursor + 10).min(len.saturating_sub(1));
        self.keep_cursor_visible(20);
    }

    pub fn page_up(&mut self) {
        self.cursor = self.cursor.saturating_sub(10);
        self.keep_cursor_visible(20);
    }

    pub fn next_file(&mut self) {
        if self.selected_file + 1 < self.files.len() {
            self.selected_file += 1;
            self.cursor = 0;
            self.scroll = 0;
            self.visual.anchor = None;
        }
    }

    pub fn prev_file(&mut self) {
        if self.selected_file > 0 {
            self.selected_file -= 1;
            self.cursor = 0;
            self.scroll = 0;
            self.visual.anchor = None;
        }
    }

    pub fn keep_cursor_visible(&mut self, viewport_height: usize) {
        if self.cursor < self.scroll {
            self.scroll = self.cursor;
        } else if self.cursor >= self.scroll.saturating_add(viewport_height) {
            self.scroll = self
                .cursor
                .saturating_sub(viewport_height.saturating_sub(1));
        }
    }

    pub fn toggle_visual_mode(&mut self) {
        if self.visual.anchor.is_some() {
            self.visual.anchor = None;
        } else {
            self.visual.anchor = Some(self.cursor);
        }
    }

    pub fn clear_visual(&mut self) {
        self.visual.anchor = None;
    }

    pub fn selection_bounds(&self) -> (usize, usize) {
        if let Some(anchor) = self.visual.anchor {
            if anchor <= self.cursor {
                (anchor, self.cursor)
            } else {
                (self.cursor, anchor)
            }
        } else {
            (self.cursor, self.cursor)
        }
    }

    pub fn validate_comment_selection(&self) -> Result<(), &'static str> {
        let lines = self.active_lines();
        if lines.is_empty() || self.cursor >= lines.len() {
            return Err("No diff line selected");
        }
        let (start, end) = self.selection_bounds();
        let mut side: Option<&'static str> = None;
        let mut last_line: Option<u32> = None;
        for line in &lines[start..=end] {
            if line.kind == LineKind::HunkHeader {
                return Err("Cannot comment on hunk headers");
            }
            let (resolved_side, resolved_ln) = resolve_side_line(line)?;
            if let Some(s) = side {
                if s != resolved_side {
                    return Err("Cannot comment across diff sides");
                }
            } else {
                side = Some(resolved_side);
            }
            if let Some(prev) = last_line {
                if resolved_ln < prev {
                    return Err("Selection must be monotonic");
                }
            }
            last_line = Some(resolved_ln);
        }
        Ok(())
    }

    pub fn selection_to_comment_position(
        &self,
    ) -> Result<(u32, String, Option<u32>, Option<String>), &'static str> {
        self.validate_comment_selection()?;
        let lines = self.active_lines();
        let (start, end) = self.selection_bounds();
        let (start_side, start_line) =
            resolve_side_line(&lines[start]).map(|(s, l)| (s.to_string(), l))?;
        let (end_side, end_line) =
            resolve_side_line(&lines[end]).map(|(s, l)| (s.to_string(), l))?;
        if start == end {
            Ok((end_line, end_side, None, None))
        } else {
            Ok((end_line, end_side, Some(start_line), Some(start_side)))
        }
    }
}

fn resolve_side_line(line: &DiffLine) -> Result<(&'static str, u32), &'static str> {
    match line.kind {
        LineKind::Addition => line
            .new_line
            .map(|ln| ("RIGHT", ln))
            .ok_or("Missing new-side line number"),
        LineKind::Deletion => line
            .old_line
            .map(|ln| ("LEFT", ln))
            .ok_or("Missing old-side line number"),
        LineKind::Context => {
            if let Some(new_ln) = line.new_line {
                Ok(("RIGHT", new_ln))
            } else if let Some(old_ln) = line.old_line {
                Ok(("LEFT", old_ln))
            } else {
                Err("Context line has no line number")
            }
        }
        LineKind::HunkHeader => Err("Cannot map hunk header"),
    }
}
