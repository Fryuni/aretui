## Context

Aretui is a greenfield Rust binary crate — no existing code, modules, or conventions to inherit. The project targets developers who live in the terminal and want to review GitHub PRs without switching to a browser. It relies entirely on the `gh` CLI for authentication and GitHub API access, avoiding any direct HTTP clients or token management.

The Rust TUI ecosystem has converged on Ratatui + crossterm as the standard stack, with tokio for async runtime. Ratatui uses an immediate-mode rendering model (rebuild the entire UI each frame from application state) which simplifies state management but requires disciplined separation between state mutations and rendering.

Key external constraints:
- `gh` CLI is a subprocess — calls are blocking I/O, can fail, and output must be parsed
- GitHub's review comment API uses a `line`/`side`/`start_line`/`start_side` positioning model tied to the diff, not raw file line numbers
- Unified diff output from `gh pr diff` must be parsed into structured data to map cursor positions back to API parameters

## Goals / Non-Goals

**Goals:**
- Establish the application architecture: state machine, event loop, IO boundary, and module structure
- Define how `gh` CLI interactions are isolated and managed (concurrency, caching, error handling)
- Specify the diff data model and the mapping from cursor position to GitHub API comment parameters
- Design the overlay/popup system for comment input and review submission
- Ensure the architecture supports all three capabilities (pr-list, diff-viewer, review-comments) without cross-cutting hacks

**Non-Goals:**
- Line-by-line implementation details or function signatures
- Syntax highlighting or theme customization
- PR creation, editing, or merge operations
- Offline mode or response caching across sessions
- Supporting non-`gh` authentication methods (direct OAuth, PATs)
- Pagination UI (v1 fetches up to a bounded page; full pagination is a follow-up)

## Decisions

### 1. Enum-based screen routing over component trait hierarchy

The app has two screens: `PrList` and `Review`. An enum-based `Screen` state with match-based dispatch is simpler and more transparent than a `Component` trait with dynamic dispatch, given the small number of screens.

```
enum Screen { PrList(PrListState), Review(ReviewState) }
```

Each variant owns its screen-specific state. The top-level `App` holds the current `Screen`, shared config (repo target), and overlay state. Transitions are explicit enum swaps, not push/pop stacks.

**Why not Component trait?** Two screens don't justify the indirection. If the app grows beyond 4-5 screens, refactor to trait objects. For now, direct enum matching keeps the call graph readable and type-checked at compile time.

### 2. Message-passing architecture with strict IO boundary

All IO (gh subprocess calls, terminal events) happens outside the state transition layer. The architecture follows an Elm-like pattern:

```
Terminal Events  ──→  Action (user intent)
                          │
                          ▼
                      update(action) ──→  Effect (IO request)
                          │                    │
                          ▼                    ▼
                      new State          spawn_blocking(gh ...)
                          │                    │
                          ▼                    ▼
                      view(state)         Msg (IO result)
                          │                    │
                          ▼                    ▼
                      render frame       update(Msg) ──→ new State
```

`Action` represents user intent (e.g., `MoveCursor(Down)`, `OpenCommentPopup`). `Effect` represents IO to perform. `Msg` represents IO results arriving asynchronously. State transitions are pure functions of `(State, Action|Msg) → (State, Vec<Effect>)`.

**Why this boundary?** `gh` calls take 200ms-2s. Without separation, the UI freezes during API calls. Message-passing also enables a generation/request-ID pattern: each IO request carries an incrementing ID, and stale results (from a previously-selected PR) are discarded on arrival instead of corrupting current state.

### 3. Tokio runtime with spawn_blocking for gh calls

The event loop uses `tokio::select!` over:
- `crossterm::event::EventStream` for terminal input
- `tokio::sync::mpsc` channel for IO result messages

All `gh` CLI calls run via `tokio::task::spawn_blocking` wrapping `std::process::Command`. A `tokio::sync::Semaphore` bounds concurrent `gh` processes (limit: 4) to avoid overwhelming the CLI or hitting rate limits.

**Why not pure sync?** The diff viewer must remain responsive while fetching comments or submitting reviews. Sync polling with `crossterm::event::poll` would require manual timer juggling. Tokio's `select!` is the idiomatic solution and Ratatui's async template already demonstrates this pattern.

**Why spawn_blocking over async process?** `gh` is a short-lived subprocess. `spawn_blocking` with `Command::output()` is simpler than `tokio::process::Command` with stream management, and the semaphore prevents spawning too many.

### 4. Custom unified diff parser

`gh pr diff N --color never` outputs standard unified diff. A custom parser converts this to:

```
Vec<FileDiff> → Vec<Hunk> → Vec<DiffLine>

FileDiff  { path: String, old_path: Option<String>, hunks: Vec<Hunk> }
Hunk      { header: String, old_start: u32, new_start: u32, lines: Vec<DiffLine> }
DiffLine  { kind: LineKind, content: String, old_line: Option<u32>, new_line: Option<u32> }
LineKind  = Context | Addition | Deletion | HunkHeader
```

Line numbers (`old_line`, `new_line`) are computed during parsing by tracking counters from the hunk header. These are the exact values needed for the GitHub API's `line` and `start_line` parameters.

**Why custom over a crate?** Available crates (`diffy`, `similar`) focus on *generating* diffs, not parsing unified diff text with file/hunk structure. The parser is ~150 lines and tightly coupled to the data model we need for comment mapping. Keeping it in-tree avoids a dependency for trivial logic and allows direct testing with fixture diffs.

