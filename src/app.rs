use std::time::{Duration, Instant};

use crossterm::event::{KeyCode, KeyModifiers};
use tui_textarea::TextArea;

use crate::diff;
use crate::gh::{PendingComment, PrMeta, PullRequest, ReviewComment, ReviewEvent, ReviewPayload};
use crate::ui::overlay::Overlay;
use crate::ui::pr_list::PrListState;
use crate::ui::review::ReviewState;

pub enum Screen {
    PrList(PrListState),
    Review(ReviewState),
}

impl Screen {
    pub fn as_review(&self) -> Option<&ReviewState> {
        match self {
            Screen::Review(r) => Some(r),
            Screen::PrList(_) => None,
        }
    }
}

pub enum Action {
    MoveUp,
    MoveDown,
    PageUp,
    PageDown,
    SelectPr,
    PrevFile,
    NextFile,
    ToggleVisualMode,
    OpenCommentInput,
    OpenReviewSubmit(ReviewEvent),
    OpenExistingComments,
    OverlayKey {
        code: KeyCode,
        modifiers: KeyModifiers,
    },
    Back,
    ClearVisual,
    Quit,
    Noop,
}

pub enum Effect {
    FetchPrList {
        generation: u64,
        repo: String,
    },
    FetchDiff {
        generation: u64,
        repo: String,
        number: u32,
    },
    FetchComments {
        generation: u64,
        repo: String,
        number: u32,
    },
    FetchPrMeta {
        generation: u64,
        repo: String,
        number: u32,
    },
    SubmitReview {
        generation: u64,
        repo: String,
        number: u32,
        payload: ReviewPayload,
    },
}

pub enum Msg {
    PrListLoaded {
        generation: u64,
        prs: Vec<PullRequest>,
    },
    DiffLoaded {
        generation: u64,
        diff: String,
    },
    CommentsLoaded {
        generation: u64,
        comments: Vec<ReviewComment>,
    },
    PrMetaLoaded {
        generation: u64,
        meta: PrMeta,
    },
    ReviewSubmitted {
        generation: u64,
    },
    Error {
        generation: u64,
        message: String,
    },
}

pub struct App {
    pub screen: Screen,
    pub overlay: Option<Overlay>,
    pub repo: String,
    pub generation: u64,
    pub last_pr_selection: usize,
    pub status_message: Option<String>,
    status_until: Option<Instant>,
}

impl App {
    pub fn new(repo: String) -> Self {
        Self {
            screen: Screen::PrList(PrListState::default()),
            overlay: None,
            repo,
            generation: 1,
            last_pr_selection: 0,
            status_message: None,
            status_until: None,
        }
    }

    pub fn tick_status(&mut self) {
        if let Some(deadline) = self.status_until {
            if Instant::now() >= deadline {
                self.status_message = None;
                self.status_until = None;
            }
        }
    }

    pub fn set_status(&mut self, msg: impl Into<String>) {
        self.status_message = Some(msg.into());
        self.status_until = Some(Instant::now() + Duration::from_secs(3));
    }

