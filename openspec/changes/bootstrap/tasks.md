## 1. Project Setup

- [ ] 1.1 Initialize Cargo binary crate with `cargo init` and configure `Cargo.toml` with dependencies: ratatui, crossterm, tokio (full features), serde/serde_json, color-eyre, clap (derive), tui-textarea
- [ ] 1.2 Create module structure: `src/main.rs`, `src/app.rs`, `src/gh.rs`, `src/diff.rs`, `src/ui/mod.rs`, `src/ui/pr_list.rs`, `src/ui/review.rs`, `src/ui/overlay.rs`
- [ ] 1.3 Implement CLI argument parsing with clap: `--repo <owner/repo>` optional argument

## 2. Core Architecture

- [ ] 2.1 Define `App` struct with `Screen` enum (`PrList(PrListState)`, `Review(ReviewState)`), `Option<Overlay>` for modal popups, repo target config, and generation counter for stale-result detection
- [ ] 2.2 Define `Action` enum for user intents (MoveCursor, SelectPr, OpenOverlay, CloseOverlay, SubmitComment, SubmitReview, SwitchFile, ToggleVisualMode, Quit, etc.)
- [ ] 2.3 Define `Effect` enum for IO requests (FetchPrList, FetchDiff, FetchComments, FetchPrMeta, SubmitReview) each carrying a generation ID
- [ ] 2.4 Define `Msg` enum for IO results (PrListLoaded, DiffLoaded, CommentsLoaded, PrMetaLoaded, ReviewSubmitted, Error) each carrying a generation ID
- [ ] 2.5 Implement the async event loop in `main.rs`: tokio runtime, `crossterm::event::EventStream`, `mpsc` channel for `Msg`, `tokio::select!` dispatch, terminal setup/teardown with color-eyre panic hook

## 3. GitHub CLI Module (`gh.rs`)

- [ ] 3.1 Implement `check_gh_available()` — run `gh auth status`, return error if gh not found or not authenticated
- [ ] 3.2 Implement `list_prs(repo: &str) -> Result<Vec<PullRequest>>` — run `gh pr list --json number,title,author,headRefName,isDraft,updatedAt --limit 50 -R {repo}`, deserialize JSON
- [ ] 3.3 Implement `get_diff(repo: &str, number: u32) -> Result<String>` — run `gh pr diff {N} --color never -R {repo}`, return raw stdout
- [ ] 3.4 Implement `get_pr_meta(repo: &str, number: u32) -> Result<PrMeta>` — run `gh pr view {N} --json headRefOid,additions,deletions,changedFiles -R {repo}`, deserialize
- [ ] 3.5 Implement `list_comments(repo: &str, number: u32) -> Result<Vec<ReviewComment>>` — run `gh api repos/{owner}/{repo}/pulls/{N}/comments --paginate --slurp`, deserialize
- [ ] 3.6 Implement `submit_review(repo: &str, number: u32, review: ReviewPayload) -> Result<()>` — serialize review (event, body, comments[], commit_id) to JSON, pipe via stdin to `gh api --method POST repos/{owner}/{repo}/pulls/{N}/reviews --input -`
- [ ] 3.7 Define serde structs: `PullRequest`, `PrMeta`, `ReviewComment`, `ReviewPayload`, `PendingComment` — all with `#[serde(default)]` for forward-compatibility
- [ ] 3.8 Add `tokio::sync::Semaphore` (permits: 4) wrapping all `spawn_blocking` calls to bound concurrent gh processes

## 4. Diff Parser (`diff.rs`)

- [ ] 4.1 Define data model: `FileDiff { path, old_path, hunks }`, `Hunk { header, old_start, new_start, lines }`, `DiffLine { kind, content, old_line, new_line }`, `LineKind` enum
- [ ] 4.2 Implement `parse_diff(input: &str) -> Vec<FileDiff>` — parse `diff --git` headers, `---`/`+++` paths, `@@` hunk headers, and `+`/`-`/` ` content lines with line number counters
- [ ] 4.3 Handle edge cases: binary files ("Binary files differ"), rename-only (no hunks), no-newline-at-EOF markers (`\ No newline at end of file`), mode-change-only diffs
- [ ] 4.4 Write fixture-based tests: standard diff with multiple files/hunks, binary file, rename-only, empty diff, large hunk with accurate line number tracking

## 5. PR List Screen

- [ ] 5.1 Define `PrListState` with `Vec<PullRequest>`, `ListState` (ratatui selection), loading flag, and error message slot
- [ ] 5.2 Implement key mapping: `j`/`k` for selection movement, `C-d`/`C-u` for page scrolling, `Enter` to select PR and transition to Review screen, `q` to quit
- [ ] 5.3 Implement `render_pr_list()` — draw list widget with formatted entries (`#number title (author) branch [DRAFT]`), highlight selected row
- [ ] 5.4 Implement loading state (spinner/message while fetching) and empty state ("No open pull requests") rendering
- [ ] 5.5 Implement error state rendering — display gh stderr output with retry hint

## 6. Review Screen — Layout and Diff Rendering

