use ratatui::widgets::ListState;

use crate::gh::PullRequest;

#[derive(Debug, Clone)]
pub struct PrListState {
    pub prs: Vec<PullRequest>,
    pub list_state: ListState,
    pub loading: bool,
    pub error: Option<String>,
}

impl Default for PrListState {
    fn default() -> Self {
        let mut list_state = ListState::default();
        list_state.select(Some(0));
        Self {
            prs: Vec::new(),
            list_state,
            loading: true,
            error: None,
        }
    }
}

impl PrListState {
    pub fn selected_index(&self) -> usize {
        self.list_state.selected().unwrap_or(0)
    }

    pub fn select_next(&mut self) {
        if self.prs.is_empty() {
            self.list_state.select(Some(0));
            return;
        }
        let idx = self.selected_index();
        let next = (idx + 1).min(self.prs.len().saturating_sub(1));
        self.list_state.select(Some(next));
    }

    pub fn select_prev(&mut self) {
        if self.prs.is_empty() {
            self.list_state.select(Some(0));
            return;
        }
        let idx = self.selected_index();
        let next = idx.saturating_sub(1);
        self.list_state.select(Some(next));
    }

    pub fn page_down(&mut self) {
        if self.prs.is_empty() {
            return;
        }
        let idx = self.selected_index();
        let next = (idx + 10).min(self.prs.len().saturating_sub(1));
        self.list_state.select(Some(next));
    }

    pub fn page_up(&mut self) {
        if self.prs.is_empty() {
            return;
        }
        let idx = self.selected_index();
        let next = idx.saturating_sub(10);
        self.list_state.select(Some(next));
    }
}