### 5. Comment position mapping with selection validation

The GitHub review comment API requires `path`, `line`, `side`, and optionally `start_line`/`start_side` for multi-line comments. Mapping from cursor position:

| DiffLine kind | `side`  | `line` value     |
|---------------|---------|------------------|
| Addition (+)  | `RIGHT` | `new_line`        |
| Deletion (-)  | `LEFT`  | `old_line`        |
| Context       | `RIGHT` if `new_line.is_some()`, else `LEFT` | corresponding line number |

Multi-line selections (via `V` visual mode) are only valid when:
1. All selected lines are in the same file
2. All selected lines resolve to the same `side` (LEFT or RIGHT)
3. The resulting line numbers are monotonically increasing on that side
4. No hunk headers are included in the selection

If a selection violates these constraints, the UI rejects it with a brief status-bar message ("Cannot comment across sides") rather than attempting to split into multiple comments (which would complicate the UX without clear benefit in v1).

### 6. Modal overlay system with dirty-state protection

Overlays (comment input, review submission, existing comments viewer) are modeled as:

```
enum Overlay {
    CommentInput { textarea: TextArea, file: String, start_line: u32, end_line: u32, side: Side },
    ReviewSubmit { textarea: TextArea, event: ReviewEvent },
    ExistingComments { comments: Vec<Comment>, scroll: usize },
    ConfirmDiscard,
}
```

When an overlay is `Some`, it fully captures all key events — no key leaks to the underlying screen. `tui-textarea` handles multi-line text editing with cursor movement, and `Ctrl+Enter` submits.

**Dirty-state protection:** Pressing `Esc` in a text overlay checks if the textarea content is non-empty. If dirty, it transitions to `Overlay::ConfirmDiscard` (a yes/no prompt) instead of immediately closing. This prevents accidental loss of a partially-written comment. If pristine (empty), `Esc` closes immediately.

### 7. GitHub API interaction via gh module

All `gh` CLI calls are encapsulated in a single `gh` module exposing typed async functions:

| Function | gh command | Returns |
|----------|-----------|---------|
| `list_prs(repo)` | `gh pr list --json number,title,author,headRefName,isDraft,updatedAt --limit 50 -R {repo}` | `Vec<PullRequest>` |
| `get_diff(repo, number)` | `gh pr diff {N} --color never -R {repo}` | `String` (raw diff) |
| `get_pr_meta(repo, number)` | `gh pr view {N} --json headRefOid,additions,deletions,changedFiles -R {repo}` | `PrMeta` |
| `list_comments(repo, number)` | `gh api repos/{owner}/{repo}/pulls/{N}/comments --paginate --slurp` | `Vec<ReviewComment>` |
| `submit_review(repo, number, review)` | `gh api --method POST repos/{owner}/{repo}/pulls/{N}/reviews --input -` | `Review` |

Key details:
- `--paginate --slurp` ensures multi-page API results arrive as a single valid JSON array
- `head_sha` (from `headRefOid`) is included in review submission to pin the review to a specific commit
- All JSON responses are deserialized via serde into typed structs; unknown fields are ignored (`#[serde(deny_unknown_fields)]` is NOT used) for forward-compatibility
- API errors are surfaced as `Msg::Error(String)` and displayed in a non-blocking status bar, never as panics

### 8. Accumulate-then-submit review model

Inline comments are accumulated locally as `Vec<PendingComment>` during the review session. They are NOT sent individually. When the user triggers a review submission (`a`/`r`/`C`), all pending comments are bundled into a single `POST /repos/{owner}/{repo}/pulls/{n}/reviews` request with `event` and `comments[]`.

This matches GitHub's review model: a review is atomic — all comments appear together with the review status. It also minimizes API calls and avoids the confusing state of "some comments posted, review not submitted."

If the submission fails (e.g., stale diff, network error), the pending comments are preserved in local state so the user can retry without re-entering them.

## Risks / Trade-offs

**[Stale diff] → Mitigation:** Comments can be rejected if the PR branch is updated between fetching the diff and submitting the review. The `head_sha` in the review request helps GitHub detect this. On 422 errors, display a clear message ("PR has been updated, re-fetch with `r`eload") and preserve pending comments. Do not auto-refresh — let the user decide.

**[gh CLI dependency] → Mitigation:** If `gh` is not installed or not authenticated, the app cannot function. Detect this at startup by running `gh auth status` and exit with a clear error message rather than failing mid-session. This is an explicit design choice — supporting alternative auth would add significant complexity for minimal gain.

**[Custom diff parser correctness] → Mitigation:** Unified diff format has edge cases (binary files, rename-only, mode changes, no-newline-at-EOF markers). The parser should handle these gracefully by skipping unparseable hunks rather than crashing. A suite of fixture-based tests using real `gh pr diff` output from diverse repos is essential for confidence.

**[Multi-line selection UX] → Trade-off:** Rejecting mixed-side selections is simpler but may frustrate users who expect to comment on a block of context + additions. Accepted trade-off for v1 — the status bar message explains why, and users can make two separate comments. Revisit if user feedback indicates this is a common pain point.

**[Subprocess overhead] → Trade-off:** Each `gh` call spawns a new process (~50-100ms overhead). For v1, this is acceptable. If performance becomes an issue with many API calls, consider a persistent `gh` process or direct HTTP calls as an optimization — but not in the initial version.

**[No offline support] → Accepted:** The app requires network access for every operation. Caching diffs or comments locally would add complexity (staleness, invalidation) without clear user demand. v1 is online-only.