- [ ] 6.1 Define `ReviewState` with selected PR data, `Vec<FileDiff>` (parsed diff), file list selection index, diff cursor position, scroll offset, visual selection state, `Vec<PendingComment>`, and fetched `ReviewComment` list
- [ ] 6.2 Implement split-pane layout: `Layout::horizontal` with file list (20-30% width) and diff view (remaining), using ratatui constraints
- [ ] 6.3 Implement file list rendering: list of changed file paths with selection highlight, "(binary)" indicator for binary files
- [ ] 6.4 Implement diff rendering: styled lines (green for additions, red for deletions, cyan/bold for hunk headers, default for context), line number gutter with old/new columns
- [ ] 6.5 Implement cursor line highlighting with distinct background color, and visual indicators on lines that have pending comments

## 7. Review Screen — Navigation

- [ ] 7.1 Implement `j`/`k` line-by-line cursor movement in diff view with scroll-to-keep-visible behavior and boundary clamping (no wrap)
- [ ] 7.2 Implement `C-d`/`C-u` half-page scrolling with cursor position adjustment
- [ ] 7.3 Implement `{`/`}` file switching: advance/retreat file list selection, reset diff cursor to top, no wrap-around
- [ ] 7.4 Implement `Esc`/`q` to return to PR list screen (when no overlay is open), preserving PR list selection position

## 8. Visual Line Selection

- [ ] 8.1 Implement `V` toggle: enter visual mode setting anchor at current cursor line, display "-- VISUAL LINE --" in status bar
- [ ] 8.2 Implement selection extension: highlight all lines between anchor and cursor (inclusive) as cursor moves with `j`/`k`/`C-d`/`C-u`
- [ ] 8.3 Implement visual mode exit: `Esc` or `V` again clears selection, returns to normal cursor mode
- [ ] 8.4 Implement selection validation for commenting: check same-side constraint, monotonic line numbers, no hunk headers; reject invalid selections with status bar message

## 9. Overlay System

- [ ] 9.1 Define `Overlay` enum variants: `CommentInput`, `ReviewSubmit`, `ExistingComments`, `ConfirmDiscard` with their associated state
- [ ] 9.2 Implement overlay key capture: when `overlay.is_some()`, route ALL key events to the overlay handler, preventing leakage to the screen underneath
- [ ] 9.3 Implement overlay rendering: draw overlay as a centered `Clear` + `Block` widget on top of the existing screen content

## 10. Comment Input Overlay

- [ ] 10.1 Implement `c` keybinding: validate current line/selection, compute file path + line/side mapping, open `CommentInput` overlay with `tui-textarea` widget
- [ ] 10.2 Implement comment position mapping: addition → RIGHT/new_line, deletion → LEFT/old_line, context → RIGHT/new_line (fallback LEFT/old_line for deleted files), multi-line → start_line/start_side + line/side
- [ ] 10.3 Implement `Ctrl+Enter` to save: create `PendingComment` with path, body, line, side, start_line, start_side; add to `ReviewState.pending_comments`; close overlay
- [ ] 10.4 Implement dirty-state `Esc`: if textarea is empty close immediately, if non-empty transition to `ConfirmDiscard` overlay; `y` discards and closes, `n` returns to editing

## 11. Review Submission Overlays

- [ ] 11.1 Implement `a` keybinding: open `ReviewSubmit` overlay with event=APPROVE, label "Approve", textarea for review body
- [ ] 11.2 Implement `r` keybinding: open `ReviewSubmit` overlay with event=REQUEST_CHANGES, label "Request Changes"
- [ ] 11.3 Implement `C` keybinding: open `ReviewSubmit` overlay with event=COMMENT, label "Comment"
- [ ] 11.4 Implement `Ctrl+Enter` submission: bundle all `pending_comments` into `ReviewPayload` with event, body, commit_id (head_sha); call `gh::submit_review`; on success clear pending comments and close overlay; on failure preserve comments and show error in status bar
- [ ] 11.5 Implement dirty-state `Esc` for review body textarea (same pattern as comment input)

## 12. Existing Comments Viewer

- [ ] 12.1 Implement `p` keybinding: fetch existing comments for current file (if not already cached), open `ExistingComments` overlay filtered to current file path
- [ ] 12.2 Implement comments display: show author, comment body, target line/range for each comment; scroll with `j`/`k`
- [ ] 12.3 Implement empty state: "No comments on this file" message, close on any keypress
- [ ] 12.4 Implement `Esc`/`q` to close overlay and return focus to diff view

## 13. Startup and Error Handling

- [ ] 13.1 Implement startup sequence: check `gh` availability and auth before entering TUI mode; exit with descriptive error if gh is missing or unauthenticated
- [ ] 13.2 Implement status bar component for non-blocking error/info messages with auto-dismiss or manual dismiss
- [ ] 13.3 Implement generation-ID based stale result detection: compare `Msg` generation to current `App` generation, discard mismatches silently
- [ ] 13.4 Wire up `Effect` dispatch: match each `Effect` variant, spawn appropriate `gh::*` call via `spawn_blocking` with semaphore permit, send `Msg` result through mpsc channel

## 14. Integration and Polish

- [ ] 14.1 End-to-end manual test: launch against a real repo, list PRs, open a review, navigate diff, add comments, submit review
- [ ] 14.2 Verify terminal cleanup on panic (color-eyre hook restores terminal state)
- [ ] 14.3 Verify `q` exits cleanly from PR list, `Esc`/`q` returns from review to PR list
- [ ] 14.4 Add `--help` output via clap derive with usage description
