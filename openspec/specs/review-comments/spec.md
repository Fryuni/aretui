## Purpose

Define requirements for creating, viewing, and submitting PR review comments in the TUI.

## Requirements

### Requirement: Add pending inline comment
The system SHALL allow the user to create a pending inline comment on the currently selected line or visual selection range.

#### Scenario: Open comment popup on single line
- **WHEN** the user presses `c` with the cursor on a diff line (addition, deletion, or context) and no visual selection active
- **THEN** a comment input overlay SHALL appear with a multi-line text area, pre-populated with the target file path and line number as context

#### Scenario: Open comment popup on visual selection
- **WHEN** the user presses `c` with a visual line selection active
- **THEN** a comment input overlay SHALL appear for the selected line range, provided the selection is valid (same file, same side, monotonic line numbers)

#### Scenario: Reject invalid multi-line selection
- **WHEN** the user presses `c` with a visual selection that spans lines on different sides (e.g., mixed additions and deletions) or includes hunk headers
- **THEN** the system SHALL NOT open a comment overlay and SHALL display a status bar message explaining the constraint (e.g., "Cannot comment across diff sides")

#### Scenario: Save pending comment
- **WHEN** the comment input overlay is open and the user presses `Ctrl+Enter`
- **THEN** the comment text SHALL be saved to the local pending comments list, the overlay SHALL close, and a visual indicator SHALL appear on the commented line(s) in the diff view

#### Scenario: Discard empty comment
- **WHEN** the comment input overlay is open with no text entered and the user presses `Esc`
- **THEN** the overlay SHALL close immediately without adding a pending comment

#### Scenario: Confirm discard of non-empty comment
- **WHEN** the comment input overlay is open with text entered and the user presses `Esc`
- **THEN** a confirmation prompt SHALL appear asking "Discard comment? (y/n)" to prevent accidental loss of input

### Requirement: Comment position mapping
The system SHALL correctly map cursor positions in the diff view to GitHub API review comment parameters.

#### Scenario: Map addition line
- **WHEN** a pending comment targets an addition line (`+`)
- **THEN** the API parameters SHALL use `side: "RIGHT"` and `line` set to the new-side line number

#### Scenario: Map deletion line
- **WHEN** a pending comment targets a deletion line (`-`)
- **THEN** the API parameters SHALL use `side: "LEFT"` and `line` set to the old-side line number

#### Scenario: Map context line
- **WHEN** a pending comment targets a context line (unchanged)
- **THEN** the API parameters SHALL use `side: "RIGHT"` and `line` set to the new-side line number if available, falling back to `side: "LEFT"` with the old-side line number for deleted files

#### Scenario: Map multi-line range
- **WHEN** a pending comment targets a multi-line selection
- **THEN** the API parameters SHALL include `start_line` and `start_side` for the first line in the range, and `line` and `side` for the last line in the range

### Requirement: View existing review comments
The system SHALL allow the user to view existing review comments for the current file.

#### Scenario: Open existing comments viewer
- **WHEN** the user presses `p` in the diff view
- **THEN** an overlay SHALL appear listing all existing review comments for the currently selected file, showing author, comment body, and the line/range each comment targets

#### Scenario: No existing comments
- **WHEN** the user presses `p` and there are no review comments on the current file
- **THEN** the overlay SHALL display "No comments on this file" and close on any keypress

#### Scenario: Scroll through comments
- **WHEN** the existing comments overlay is open with multiple comments
- **THEN** the user SHALL navigate between comments using `j`/`k` and scroll long comment bodies with standard movement keys

#### Scenario: Close comments viewer
- **WHEN** the existing comments overlay is open and the user presses `Esc` or `q`
- **THEN** the overlay SHALL close and return focus to the diff view

### Requirement: Submit review with approval
The system SHALL allow the user to submit a review that approves the pull request.

#### Scenario: Open approve review popup
- **WHEN** the user presses `a` in the diff view
- **THEN** a review submission overlay SHALL appear with a text area for the review body, pre-labeled as "Approve"

#### Scenario: Submit approval
- **WHEN** the approve overlay is open and the user presses `Ctrl+Enter`
- **THEN** the system SHALL submit a review via `POST /repos/{owner}/{repo}/pulls/{n}/reviews` with `event: "APPROVE"`, the review body text, all accumulated pending comments in the `comments` array, and the PR's `head_sha` (from `headRefOid`)

### Requirement: Submit review with changes requested
The system SHALL allow the user to submit a review requesting changes.

#### Scenario: Open request-changes review popup
- **WHEN** the user presses `r` in the diff view
- **THEN** a review submission overlay SHALL appear with a text area for the review body, pre-labeled as "Request Changes"

#### Scenario: Submit change request
- **WHEN** the request-changes overlay is open and the user presses `Ctrl+Enter`
- **THEN** the system SHALL submit a review with `event: "REQUEST_CHANGES"`, the review body, all pending comments, and the PR's `head_sha`

### Requirement: Submit review as comment
The system SHALL allow the user to submit a review as a comment without approving or requesting changes.

#### Scenario: Open comment review popup
- **WHEN** the user presses `C` (shift+c) in the diff view
- **THEN** a review submission overlay SHALL appear with a text area for the review body, pre-labeled as "Comment"

#### Scenario: Submit comment review
- **WHEN** the comment overlay is open and the user presses `Ctrl+Enter`
- **THEN** the system SHALL submit a review with `event: "COMMENT"`, the review body, all pending comments, and the PR's `head_sha`

### Requirement: Atomic review submission
All pending inline comments SHALL be submitted as part of a single review API call, not individually.

#### Scenario: Bundle comments with review
- **WHEN** the user has accumulated 3 pending inline comments and submits an approval
- **THEN** the system SHALL send ONE `POST /reviews` request containing all 3 comments in the `comments` array along with the review `event` and `body`

#### Scenario: Submit review with no pending comments
- **WHEN** the user submits a review with no pending inline comments
- **THEN** the system SHALL submit the review with an empty `comments` array, containing only the review body and event

#### Scenario: Preserve comments on submission failure
- **WHEN** the review submission API call fails (network error, 422 stale diff, etc.)
- **THEN** the system SHALL preserve all pending comments in local state, display the error message from `gh` stderr in a status bar notification, and allow the user to retry

### Requirement: Overlay key capture
When any overlay (comment input, review submission, existing comments) is open, it SHALL fully capture all key events.

#### Scenario: No key leaking
- **WHEN** a comment input overlay is open and the user presses `j`
- **THEN** the keypress SHALL be handled by the text area (cursor movement within the textarea), NOT by the diff view underneath

#### Scenario: Overlay-specific exit
- **WHEN** any overlay is open
- **THEN** only `Esc` (with dirty-state handling for text overlays) and `Ctrl+Enter` (for submission overlays) SHALL close the overlay; all other keys are consumed by the overlay