    pub fn apply_action(&mut self, action: Action) -> (Vec<Effect>, bool) {
        if let Action::OverlayKey { code, modifiers } = action {
            let effects = self.handle_overlay_key(code, modifiers);
            return (effects, false);
        }

        match (&mut self.screen, action) {
            (_, Action::Quit) => (Vec::new(), true),

            (Screen::PrList(state), Action::MoveDown) => {
                state.select_next();
                (Vec::new(), false)
            }
            (Screen::PrList(state), Action::MoveUp) => {
                state.select_prev();
                (Vec::new(), false)
            }
            (Screen::PrList(state), Action::PageDown) => {
                state.page_down();
                (Vec::new(), false)
            }
            (Screen::PrList(state), Action::PageUp) => {
                state.page_up();
                (Vec::new(), false)
            }
            (Screen::PrList(state), Action::SelectPr) => {
                self.last_pr_selection = state.selected_index();
                let Some(pr) = state.prs.get(state.selected_index()).cloned() else {
                    return (Vec::new(), false);
                };
                self.generation = self.generation.saturating_add(1);
                let mut review = ReviewState::default();
                review.loading = true;
                review.pr = Some(pr.clone());
                self.screen = Screen::Review(review);
                (
                    vec![
                        Effect::FetchDiff {
                            generation: self.generation,
                            repo: self.repo.clone(),
                            number: pr.number,
                        },
                        Effect::FetchPrMeta {
                            generation: self.generation,
                            repo: self.repo.clone(),
                            number: pr.number,
                        },
                        Effect::FetchComments {
                            generation: self.generation,
                            repo: self.repo.clone(),
                            number: pr.number,
                        },
                    ],
                    false,
                )
            }

            (Screen::Review(state), Action::MoveDown) => {
                state.move_down();
                (Vec::new(), false)
            }
            (Screen::Review(state), Action::MoveUp) => {
                state.move_up();
                (Vec::new(), false)
            }
            (Screen::Review(state), Action::PageDown) => {
                state.page_down();
                (Vec::new(), false)
            }
            (Screen::Review(state), Action::PageUp) => {
                state.page_up();
                (Vec::new(), false)
            }
            (Screen::Review(state), Action::PrevFile) => {
                state.prev_file();
                (Vec::new(), false)
            }
            (Screen::Review(state), Action::NextFile) => {
                state.next_file();
                (Vec::new(), false)
            }
            (Screen::Review(state), Action::ToggleVisualMode) => {
                state.toggle_visual_mode();
                (Vec::new(), false)
            }
            (Screen::Review(state), Action::Back) => {
                let previous_pr_index = state.pr.as_ref().map(|p| p.number).unwrap_or(0);
                let mut list = PrListState::default();
                list.loading = true;
                list.prs = Vec::new();
                list.list_state.select(Some(self.last_pr_selection));
                self.screen = Screen::PrList(list);
                self.generation = self.generation.saturating_add(1);
                self.set_status(format!("Returned from PR #{previous_pr_index}"));
                (
                    vec![Effect::FetchPrList {
                        generation: self.generation,
                        repo: self.repo.clone(),
                    }],
                    false,
                )
            }
            (Screen::Review(state), Action::ClearVisual) => {
                state.clear_visual();
                (Vec::new(), false)
            }
            (Screen::Review(state), Action::OpenCommentInput) => {
                if let Err(msg) = state.validate_comment_selection() {
                    self.set_status(msg);
                    return (Vec::new(), false);
                }
                let Some(file) = state.active_file() else {
                    self.set_status("No file selected");
                    return (Vec::new(), false);
                };
                match state.selection_to_comment_position() {
                    Ok((line, side, start_line, start_side)) => {
                        let ta = TextArea::default();
                        self.overlay = Some(Overlay::CommentInput {
                            textarea: ta,
                            path: file.path.clone(),
                            line,
                            side,
                            start_line,
                            start_side,
                        });
                    }
                    Err(msg) => self.set_status(msg),
                }
                (Vec::new(), false)
            }
            (Screen::Review(_), Action::OpenReviewSubmit(event)) => {
                let label = match event {
                    ReviewEvent::Approve => "Approve",
                    ReviewEvent::RequestChanges => "Request Changes",
                    ReviewEvent::Comment => "Comment",
                };
                self.overlay = Some(Overlay::ReviewSubmit {
                    textarea: TextArea::default(),
                    event,
                    label,
                });
                (Vec::new(), false)
            }
            (Screen::Review(state), Action::OpenExistingComments) => {
                let path = state
                    .active_file()
                    .map(|f| f.path.clone())
                    .unwrap_or_default();
                let comments: Vec<ReviewComment> = state
                    .comments
                    .iter()
                    .filter(|c| c.path == path)
                    .cloned()
                    .collect();
                self.overlay = Some(Overlay::ExistingComments {
                    empty_hint: comments.is_empty(),
                    comments,
                    scroll: 0,
                });
                (Vec::new(), false)
            }
            (_, Action::Noop) => (Vec::new(), false),
            _ => (Vec::new(), false),
        }
    }

