## Purpose

Define requirements for rendering and navigating pull request diffs in the review screen.

## Requirements

### Requirement: Split-pane layout
The review screen SHALL display a split-pane layout with a file list on the left and the unified diff for the selected file on the right.

#### Scenario: Enter review screen
- **WHEN** the user selects a PR from the list
- **THEN** the system SHALL display a vertical split with the changed files list occupying approximately 20-30% of the width on the left and the diff view occupying the remaining width on the right

#### Scenario: Select file from list
- **WHEN** the user navigates the file list with `j`/`k` and the selection changes
- **THEN** the diff pane SHALL update to show the unified diff for the currently selected file, scrolled to the top

### Requirement: Unified diff rendering
The system SHALL render the unified diff with visual distinction between line types using Ratatui styled text.

#### Scenario: Render diff lines
- **WHEN** a file's diff is displayed
- **THEN** addition lines SHALL be visually styled with a green indicator, deletion lines with a red indicator, context lines with default styling, and hunk headers with a distinct style (e.g., cyan/bold)

#### Scenario: Display line numbers
- **WHEN** a file's diff is displayed
- **THEN** each diff line SHALL show its old-side line number (for deletions and context) and new-side line number (for additions and context) in a gutter column to the left of the content

### Requirement: Vim-style navigation in diff
The diff pane SHALL support Vim-style cursor movement for line-by-line and page-based scrolling.

#### Scenario: Line-by-line movement
- **WHEN** the diff pane is focused
- **THEN** pressing `j` SHALL move the cursor down one line and `k` SHALL move the cursor up one line, with the view scrolling to keep the cursor visible

#### Scenario: Page movement
- **WHEN** the diff pane is focused
- **THEN** pressing `C-d` SHALL scroll down by half a page and `C-u` SHALL scroll up by half a page, moving the cursor accordingly

#### Scenario: Cursor bounds
- **WHEN** the cursor is at the first line and the user presses `k`, or at the last line and presses `j`
- **THEN** the cursor SHALL remain at its current position (no wrapping)

### Requirement: File switching
The system SHALL support switching between changed files without returning to the file list.

#### Scenario: Next file
- **WHEN** the user presses `}` in the diff view
- **THEN** the system SHALL advance the file list selection to the next file and display its diff, scrolled to the top

#### Scenario: Previous file
- **WHEN** the user presses `{` in the diff view
- **THEN** the system SHALL move the file list selection to the previous file and display its diff, scrolled to the top

#### Scenario: Wrap-around prevention
- **WHEN** the user presses `}` on the last file or `{` on the first file
- **THEN** the file selection SHALL remain unchanged

### Requirement: Line-level cursor highlighting
The diff view SHALL highlight the current cursor line to indicate position for commenting.

#### Scenario: Single line highlight
- **WHEN** the user navigates the diff without visual selection active
- **THEN** the line under the cursor SHALL be highlighted with a distinct background color, and all other lines SHALL use their default styling

### Requirement: Visual line selection
The system SHALL support multi-line selection using Vim's visual line mode for selecting comment ranges.

#### Scenario: Enter visual mode
- **WHEN** the user presses `V` (shift+v) in the diff view
- **THEN** visual line selection mode SHALL activate with the current cursor line as the anchor, and a status indicator SHALL show "-- VISUAL LINE --"

#### Scenario: Extend selection
- **WHEN** visual mode is active and the user moves the cursor with `j`/`k`/`C-d`/`C-u`
- **THEN** all lines between the anchor line and the current cursor line (inclusive) SHALL be highlighted

#### Scenario: Exit visual mode
- **WHEN** visual mode is active and the user presses `Esc` or `V` again
- **THEN** visual selection SHALL be cleared and the mode SHALL return to normal cursor highlighting

#### Scenario: Comment from visual selection
- **WHEN** visual mode is active and the user presses `c`
- **THEN** the system SHALL use the selected line range for the comment (same as pressing `c` with a multi-line selection active)

### Requirement: Diff parsing
The system SHALL parse unified diff text from `gh pr diff` into a structured representation with accurate line number tracking.

#### Scenario: Parse standard unified diff
- **WHEN** the system receives `gh pr diff N --color never` output
- **THEN** it SHALL produce a list of `FileDiff` entries, each containing the file path and a list of hunks, where each hunk contains diff lines with computed old-side and new-side line numbers

#### Scenario: Handle binary files
- **WHEN** the diff contains a binary file entry (e.g., "Binary files differ")
- **THEN** the parser SHALL create a `FileDiff` with an empty hunk list and the file SHALL appear in the file list with a "(binary)" indicator

#### Scenario: Handle rename-only changes
- **WHEN** the diff contains a file rename with no content changes
- **THEN** the parser SHALL create a `FileDiff` with the new path, the old path preserved, and an empty hunk list

### Requirement: Return to PR list
The user SHALL be able to return from the review screen to the PR list.

#### Scenario: Exit review screen
- **WHEN** the user presses `Esc` or `q` while on the review screen with no overlay open
- **THEN** the system SHALL return to the PR list screen, preserving the previous selection position
