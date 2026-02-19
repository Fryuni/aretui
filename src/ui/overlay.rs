use tui_textarea::TextArea;

use crate::gh::{ReviewComment, ReviewEvent};

#[derive(Debug)]
pub enum Overlay {
    CommentInput {
        textarea: TextArea<'static>,
        path: String,
        line: u32,
        side: String,
        start_line: Option<u32>,
        start_side: Option<String>,
    },
    ReviewSubmit {
        textarea: TextArea<'static>,
        event: ReviewEvent,
        label: &'static str,
    },
    ExistingComments {
        comments: Vec<ReviewComment>,
        scroll: usize,
        empty_hint: bool,
    },
    ConfirmDiscard {
        next_overlay: Box<Overlay>,
    },
}