    fn handle_overlay_key(&mut self, code: KeyCode, modifiers: KeyModifiers) -> Vec<Effect> {
        match self.overlay.take() {
            Some(Overlay::CommentInput {
                mut textarea,
                path,
                line,
                side,
                start_line,
                start_side,
            }) => {
                if modifiers == KeyModifiers::CONTROL && code == KeyCode::Char('s') {
                    let body = textarea.lines().join("\n").trim().to_string();
                    if body.is_empty() {
                        return Vec::new();
                    }
                    if let Screen::Review(review) = &mut self.screen {
                        review.pending_comments.push(PendingComment {
                            path,
                            body,
                            line,
                            side,
                            start_line,
                            start_side,
                        });
                        review.clear_visual();
                    }
                    self.set_status("Pending comment added");
                    return Vec::new();
                }
                if code == KeyCode::Esc {
                    if textarea.lines().join("\n").trim().is_empty() {
                        return Vec::new();
                    }
                    self.overlay = Some(Overlay::ConfirmDiscard {
                        next_overlay: Box::new(Overlay::CommentInput {
                            textarea,
                            path,
                            line,
                            side,
                            start_line,
                            start_side,
                        }),
                    });
                    return Vec::new();
                }
                overlay_edit(&mut textarea, code, modifiers);
                self.overlay = Some(Overlay::CommentInput {
                    textarea,
                    path,
                    line,
                    side,
                    start_line,
                    start_side,
                });
                Vec::new()
            }
            Some(Overlay::ReviewSubmit {
                mut textarea,
                event,
                label,
            }) => {
                if modifiers == KeyModifiers::CONTROL && code == KeyCode::Char('s') {
                    if let Screen::Review(review) = &self.screen {
                        let number = review.pr.as_ref().map(|p| p.number).unwrap_or(0);
                        let commit_id = review
                            .pr_meta
                            .as_ref()
                            .map(|m| m.head_ref_oid.clone())
                            .unwrap_or_default();
                        return vec![Effect::SubmitReview {
                            generation: self.generation,
                            repo: self.repo.clone(),
                            number,
                            payload: ReviewPayload {
                                body: textarea.lines().join("\n"),
                                event,
                                comments: review.pending_comments.clone(),
                                commit_id,
                            },
                        }];
                    }
                    return Vec::new();
                }
                if code == KeyCode::Esc {
                    if textarea.lines().join("\n").trim().is_empty() {
                        return Vec::new();
                    }
                    self.overlay = Some(Overlay::ConfirmDiscard {
                        next_overlay: Box::new(Overlay::ReviewSubmit {
                            textarea,
                            event,
                            label,
                        }),
                    });
                    return Vec::new();
                }
                overlay_edit(&mut textarea, code, modifiers);
                self.overlay = Some(Overlay::ReviewSubmit {
                    textarea,
                    event,
                    label,
                });
                Vec::new()
            }
            Some(Overlay::ExistingComments {
                comments,
                mut scroll,
                empty_hint,
            }) => {
                if empty_hint {
                    return Vec::new();
                }
                match code {
                    KeyCode::Char('j') => {
                        if scroll + 1 < comments.len() {
                            scroll += 1;
                        }
                        self.overlay = Some(Overlay::ExistingComments {
                            comments,
                            scroll,
                            empty_hint,
                        });
                    }
                    KeyCode::Char('k') => {
                        scroll = scroll.saturating_sub(1);
                        self.overlay = Some(Overlay::ExistingComments {
                            comments,
                            scroll,
                            empty_hint,
                        });
                    }
                    KeyCode::Esc | KeyCode::Char('q') => {}
                    _ => {
                        self.overlay = Some(Overlay::ExistingComments {
                            comments,
                            scroll,
                            empty_hint,
                        });
                    }
                }
                Vec::new()
            }
            Some(Overlay::ConfirmDiscard { next_overlay }) => {
                match code {
                    KeyCode::Char('y') => {
                        self.set_status("Discarded draft text");
                    }
                    KeyCode::Char('n') => {
                        self.overlay = Some(*next_overlay);
                    }
                    _ => {
                        self.overlay = Some(Overlay::ConfirmDiscard { next_overlay });
                    }
                }
                Vec::new()
            }
            None => Vec::new(),
        }
    }

    pub fn apply_msg(&mut self, msg: Msg) -> Vec<Effect> {
        let generation = match &msg {
            Msg::PrListLoaded { generation, .. }
            | Msg::DiffLoaded { generation, .. }
            | Msg::CommentsLoaded { generation, .. }
            | Msg::PrMetaLoaded { generation, .. }
            | Msg::ReviewSubmitted { generation }
            | Msg::Error { generation, .. } => *generation,
        };
        if generation != self.generation {
            return Vec::new();
        }

        match msg {
            Msg::PrListLoaded { prs, .. } => {
                if let Screen::PrList(state) = &mut self.screen {
                    state.prs = prs;
                    state.loading = false;
                    state.error = None;
                    if state.prs.is_empty() {
                        state.list_state.select(Some(0));
                    } else {
                        let idx = self
                            .last_pr_selection
                            .min(state.prs.len().saturating_sub(1));
                        state.list_state.select(Some(idx));
                    }
                }
            }
            Msg::DiffLoaded { diff, .. } => {
                if let Screen::Review(state) = &mut self.screen {
                    state.files = diff::parse_diff(&diff);
                    state.loading = false;
                }
            }
            Msg::CommentsLoaded { comments, .. } => {
                if let Screen::Review(state) = &mut self.screen {
                    state.comments = comments;
                }
            }
            Msg::PrMetaLoaded { meta, .. } => {
                if let Screen::Review(state) = &mut self.screen {
                    state.pr_meta = Some(meta);
                }
            }
            Msg::ReviewSubmitted { .. } => {
                if let Screen::Review(state) = &mut self.screen {
                    state.pending_comments.clear();
                }
                self.overlay = None;
                self.set_status("Review submitted");
            }
            Msg::Error { message, .. } => {
                if let Screen::PrList(state) = &mut self.screen {
                    state.loading = false;
                    state.error = Some(message.clone());
                }
                self.set_status(message);
            }
        }
        Vec::new()
    }
}

fn overlay_edit(textarea: &mut TextArea<'static>, code: KeyCode, modifiers: KeyModifiers) {
    match (code, modifiers) {
        (KeyCode::Char(c), KeyModifiers::NONE) => textarea.insert_char(c),
        (KeyCode::Enter, KeyModifiers::NONE) => textarea.insert_newline(),
        (KeyCode::Backspace, _) => {
            textarea.delete_char();
        }
        _ => {}
    }
}
